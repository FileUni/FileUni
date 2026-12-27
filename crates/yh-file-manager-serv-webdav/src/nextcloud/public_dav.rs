use axum::body::Body;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use bytes::Bytes;
use dav_server::DavHandler;
use dav_server::davpath::DavPath;
use dav_server::fs::{
    DavDirEntry, DavFile, DavFileSystem, DavMetaData, DavProp, FsError, FsFuture, FsStream,
    OpenOptions,
};
use futures_util::StreamExt;
use sea_orm::{EntityTrait, QuerySelect};
use std::fmt::Debug;
use std::io::SeekFrom;
use std::sync::Arc;
use std::time::SystemTime;
use yh_console_log::yhlog;
use yh_filemanager_vfs_storage_hub::VfsStorage;
use yh_filemanager_vfs_storage_hub::business::services::ShareService;
use yh_filemanager_vfs_storage_hub::utils::resolve_share_descendant_path;

use crate::nextcloud::alias::{
    dav_options_response, resolve_alias_prefix, rewrite_webdav_href_response, sniff_propfind_mode,
};
use crate::nextcloud::{
    CommonDavPropsContext, DavPropfindMode, get_named_prop_xml_with, get_props_for_propfind_with,
    has_preview, share_attributes_xml, share_types_xml,
};
use crate::webdav_service::WebDav;

fn logical_path(path: &DavPath) -> String {
    let rel = path.as_rel_ospath().to_string_lossy();
    if rel.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", rel)
    }
}

fn map_vfs_error_to_fs_error(err: yh_filemanager_vfs_storage_hub::VfsError) -> FsError {
    match err {
        yh_filemanager_vfs_storage_hub::VfsError::NotFound(_) => FsError::NotFound,
        yh_filemanager_vfs_storage_hub::VfsError::PermissionDenied(_) => FsError::Forbidden,
        yh_filemanager_vfs_storage_hub::VfsError::QuotaExceeded => FsError::InsufficientStorage,
        yh_filemanager_vfs_storage_hub::VfsError::Io(io) => (&io).into(),
        _ => FsError::GeneralFailure,
    }
}

#[derive(Debug, Clone)]
struct PublicDavMetaData {
    info: yh_filemanager_vfs_storage_hub::VfsFileInfo,
}

impl DavMetaData for PublicDavMetaData {
    fn len(&self) -> u64 {
        self.info.size
    }

    fn modified(&self) -> dav_server::fs::FsResult<SystemTime> {
        Ok(self
            .info
            .modified
            .map(Into::into)
            .unwrap_or_else(SystemTime::now))
    }

    fn is_dir(&self) -> bool {
        self.info.is_dir
    }

    fn created(&self) -> dav_server::fs::FsResult<SystemTime> {
        Ok(self
            .info
            .modified
            .map(Into::into)
            .unwrap_or_else(SystemTime::now))
    }
}

struct PublicDavDirEntry {
    info: yh_filemanager_vfs_storage_hub::VfsFileInfo,
}

impl DavDirEntry for PublicDavDirEntry {
    fn name(&self) -> Vec<u8> {
        self.info.name.as_bytes().to_vec()
    }

    fn metadata(&self) -> FsFuture<'_, Box<dyn DavMetaData>> {
        let md = PublicDavMetaData {
            info: self.info.to_owned(),
        };
        Box::pin(async move { Ok(Box::new(md) as Box<dyn DavMetaData>) })
    }
}

struct PublicDavFile {
    path: String,
    storage: Arc<dyn VfsStorage>,
    current_pos: u64,
}

impl Debug for PublicDavFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PublicDavFile")
            .field("path", &self.path)
            .finish()
    }
}

