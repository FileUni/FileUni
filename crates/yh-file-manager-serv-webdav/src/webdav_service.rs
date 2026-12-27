use crate::config::WebDavConfigManager;
use crate::nextcloud::{
    DavPropfindMode, ShareDavMetadata, VfsDavPropsProvider, VfsDavPropsProviderInit,
    detect_propfind_mode, extract_requested_prop_names, path_within_scope,
    render_favorite_multistatus, rewrite_alias_destination_header,
};
use crate::vfs_adapter::VfsDavFs;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, StatusCode};
use axum::response::IntoResponse;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use dav_server::DavHandler;
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};
use std::sync::Arc;
use yh_api_middlewares::RequestContext;
use yh_console_log::yhlog;
use yh_filemanager_vfs_storage_hub::business::RemoteMountService;
use yh_filemanager_vfs_storage_hub::business::entities::file_share;
use yh_filemanager_vfs_storage_hub::business::services::FileIndexService;

struct StripPrefixCache {
    config_ptr: usize,
    path: Arc<str>,
}

impl StripPrefixCache {
    fn new_default() -> Self {
        Self {
            config_ptr: 0,
            path: Arc::from(""),
        }
    }
}

pub struct WebDav {
    pub db: Arc<DatabaseConnection>,
    pub storage_hub: Arc<yh_filemanager_vfs_storage_hub::VfsStorageHub>,
    pub journal_logger: Arc<yh_journal_log::JournalLogger>,
    pub sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
    pub config_manager: Option<Arc<WebDavConfigManager>>,
    pub config_path: Arc<str>,

    strip_prefix_cache: tokio::sync::RwLock<StripPrefixCache>,
}

struct WebDavLogContext {
    method: String,
    path: String,
    request_id: Arc<str>,
    client_ip: Arc<str>,
    user_id: Option<String>,
}

impl WebDav {
    fn build_log_context(req: &Request<Body>, user_id: Option<&str>) -> WebDavLogContext {
        let request_context = req.extensions().get::<RequestContext>().cloned();
        WebDavLogContext {
            method: req.method().to_string(),
            path: req.uri().path().to_string(),
            request_id: request_context
                .as_ref()
                .map(|ctx| Arc::clone(&ctx.request_id))
                .unwrap_or_else(|| Arc::from("unknown")),
            client_ip: request_context
                .as_ref()
                .map(|ctx| Arc::clone(&ctx.client_ip))
                .unwrap_or_else(|| Arc::from("unknown")),
            user_id: user_id.map(ToOwned::to_owned),
        }
    }

    fn log_response_if_needed(
        context: &WebDavLogContext,
        status: StatusCode,
        reason: &str,
        detail: Option<&str>,
    ) {
        if !status.is_server_error() {
            return;
        }
        let user_id = context.user_id.as_deref().unwrap_or("unknown");
        let detail_suffix = detail
            .map(|value| format!(" detail={}", value))
            .unwrap_or_default();
        yhlog(
            "error",
            &format!(
                "WebDAV error response: status={} method={} path={} request_id={} client_ip={} user_id={} reason={}{}",
                status.as_u16(),
                context.method,
                context.path,
                context.request_id,
                context.client_ip,
                user_id,
                reason,
                detail_suffix,
            ),
        );
    }

    fn options_response() -> axum::response::Response {
        let mut headers = HeaderMap::new();
        headers.insert("DAV", axum::http::HeaderValue::from_static("1, 2"));
        headers.insert(
            "Allow",
            axum::http::HeaderValue::from_static(
                "OPTIONS, PROPFIND, PROPPATCH, GET, HEAD, PUT, DELETE, MKCOL, COPY, MOVE, LOCK, UNLOCK, REPORT",
            ),
        );
        headers.insert("MS-Author-Via", axum::http::HeaderValue::from_static("DAV"));
        (StatusCode::NO_CONTENT, headers).into_response()
    }

    fn request_logical_path(dav_request_path: &str, configured_prefix: &str) -> String {
        let path = if let Some(stripped) = dav_request_path.strip_prefix(configured_prefix) {
            if stripped.is_empty() {
                "/".to_string()
            } else if stripped.starts_with('/') {
                stripped.to_string()
            } else {
                format!("/{stripped}")
            }
        } else {
            dav_request_path.to_string()
        };
        if path.contains('%') {
            urlencoding::decode(&path)
                .map(|value| value.into_owned())
                .unwrap_or(path)
        } else {
            path
        }
    }