impl DavFile for PublicDavFile {
    fn read_bytes(&mut self, count: usize) -> FsFuture<'_, Bytes> {
        let start = self.current_pos;
        let read_count = count.min(8 * 1024 * 1024);
        let end = start + read_count as u64;
        Box::pin(async move {
            let (data, _) = self
                .storage
                .read_range(&self.path, start, end)
                .await
                .map_err(map_vfs_error_to_fs_error)?;
            self.current_pos += data.len() as u64;
            Ok(data)
        })
    }

    fn write_buf(&mut self, buf: Box<dyn bytes::Buf + Send>) -> FsFuture<'_, ()> {
        let storage = Arc::clone(&self.storage);
        let path = self.path.clone();
        let mut write_pos = self.current_pos;
        Box::pin(async move {
            let mut buf = buf;
            while buf.has_remaining() {
                let chunk = buf.chunk();
                if chunk.is_empty() {
                    return Err(FsError::GeneralFailure);
                }
                let data = bytes::Bytes::copy_from_slice(chunk);
                let len = data.len();
                buf.advance(len);
                storage
                    .write_at(&path, write_pos, data)
                    .await
                    .map_err(map_vfs_error_to_fs_error)?;
                write_pos = write_pos
                    .checked_add(len as u64)
                    .ok_or(FsError::GeneralFailure)?;
            }
            self.current_pos = write_pos;
            Ok(())
        })
    }

    fn write_bytes(&mut self, buf: Bytes) -> FsFuture<'_, ()> {
        let len = buf.len() as u64;
        Box::pin(async move {
            self.storage
                .write_at(&self.path, self.current_pos, buf)
                .await
                .map_err(map_vfs_error_to_fs_error)?;
            self.current_pos += len;
            Ok(())
        })
    }

    fn seek(&mut self, pos: SeekFrom) -> FsFuture<'_, u64> {
        let storage = Arc::clone(&self.storage);
        let path = self.path.clone();
        let current_pos = self.current_pos;
        Box::pin(async move {
            let new_pos = match pos {
                SeekFrom::Start(s) => s,
                SeekFrom::Current(c) => {
                    if c >= 0 {
                        current_pos
                            .checked_add(c as u64)
                            .ok_or(FsError::GeneralFailure)?
                    } else {
                        current_pos
                            .checked_sub(c.unsigned_abs())
                            .ok_or(FsError::GeneralFailure)?
                    }
                }
                SeekFrom::End(e) => {
                    let info = storage
                        .stat(&path)
                        .await
                        .map_err(map_vfs_error_to_fs_error)?;
                    if e >= 0 {
                        info.size
                            .checked_add(e as u64)
                            .ok_or(FsError::GeneralFailure)?
                    } else {
                        info.size
                            .checked_sub(e.unsigned_abs())
                            .ok_or(FsError::GeneralFailure)?
                    }
                }
            };
            self.current_pos = new_pos;
            Ok(new_pos)
        })
    }

    fn flush(&mut self) -> FsFuture<'_, ()> {
        Box::pin(async move { Ok(()) })
    }

    fn metadata(&mut self) -> FsFuture<'_, Box<dyn DavMetaData>> {
        let storage = Arc::clone(&self.storage);
        let path = self.path.clone();
        Box::pin(async move {
            let info = storage
                .stat(&path)
                .await
                .map_err(map_vfs_error_to_fs_error)?;
            Ok(Box::new(PublicDavMetaData { info }) as Box<dyn DavMetaData>)
        })
    }
}

#[derive(Clone)]
pub struct PublicShareDavFs {
    pub storage: Arc<dyn VfsStorage>,
    pub db: Arc<sea_orm::DatabaseConnection>,
    pub share_id: Arc<str>,
    pub base_path: Arc<str>,
    pub base_is_dir: bool,
    pub can_upload: bool,
    pub can_update_no_create: bool,
    pub can_delete: bool,
    pub props_provider: Option<Arc<PublicDavPropsProvider>>,
}

impl PublicShareDavFs {
    fn actual_path(&self, dav_path: &DavPath) -> Result<String, FsError> {
        let rel = logical_path(dav_path);
        resolve_share_descendant_path(self.base_path.as_ref(), rel.as_str(), self.base_is_dir)
            .map_err(|_| FsError::Forbidden)
    }

    async fn ensure_write_allowed(
        &self,
        actual_path: &str,
        options: &OpenOptions,
    ) -> Result<(), FsError> {
        if !(options.write
            || options.append
            || options.truncate
            || options.create
            || options.create_new)
        {
            return Ok(());
        }
        let exists = self
            .storage
            .exists(actual_path)
            .await
            .map_err(map_vfs_error_to_fs_error)?;
        if exists {
            if !(self.can_update_no_create || self.can_upload) {
                return Err(FsError::Forbidden);
            }
        } else if !self.can_upload {
            return Err(FsError::Forbidden);
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct PublicDavPropsProvider {
    pub storage: Arc<dyn VfsStorage>,
    pub owner_id: Arc<str>,
    pub owner_display_name: Arc<str>,
    pub share_user_id: Arc<str>,
    pub base_path: Arc<str>,
    pub can_upload: bool,
    pub can_update_no_create: bool,
    pub can_delete: bool,
    pub note: Arc<str>,
    pub attributes: Arc<str>,
    pub hide_download: bool,
    pub include_allprop_custom_props: bool,
}

struct PublicShareRequestContext {
    share: yh_filemanager_vfs_storage_hub::business::entities::file_share::Model,
    base_file: yh_filemanager_vfs_storage_hub::business::entities::file_index::Model,
    storage: Arc<dyn VfsStorage>,
    owner_id: String,
    owner_display_name: String,
}

impl PublicDavPropsProvider {
    async fn get_props_for_path(&self, path: &str) -> Result<Vec<DavProp>, FsError> {
        let info = self
            .storage
            .stat(path)
            .await
            .map_err(map_vfs_error_to_fs_error)?;
        let file_id = yh_filemanager_vfs_storage_hub::business::services::nextcloud::derive_nextcloud_file_numeric_id(
            self.share_user_id.as_ref(),
            path,
        );
        let is_root = path == self.base_path.as_ref();
        let size = if info.is_dir {
            self.storage
                .get_recursive_size(path)
                .await
                .unwrap_or(0)
                .max(0) as u64
        } else {
            info.size
        };
        let permissions = public_permissions(
            &info,
            is_root,
            self.can_upload,
            self.can_update_no_create,
            self.can_delete,
        );
        Ok(crate::nextcloud::common_dav_props(CommonDavPropsContext {
            user_id: self.share_user_id.as_ref(),
            path,
            favorite: false,
            permissions: permissions.to_string(),
            size,
            owner_id: self.owner_id.as_ref(),
            owner_display_name: self.owner_display_name.as_ref(),
            comments_href: format!("/public.php/dav/comments/files/{}", file_id),
            has_preview: has_preview(path, &info),
            share_types_xml: share_types_xml(&[3]),
            share_attributes_xml: share_attributes_xml(
                (!self.attributes.is_empty()).then_some(self.attributes.as_ref()),
                self.hide_download,
            ),
            note: self.note.as_ref(),
            hide_download: self.hide_download,
            mount_type: "shared",
            is_mount_root: is_root,
        }))
    }

    async fn get_props_for_propfind(
        &self,
        path: &str,
        do_content: bool,
    ) -> Result<Vec<DavProp>, FsError> {
        get_props_for_propfind_with(
            path,
            do_content,
            self.include_allprop_custom_props,
            |path| {
                let path = path.to_string();
                async move { self.get_props_for_path(path.as_str()).await }
            },
        )
        .await
    }

    async fn get_named_prop(&self, path: &str, prop: DavProp) -> Result<Vec<u8>, FsError> {
        get_named_prop_xml_with(path, prop, |path| {
            let path = path.to_string();
            async move { self.get_props_for_path(path.as_str()).await }
        })
        .await
    }
}

impl DavFileSystem for PublicShareDavFs {
    fn open<'a>(
        &'a self,
        path: &'a DavPath,
        options: OpenOptions,
    ) -> FsFuture<'a, Box<dyn DavFile>> {
        let storage = Arc::clone(&self.storage);
        let db = Arc::clone(&self.db);
        let share_id = Arc::clone(&self.share_id);
        let path_result = self.actual_path(path);
        let this = self.clone();
        Box::pin(async move {
            let actual_path = path_result?;
            this.ensure_write_allowed(&actual_path, &options).await?;
            let is_write = options.write
                || options.append
                || options.truncate
                || options.create
                || options.create_new;
            if !is_write
                && let Ok(info) = storage.stat(&actual_path).await
                && !info.is_dir
            {
                let _ = ShareService::increment_view_count(db.as_ref(), share_id.as_ref()).await;
            }
            let current_pos = if options.append {
                storage
                    .stat(&actual_path)
                    .await
                    .map(|info| info.size)
                    .unwrap_or(0)
            } else {
                0
            };
            Ok(Box::new(PublicDavFile {
                path: actual_path,
                storage,
                current_pos,
            }) as Box<dyn DavFile>)
        })
    }

    fn read_dir<'a>(
        &'a self,
        path: &'a DavPath,
        _meta: dav_server::fs::ReadDirMeta,
    ) -> FsFuture<'a, FsStream<Box<dyn DavDirEntry>>> {
        let storage = Arc::clone(&self.storage);
        let path_result = self.actual_path(path);
        Box::pin(async move {
            let actual_path = path_result?;
            let entries = storage.list_stream(&actual_path).map(|res| {
                res.map(|info| Box::new(PublicDavDirEntry { info }) as Box<dyn DavDirEntry>)
                    .map_err(map_vfs_error_to_fs_error)
            });
            Ok(Box::pin(entries) as FsStream<Box<dyn DavDirEntry>>)
        })
    }

    fn metadata<'a>(&'a self, path: &'a DavPath) -> FsFuture<'a, Box<dyn DavMetaData>> {
        let storage = Arc::clone(&self.storage);
        let path_result = self.actual_path(path);
        Box::pin(async move {
            let actual_path = path_result?;
            let info = storage
                .stat(&actual_path)
                .await
                .map_err(map_vfs_error_to_fs_error)?;
            Ok(Box::new(PublicDavMetaData { info }) as Box<dyn DavMetaData>)
        })
    }

    fn create_dir<'a>(&'a self, path: &'a DavPath) -> FsFuture<'a, ()> {
        let storage = Arc::clone(&self.storage);
        let path_result = self.actual_path(path);
        let allowed = self.can_upload;
        Box::pin(async move {
            if !allowed {
                return Err(FsError::Forbidden);
            }
            let actual_path = path_result?;
            storage
                .create_dir(&actual_path)
                .await
                .map(|_| ())
                .map_err(map_vfs_error_to_fs_error)
        })
    }

    fn remove_dir<'a>(&'a self, path: &'a DavPath) -> FsFuture<'a, ()> {
        let storage = Arc::clone(&self.storage);
        let path_result = self.actual_path(path);
        let allowed = self.can_delete;
        let base_path = self.base_path.to_string();
        Box::pin(async move {
            if !allowed {
                return Err(FsError::Forbidden);
            }
            let actual_path = path_result?;
            if actual_path == base_path {
                return Err(FsError::Forbidden);
            }
            storage
                .delete(&actual_path)
                .await
                .map(|_| ())
                .map_err(map_vfs_error_to_fs_error)
        })
    }

    fn remove_file<'a>(&'a self, path: &'a DavPath) -> FsFuture<'a, ()> {
        self.remove_dir(path)
    }

    fn rename<'a>(&'a self, from: &'a DavPath, to: &'a DavPath) -> FsFuture<'a, ()> {
        let storage = Arc::clone(&self.storage);
        let from_result = self.actual_path(from);
        let to_result = self.actual_path(to);
        let can_delete = self.can_delete;
        let can_upload = self.can_upload || self.can_update_no_create;
        let base_path = self.base_path.to_string();
        Box::pin(async move {
            if !(can_delete && can_upload) {
                return Err(FsError::Forbidden);
            }
            let actual_from = from_result?;
            if actual_from == base_path {
                return Err(FsError::Forbidden);
            }
            let actual_to = to_result?;
            storage
                .move_file(&actual_from, &actual_to)
                .await
                .map(|_| ())
                .map_err(map_vfs_error_to_fs_error)
        })
    }

    fn copy<'a>(&'a self, from: &'a DavPath, to: &'a DavPath) -> FsFuture<'a, ()> {
        let storage = Arc::clone(&self.storage);
        let from_result = self.actual_path(from);
        let to_result = self.actual_path(to);
        let can_upload = self.can_upload;
        let base_path = self.base_path.to_string();
        Box::pin(async move {
            if !can_upload {
                return Err(FsError::Forbidden);
            }
            let actual_from = from_result?;
            if actual_from == base_path {
                return Err(FsError::Forbidden);
            }
            let actual_to = to_result?;
            storage
                .copy_file(&actual_from, &actual_to)
                .await
                .map(|_| ())
                .map_err(map_vfs_error_to_fs_error)
        })
    }

    fn get_quota(&self) -> FsFuture<'_, (u64, Option<u64>)> {
        Box::pin(async move {
            self.storage
                .get_quota()
                .await
                .map_err(map_vfs_error_to_fs_error)
        })
    }

    fn have_props<'a>(
        &'a self,
        _path: &'a DavPath,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = bool> + Send + 'a>> {
        Box::pin(async move { self.props_provider.is_some() })
    }

    fn get_props<'a>(&'a self, path: &'a DavPath, do_content: bool) -> FsFuture<'a, Vec<DavProp>> {
        let provider = self.props_provider.clone();
        let path_result = self.actual_path(path);
        Box::pin(async move {
            let provider = provider.ok_or(FsError::NotImplemented)?;
            let actual_path = path_result?;
            provider
                .get_props_for_propfind(&actual_path, do_content)
                .await
        })
    }

    fn get_prop<'a>(&'a self, path: &'a DavPath, prop: DavProp) -> FsFuture<'a, Vec<u8>> {
        let provider = self.props_provider.clone();
        let path_result = self.actual_path(path);
        Box::pin(async move {
            let provider = provider.ok_or(FsError::NotImplemented)?;
            let actual_path = path_result?;
            provider.get_named_prop(&actual_path, prop).await
        })
    }
}