    pub fn new_with_config(
        db: Arc<DatabaseConnection>,
        storage_hub: Arc<yh_filemanager_vfs_storage_hub::VfsStorageHub>,
        journal_logger: Arc<yh_journal_log::JournalLogger>,
        sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
        config_manager: Arc<WebDavConfigManager>,
    ) -> Self {
        let config_path = config_manager.get_config_path().into();
        Self {
            db,
            storage_hub,
            journal_logger,
            sentinel,
            config_manager: Some(config_manager),
            config_path,
            strip_prefix_cache: tokio::sync::RwLock::new(StripPrefixCache::new_default()),
        }
    }

    async fn get_strip_prefix(&self) -> Arc<str> {
        let Some(mgr) = &self.config_manager else {
            return Arc::clone(&self.strip_prefix_cache.read().await.path);
        };

        let cfg_lock = mgr.get_config_arc();
        let cfg_snapshot = Arc::clone(&*cfg_lock.read().await);
        let cfg_ptr = Arc::as_ptr(&cfg_snapshot) as usize;

        {
            let cache = self.strip_prefix_cache.read().await;
            if cache.config_ptr == cfg_ptr {
                return Arc::clone(&cache.path);
            }
        }

        let mut cache = self.strip_prefix_cache.write().await;
        if cache.config_ptr != cfg_ptr {
            cache.path = Arc::from(cfg_snapshot.file_manager_webdav.get_path());
            cache.config_ptr = cfg_ptr;
        }
        Arc::clone(&cache.path)
    }