fn extract_public_share_password(headers: &HeaderMap) -> Result<Option<String>, Box<Response>> {
    let Some(auth_header) = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
    else {
        return Ok(None);
    };
    if !auth_header.starts_with("Basic ") {
        return Err(Box::new(public_dav_auth_required_response()));
    }
    let encoded = &auth_header[6..];
    let decoded = BASE64_STANDARD
        .decode(encoded)
        .map_err(|_| Box::new(public_dav_auth_required_response()))?;
    let credentials =
        String::from_utf8(decoded).map_err(|_| Box::new(public_dav_auth_required_response()))?;
    let (username, password) = credentials
        .split_once(':')
        .ok_or_else(|| Box::new(public_dav_auth_required_response()))?;
    if username != "anonymous" && username != "fileuni" {
        return Err(Box::new(public_dav_auth_required_response()));
    }
    Ok(Some(password.to_string()))
}

fn public_dav_auth_required_response() -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::WWW_AUTHENTICATE,
        axum::http::HeaderValue::from_static("Basic realm=\"Public Share\""),
    );
    (StatusCode::UNAUTHORIZED, headers, "Unauthorized").into_response()
}

#[allow(clippy::result_large_err)]
async fn resolve_public_share_request_context(
    webdav: &WebDav,
    share_token: &str,
    password: Option<&str>,
) -> Result<PublicShareRequestContext, Response> {
    let Some((share, base_file)) =
        (match ShareService::get_share(webdav.db.as_ref(), share_token).await {
            Ok(result) => result,
            Err(err) => {
                yhlog(
                    "error",
                    &format!(
                        "Public WebDAV failed to load share: share_token={} error={}",
                        share_token, err
                    ),
                );
                return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
            }
        })
    else {
        return Err(StatusCode::NOT_FOUND.into_response());
    };
    let Some(base_file) = base_file else {
        return Err(StatusCode::NOT_FOUND.into_response());
    };

    if let Err(response) = validate_public_share_access(&share, password) {
        return Err(*response);
    }

    let user_id = yh_user_center::utils::parse_user_id(&share.user_id).map_err(|err| {
        yhlog(
            "error",
            &format!(
                "Public WebDAV failed to parse owner user ID: share_token={} user_id={} error={}",
                share_token, share.user_id, err
            ),
        );
        StatusCode::INTERNAL_SERVER_ERROR.into_response()
    })?;
    let role_id = match yh_user_center::models::users::Entity::find_by_id(user_id)
        .select_only()
        .column(yh_user_center::models::users::Column::RoleId)
        .into_tuple::<(i16,)>()
        .one(webdav.db.as_ref())
        .await
    {
        Ok(Some((role_id,))) => role_id.to_string(),
        Ok(None) => {
            yhlog(
                "error",
                &format!(
                    "Public WebDAV failed to load owner role: share_token={} user_id={} reason=user not found",
                    share_token, share.user_id
                ),
            );
            return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
        }
        Err(err) => {
            yhlog(
                "error",
                &format!(
                    "Public WebDAV failed to load owner role: share_token={} user_id={} error={}",
                    share_token, share.user_id, err
                ),
            );
            return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
        }
    };
    let owner = match yh_user_center::models::users::Entity::find_by_id(user_id)
        .one(webdav.db.as_ref())
        .await
    {
        Ok(Some(owner)) => owner,
        Ok(None) => {
            yhlog(
                "error",
                &format!(
                    "Public WebDAV failed to load owner record: share_token={} user_id={} reason=user not found",
                    share_token, share.user_id
                ),
            );
            return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
        }
        Err(err) => {
            yhlog(
                "error",
                &format!(
                    "Public WebDAV failed to load owner record: share_token={} user_id={} error={}",
                    share_token, share.user_id, err
                ),
            );
            return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
        }
    };

    let journal_logger = Arc::clone(&webdav.journal_logger);
    let journal_recorder: Arc<dyn yh_filemanager_vfs_storage_hub::vfs::VfsJournalRecorder> =
        journal_logger;
    let storage = match webdav
        .storage_hub
        .create_user_storage(
            Arc::clone(&webdav.db),
            &share.user_id,
            &role_id,
            Some(journal_recorder),
        )
        .await
    {
        Ok(storage) => storage,
        Err(err) => {
            yhlog(
                "error",
                &format!(
                    "Public WebDAV failed to create storage: share_token={} user_id={} role_id={} error={}",
                    share_token, share.user_id, role_id, err
                ),
            );
            return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
        }
    };

    Ok(PublicShareRequestContext {
        share,
        base_file,
        storage,
        owner_id: owner.username.clone(),
        owner_display_name: public_owner_display_name(&owner),
    })
}