    pub async fn handle_request(&self, mut req: Request<Body>) -> impl IntoResponse {
        if req.method() == axum::http::Method::OPTIONS {
            return Self::options_response();
        }

        let base_log_context = Self::build_log_context(&req, None);

        let auth_header = req
            .headers()
            .get("Authorization")
            .and_then(|h| h.to_str().ok());
        let remote_ip = base_log_context.client_ip.to_string();

        let user = match self.authenticate(auth_header, &remote_ip).await {
            Ok(u) => u,
            Err(_) => {
                let mut headers = HeaderMap::new();
                if let Ok(hv) = "Basic realm=\"WebDAV\"".parse() {
                    headers.insert("WWW-Authenticate", hv);
                }
                return (StatusCode::UNAUTHORIZED, headers, "Unauthorized").into_response();
            }
        };
        let user_id = user.id.to_string();
        let role_id = user.role_id.to_string();
        let log_context = Self::build_log_context(&req, Some(user_id.as_str()));

        let configured_prefix = self.get_strip_prefix().await;
        let dav_request_path = req.uri().path().to_string();
        let configured_root = configured_prefix.as_ref().trim_end_matches('/');
        let logical_path =
            Self::request_logical_path(dav_request_path.as_str(), configured_prefix.as_ref());
        let is_root_collection = dav_request_path.is_empty()
            || dav_request_path == "/"
            || dav_request_path == configured_root
            || dav_request_path == format!("{}/", configured_root);
        if req.method() == axum::http::Method::HEAD && is_root_collection {
            let mut response = StatusCode::OK.into_response();
            let headers = response.headers_mut();
            headers.insert("DAV", axum::http::HeaderValue::from_static("1, 2"));
            headers.insert(
                "Allow",
                axum::http::HeaderValue::from_static(
                    "OPTIONS, PROPFIND, PROPPATCH, GET, HEAD, PUT, DELETE, MKCOL, COPY, MOVE, LOCK, UNLOCK, REPORT",
                ),
            );
            headers.insert("MS-Author-Via", axum::http::HeaderValue::from_static("DAV"));
            return response;
        }

        let propfind_mode = if req.method().as_str() == "PROPFIND" {
            match to_bytes(
                std::mem::replace(req.body_mut(), Body::empty()),
                1024 * 1024,
            )
            .await
            {
                Ok(bytes) => {
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    *req.body_mut() = Body::from(bytes);
                    detect_propfind_mode(text.as_str())
                }
                Err(_) => DavPropfindMode::Unknown,
            }
        } else {
            DavPropfindMode::Unknown
        };
        let include_nextcloud_allprop = req.headers().contains_key("x-fileuni-webdav-alias-prefix")
            && matches!(
                propfind_mode,
                DavPropfindMode::AllProp | DavPropfindMode::Unknown
            );


        let journal_logger = Arc::clone(&self.journal_logger);
        let journal_recorder: Arc<dyn yh_filemanager_vfs_storage_hub::vfs::VfsJournalRecorder> =
            journal_logger;
        let storage = match self
            .storage_hub
            .create_user_storage(
                Arc::clone(&self.db),
                &user_id,
                &role_id,
                Some(journal_recorder),
            )
            .await
        {
            Ok(storage) => storage,
            Err(e) => {
                yh_console_log::yhlog(
                    "error",
                    &format!(
                        "WebDAV: Failed to create storage engine for {} (role {}): {}",
                        user_id, role_id, e
                    ),
                );
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
        };
        if !is_root_collection {
            let should_probe_target = req.method() == axum::http::Method::GET
                || req.method() == axum::http::Method::HEAD
                || req.method().as_str() == "PROPFIND";
            if should_probe_target {
                match storage.stat(&logical_path).await {
                    Ok(_) => {}
                    Err(yh_filemanager_vfs_storage_hub::VfsError::NotFound(_)) => {
                        let response = StatusCode::NOT_FOUND.into_response();
                        Self::log_response_if_needed(
                            &log_context,
                            response.status(),
                            "webdav target not found",
                            Some(&format!(" logical_path={}", logical_path)),
                        );
                        return response;
                    }
                    Err(err) => {
                        yhlog(
                            "error",
                            &format!(
                                "WebDAV failed to probe request target: user_id={} role_id={} method={} request_path={} logical_path={} error={}",
                                user_id,
                                role_id,
                                req.method(),
                                dav_request_path,
                                logical_path,
                                err
                            ),
                        );
                        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
                    }
                }
            }
        }

        let owner_display_name = if user.full_name.trim().is_empty() {
            user.username.clone()
        } else {
            user.full_name.clone()
        };
        let mount_dirs =
            match RemoteMountService::list_user_mounts(self.db.as_ref(), &user_id).await {
                Ok(mounts) => mounts,
                Err(err) => {
                    yhlog(
                        "error",
                        &format!(
                            "WebDAV failed to load remote mounts: user_id={} role_id={} error={}",
                            user_id, role_id, err
                        ),
                    );
                    Vec::new()
                }
            }
            .into_iter()
            .filter(|mount| mount.model.enable)
            .map(|mount| mount.model.mount_dir)
            .collect();
        let shared_meta_by_path = match file_share::Entity::find()
            .filter(file_share::Column::UserId.eq(user_id.as_str()))
            .filter(file_share::Column::IsDeleted.eq(false))
            .all(self.db.as_ref())
            .await
        {
            Ok(shares) => shares,
            Err(err) => {
                yhlog(
                    "error",
                    &format!(
                        "WebDAV failed to load share metadata: user_id={} role_id={} error={}",
                        user_id, role_id, err
                    ),
                );
                Vec::new()
            }
        }
        .into_iter()
        .filter_map(|share| {
            share.snapshot_path.clone().map(|path| {
                let meta = ShareDavMetadata {
                    share_types: vec![3],
                    attributes: share.attributes.clone(),
                    note: share.note.clone(),
                    hide_download: share.hide_download,
                };
                (path, meta)
            })
        })
        .fold(std::collections::HashMap::new(), |mut acc, (path, meta)| {
            acc.entry(path)
                .and_modify(|existing: &mut ShareDavMetadata| {
                    if !existing.share_types.contains(&3) {
                        existing.share_types.push(3);
                    }
                    if existing.attributes.is_none() {
                        existing.attributes = meta.attributes.clone();
                    }
                    if existing.note.is_none() {
                        existing.note = meta.note.clone();
                    }
                    existing.hide_download |= meta.hide_download;
                })
                .or_insert(meta);
            acc
        });
        let props_provider = Arc::new(VfsDavPropsProvider::new(VfsDavPropsProviderInit {
            storage: Arc::clone(&storage),
            db: Arc::clone(&self.db),
            user_id: user_id.clone().into(),
            owner_id: user.username.clone().into(),
            owner_display_name: owner_display_name.into(),
            mount_dirs,
            shared_meta_by_path,
            include_allprop_custom_props: include_nextcloud_allprop,
        }));
        if req.method().as_str() == "REPORT" {
            let alias_prefix = req
                .headers()
                .get("x-fileuni-webdav-alias-prefix")
                .and_then(|value| value.to_str().ok())
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| configured_prefix.as_ref().to_string());
            return self
                .handle_favorite_report(req, &log_context, alias_prefix)
                .await;
        }


        let strip_prefix = if dav_request_path.starts_with(configured_prefix.as_ref()) {
            configured_prefix.as_ref()
        } else {
            "/"
        };
        rewrite_alias_destination_header(&mut req, configured_prefix.as_ref(), strip_prefix);

        let dav_fs = VfsDavFs {
            storage: Arc::clone(&storage),
            props_provider: Some(props_provider),
        };
        let dav_handler = DavHandler::builder()
            .filesystem(Box::new(dav_fs))
            .locksystem(dav_server::fakels::FakeLs::new())
            .strip_prefix(strip_prefix)
            .build_handler();
        let response = dav_handler.handle(req).await.into_response();
        Self::log_response_if_needed(
            &log_context,
            response.status(),
            "dav handler returned error status",
            None,
        );
        response
    }