fn validate_public_share_access(
    share: &yh_filemanager_vfs_storage_hub::business::entities::file_share::Model,
    password: Option<&str>,
) -> Result<(), Box<Response>> {
    if let Some(exp) = share.expire_at
        && exp < chrono::Utc::now()
    {
        return Err(Box::new(StatusCode::NOT_FOUND.into_response()));
    }
    if let Some(max) = share.max_downloads
        && max > 0
        && share.view_count >= max
    {
        return Err(Box::new(StatusCode::NOT_FOUND.into_response()));
    }
    if let Some(stored_hash) = &share.password {
        let Some(password) = password else {
            return Err(Box::new(public_dav_auth_required_response()));
        };
        if !ShareService::verify_password(stored_hash, password) {
            return Err(Box::new(public_dav_auth_required_response()));
        }
    }
    Ok(())
}

fn public_owner_display_name(owner: &yh_user_center::models::users::Model) -> String {
    if owner.full_name.trim().is_empty() {
        owner.username.clone()
    } else {
        owner.full_name.clone()
    }
}

pub async fn handle_public_share_request(
    webdav: &WebDav,
    req: axum::http::Request<Body>,
) -> Response {
    if req.method() == axum::http::Method::OPTIONS {
        return dav_options_response(
            "1, 2",
            "OPTIONS, PROPFIND, GET, HEAD, PUT, DELETE, MKCOL, COPY, MOVE",
        );
    }

    let original_method = req.method().clone();
    let original_uri = req.uri().clone();
    let original_path = original_uri.path().to_string();
    let (mut req, propfind_mode) = match sniff_propfind_mode(req, 1024 * 1024).await {
        Ok(result) => result,
        Err(response) => return response,
    };

    let Some(share_token) = req
        .headers()
        .get("x-fileuni-public-share-token")
        .and_then(|value| value.to_str().ok())
        .map(ToOwned::to_owned)
    else {
        return StatusCode::BAD_REQUEST.into_response();
    };

    let password = match extract_public_share_password(req.headers()) {
        Ok(password) => password,
        Err(response) => return *response,
    };

    let context =
        match resolve_public_share_request_context(webdav, &share_token, password.as_deref()).await
        {
            Ok(context) => context,
            Err(response) => return response,
        };
    let PublicShareRequestContext {
        share,
        base_file,
        storage,
        owner_id,
        owner_display_name,
    } = context;
    let storage_for_props = Arc::clone(&storage);

    let dav_fs = PublicShareDavFs {
        storage,
        db: Arc::clone(&webdav.db),
        share_id: Arc::from(share.id.clone()),
        base_path: Arc::from(base_file.path.clone()),
        base_is_dir: base_file.is_dir,
        can_upload: share.can_upload,
        can_update_no_create: share.can_update_no_create,
        can_delete: share.can_delete,
        props_provider: Some(Arc::new(PublicDavPropsProvider {
            storage: storage_for_props,
            owner_id: Arc::from(owner_id),
            owner_display_name: Arc::from(owner_display_name),
            share_user_id: Arc::from(share.user_id.clone()),
            base_path: Arc::from(base_file.path.clone()),
            can_upload: share.can_upload,
            can_update_no_create: share.can_update_no_create,
            can_delete: share.can_delete,
            note: Arc::from(share.note.clone().unwrap_or_default()),
            attributes: Arc::from(share.attributes.clone().unwrap_or_default()),
            hide_download: share.hide_download,
            include_allprop_custom_props: matches!(
                propfind_mode,
                DavPropfindMode::AllProp | DavPropfindMode::Unknown
            ),
        })),
    };

    let (alias_prefix, strip_prefix) = resolve_alias_prefix(req.headers(), req.uri().path(), "/");

    let dav_handler = DavHandler::builder()
        .filesystem(Box::new(dav_fs))
        .locksystem(dav_server::fakels::FakeLs::new())
        .strip_prefix(strip_prefix.as_str())
        .build_handler();
    *req.uri_mut() = original_uri.clone();
    match dav_handler.handle(req).await.into_response() {
        resp if resp.status() == StatusCode::MULTI_STATUS
            && (original_method.as_str() == "PROPFIND"
                || original_method.as_str() == "PROPPATCH") =>
        {
            rewrite_webdav_href_response(resp, alias_prefix.as_str()).await
        }
        resp => {
            if resp.status().is_server_error() {
                yhlog(
                    "error",
                    &format!(
                        "Public WebDAV error response: status={} method={} path={} share_token={} user_id={}",
                        resp.status().as_u16(),
                        original_method,
                        original_path,
                        share.id,
                        share.user_id
                    ),
                );
            }
            resp
        }
    }
}

fn public_permissions(
    info: &yh_filemanager_vfs_storage_hub::VfsFileInfo,
    is_root: bool,
    can_upload: bool,
    can_update_no_create: bool,
    can_delete: bool,
) -> &'static str {
    if info.is_dir {
        if is_root {
            if can_upload { "RGCK" } else { "RG" }
        } else if can_upload || can_delete {
            "RGDNVCK"
        } else {
            "RG"
        }
    } else if can_update_no_create {
        "RGDNVW"
    } else {
        "RG"
    }
}