    async fn handle_favorite_report(
        &self,
        req: Request<Body>,
        log_context: &WebDavLogContext,
        alias_prefix: String,
    ) -> axum::response::Response {
        let scope_path = req.uri().path().to_string();
        let body = match to_bytes(req.into_body(), 1024 * 1024).await {
            Ok(body) => String::from_utf8_lossy(&body).into_owned(),
            Err(_) => return StatusCode::BAD_REQUEST.into_response(),
        };
        let is_favorite_filter = body.contains("filter-files") && body.contains("favorite");
        if !is_favorite_filter {
            return StatusCode::NOT_IMPLEMENTED.into_response();
        }
        let requested_props = if body.contains("<d:prop>") || body.contains("<D:prop>") {
            let props = extract_requested_prop_names(body.as_str());
            if props.is_empty() { None } else { Some(props) }
        } else {
            None
        };
        let index_service = FileIndexService::new(Arc::clone(&self.db));
        let user_id = log_context.user_id.as_deref().unwrap_or("unknown");
        let mut items = match index_service.list_favorites(user_id, None).await {
            Ok(items) => items,
            Err(err) => {
                let detail = err.to_string();
                Self::log_response_if_needed(
                    log_context,
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "failed to list favorite entries",
                    Some(detail.as_str()),
                );
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
        };
        items.retain(|item| path_within_scope(item.path.as_str(), scope_path.as_str()));
        items.sort_by(|left, right| {
            right
                .is_dir
                .cmp(&left.is_dir)
                .then_with(|| left.name.cmp(&right.name))
        });
        let xml =
            render_favorite_multistatus(alias_prefix.as_str(), &items, requested_props.as_ref());
        (
            StatusCode::MULTI_STATUS,
            [("Content-Type", "application/xml; charset=utf-8")],
            xml,
        )
            .into_response()
    }
    async fn authenticate(
        &self,
        auth_header: Option<&str>,
        remote_ip: &str,
    ) -> Result<yh_user_center::models::users::Model, ()> {
        let auth_header = auth_header.ok_or(())?;
        if !auth_header.starts_with("Basic ") {
            return Err(());
        }
        let encoded = auth_header.strip_prefix("Basic ").ok_or(())?;
        let decoded = BASE64_STANDARD.decode(encoded).map_err(|_| ())?;
        let credentials = String::from_utf8(decoded).map_err(|_| ())?;
        let (username, password) = credentials.split_once(':').ok_or(())?;
        let assessment = self
            .sentinel
            .pre_auth_check(remote_ip, username, "WEBDAV")
            .await;
        if assessment.recommendation != yh_safeaccess_guard::AuthRecommendation::Allow {
            return Err(());
        }
        let res = yh_user_center::check_user_by_password::CheckUserByPasswordService::check_user_by_password(&self.db, username, password).await;
        let is_success = matches!(res, Ok(Some(_)));
        self.sentinel
            .report_auth_result(remote_ip, username, "WEBDAV", is_success)
            .await;
        match res {
            Ok(Some(user)) => Ok(user),
            _ => Err(()),
        }
    }
}
