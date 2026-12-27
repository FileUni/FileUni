use super::common::{
    ensure_indexed_file_by_path as ensure_indexed_nextcloud_file_by_path,
    resolve_indexed_file_by_nextcloud_id,
};
use super::direct_editing;
use super::notes::{current_notes_path_for_headers, notes_capability};
use crate::FileManagerService;
use crate::utils::normalize_logical_path_without_trailing_slash;
use axum::Extension;
use axum::extract::{Form, Json as JsonBody, Path, Query};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router, routing::get};
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use yh_console_log::yhlog;
use yh_filemanager_vfs_storage_hub::VfsStorage;
use yh_filemanager_vfs_storage_hub::business::entities::{file_index, file_share};
use yh_filemanager_vfs_storage_hub::business::services::ShareService;
use yh_filemanager_vfs_storage_hub::business::services::nextcloud::{
    derive_nextcloud_file_numeric_id, derive_nextcloud_share_numeric_id,
    nextcloud_guess_content_type, nextcloud_supports_preview,
};
use yh_filemanager_vfs_storage_hub::business::services::shares::{
    CreateShareParams, SharePermissions, UpdateShareParams, UpdateSharePermissions,
};
use yh_filemanager_vfs_storage_hub::vfs::hub::get_vfs_storage_hub;
use yh_user_center::nextcloud::auth::{AuthenticatedUser, authenticate_basic};
use yh_user_center::nextcloud::ocs::{
    OcsFormat, OcsFormatQuery, select_ocs_format, status_capability,
};
use yh_user_center::nextcloud::{
    build_public_url, build_public_url_from_origin, infer_server_origin,
};

#[derive(Debug, Deserialize)]
pub struct OcsShareQuery {
    pub format: Option<String>,
    pub path: Option<String>,
    pub reshares: Option<bool>,
    pub subfiles: Option<bool>,
    pub shared_with_me: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct OcsCreateShareForm {
    pub path: String,
    #[serde(rename = "shareType")]
    pub share_type: i32,
    #[serde(rename = "shareWith")]
    pub share_with: Option<String>,
    #[serde(rename = "publicUpload")]
    pub public_upload: Option<bool>,
    pub password: Option<String>,
    pub permissions: Option<i32>,
    pub note: Option<String>,
    pub attributes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct OcsUpdateShareBody {
    pub password: Option<String>,
    #[serde(rename = "expireDate")]
    pub expire_date: Option<String>,
    pub permissions: Option<i32>,
    pub note: Option<String>,
    pub label: Option<String>,
    #[serde(rename = "hideDownload")]
    pub hide_download: Option<bool>,
    pub attributes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DirectDownloadForm {
    #[serde(rename = "fileId")]
    pub file_id: u64,
    #[serde(rename = "expirationTime")]
    pub expiration_time: Option<u64>,
}

#[derive(Debug, Clone)]
struct ShareView {
    remote_id: u64,
    token: String,
    path: String,
    item_type: &'static str,
    item_source: u64,
    file_source: u64,
    share_type: i32,
    permissions: i32,
    created_at: i64,
    share_with: String,
    share_with_display_name: String,
    owner_id: String,
    owner_display_name: String,
    password_protected: bool,
    url: String,
    note: String,
    label: String,
    attributes: String,
    mimetype: String,
    has_preview: bool,
    expiration: Option<String>,
    hide_download: bool,
}

pub fn create_ocs_router() -> Router {
    Router::new()
        .route("/cloud/capabilities", get(get_capabilities))
        .route(
            "/apps/files_sharing/api/v1/shares",
            axum::routing::get(get_file_shares).post(create_file_share),
        )
        .route(
            "/apps/files_sharing/api/v1/shares/{id}",
            axum::routing::get(get_share_by_id)
                .put(update_share_by_id)
                .delete(delete_share_by_id),
        )
        .route(
            "/apps/files/api/v1/directEditing",
            axum::routing::get(direct_editing::get_direct_editing_info),
        )
        .route(
            "/apps/files/api/v1/directEditing/open",
            axum::routing::post(direct_editing::open_direct_editing),
        )
        .route(
            "/apps/files/api/v1/directEditing/create",
            axum::routing::post(direct_editing::create_direct_editing),
        )
        .route(
            "/apps/dav/api/v1/direct",
            axum::routing::post(get_direct_download),
        )
}

pub async fn get_capabilities(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    headers: HeaderMap,
    Query(query): Query<OcsFormatQuery>,
) -> Response {
    let format = select_ocs_format(&headers, query.format.as_deref());
    let status = status_capability();
    let mut notes = notes_capability();
    if let Some(notes_path) = current_notes_path_for_headers(db.as_ref(), &headers).await
        && let Some(notes_obj) = notes.as_object_mut()
    {
        notes_obj.insert("notes_path".to_string(), json!(notes_path));
    }
    let data = json!({
        "version": {
            "major": 31,
            "minor": 0,
            "micro": 0,
            "string": status.versionstring,
            "edition": ""
        },
        "capabilities": {
            "core": {
                "pollinterval": 60,
                "webdav-root": "remote.php/dav",
                "status": {
                    "installed": status.installed,
                    "maintenance": status.maintenance,
                    "needsDbUpgrade": status.needs_db_upgrade,
                    "version": status.version,
                    "versionstring": status.versionstring,
                    "edition": status.edition,
                    "productname": status.productname,
                    "extendedSupport": status.extended_support
                }
            },
            "notes": notes,
            "files_sharing": {
                "api_enabled": true,
                "default_permissions": 31,
                "search_min_length": 1,
                "group_sharing": false,
                "sharee": {
                    "query_lookup_default": false,
                    "always_show_unique": true
                },
                "user": {
                    "send_mail": false
                },
                "public": {
                    "enabled": true,
                    "multiple": true,
                    "upload": true,
                    "supports_upload_only": true,
                    "password": {
                        "enforced": false,
                        "askForOptionalPassword": false
                    },
                    "expire_date": {
                        "enabled": false,
                        "enforced": false
                    }
                },
                "resharing": true,
                "federation": {
                    "outgoing": false,
                    "incoming": false
                }
            },
            "files": {
                "bigfilechunking": true,
                "direct": true,
                "undelete": false,
                "versioning": false,
                "directEditing": direct_editing::direct_editing_capability(&headers)
            }
        }
    });
    match format {
        OcsFormat::Json => ocs_json_response(StatusCode::OK, "ok", 100, "OK", data),
        OcsFormat::Xml => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
            render_capabilities_xml(&data),
        )
            .into_response(),
    }
}

pub async fn get_direct_download(
    Extension(service): Extension<Arc<FileManagerService>>,
    headers: HeaderMap,
    Query(query): Query<OcsFormatQuery>,
    Form(form): Form<DirectDownloadForm>,
) -> Response {
    let format = select_ocs_format(&headers, query.format.as_deref());
    let auth = match authenticate_basic(service.db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let user_id = auth.user.id.to_string();
    let role_id = auth.user.role_id.to_string();
    let storage = match service.get_storage_by_id(&user_id, &role_id).await {
        Ok(storage) => storage,
        Err(err) => {
            yhlog(
                "error",
                &format!(
                    "Nextcloud OCS failed to resolve storage for direct download: user_id={} role_id={} file_id={} error={:?}",
                    user_id, role_id, form.file_id, err
                ),
            );
            return share_error_response(format, 500, "Failed to resolve file");
        }
    };
    let file_id = form.file_id.to_string();
    let file = match resolve_indexed_file_by_nextcloud_id(
        &service.db,
        storage.as_ref(),
        &user_id,
        "/",
        file_id.as_str(),
        |_, is_dir| !is_dir,
    )
    .await
    {
        Ok(Some(file)) => file,
        Ok(None) => return share_error_response(format, 404, "File not found"),
        Err(err) => {
            yhlog(
                "error",
                &format!(
                    "Nextcloud OCS failed to resolve indexed file for direct download: user_id={} role_id={} file_id={} error={:?}",
                    user_id, role_id, form.file_id, err
                ),
            );
            return share_error_response(format, 500, "Failed to resolve file");
        }
    };
    if file.is_dir {
        return share_error_response(format, 400, "Directories are not supported");
    }
    let expire_minutes = form.expiration_time.unwrap_or(8 * 60 * 60).div_ceil(60);
    let token = match service
        .issue_download_token_for_path(&user_id, &role_id, file.path.as_str(), expire_minutes)
        .await
    {
        Ok(token) => token,
        Err(err) => {
            yhlog(
                "error",
                &format!(
                    "Nextcloud OCS failed to create direct download: user_id={} role_id={} file_path={} error={:?}",
                    user_id, role_id, file.path, err
                ),
            );
            return share_error_response(format, 500, "Failed to create direct download");
        }
    };
    let url = build_public_url(&headers, format!("/remote.php/direct/{}", token).as_str());
    match format {
        OcsFormat::Json => ocs_json_response(StatusCode::OK, "ok", 100, "OK", json!({ "url": url })),
        OcsFormat::Xml => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ocs><meta><status>ok</status><statuscode>100</statuscode><message>OK</message></meta><data><url>{}</url></data></ocs>",
                escape_xml(url.as_str())
            ),
        )
            .into_response(),
    }
}

pub async fn get_file_shares(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    headers: HeaderMap,
    Query(query): Query<OcsShareQuery>,
) -> Response {
    let format = select_ocs_format(&headers, query.format.as_deref());
    let auth = match authenticate_basic(db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let shares = match load_shares_for_query(
        &db,
        &headers,
        &auth,
        query.path.as_deref(),
        query.subfiles.unwrap_or(false),
    )
    .await
    {
        Ok(items) => items,
        Err(response) => return response,
    };
    share_success_response(format, &shares)
}

pub async fn get_share_by_id(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<OcsShareQuery>,
) -> Response {
    let format = select_ocs_format(&headers, query.format.as_deref());
    let auth = match authenticate_basic(db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let shares = match load_shares_for_query(&db, &headers, &auth, None, false).await {
        Ok(items) => items,
        Err(response) => return response,
    };
    let Some(share) = shares
        .into_iter()
        .find(|entry| entry.remote_id.to_string() == id)
    else {
        return share_error_response(format, 404, "Share not found");
    };
    share_success_response(format, &[share])
}

pub async fn update_share_by_id(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<OcsShareQuery>,
    JsonBody(body): JsonBody<OcsUpdateShareBody>,
) -> Response {
    let format = select_ocs_format(&headers, query.format.as_deref());
    let auth = match authenticate_basic(db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let Some((share_row, file_row)) = (match load_share_record_by_remote_id(&db, &auth, &id).await {
        Ok(result) => result,
        Err(response) => return response,
    }) else {
        return share_error_response(format, 404, "Share not found");
    };
    let user_id = auth.user.id.to_string();

    let update = UpdateShareParams {
        user_id: &user_id,
        id: &share_row.id,
        password: body.password.as_ref().map(|value| {
            if value.is_empty() {
                None
            } else {
                Some(value.clone())
            }
        }),
        expire_days: body.expire_date.as_deref().map(parse_expire_days),
        max_downloads: None,
        permissions: nextcloud_update_permissions(
            body.permissions,
            share_row.can_upload,
            file_row.is_dir,
        ),
        note: body.note.as_ref().map(|value| Some(value.clone())),
        label: body.label.as_ref().map(|value| Some(value.clone())),
        attributes: body.attributes.as_ref().map(|value| Some(value.clone())),
        hide_download: body.hide_download,
    };

    let updated_share = match ShareService::update_share(db.as_ref(), update).await {
        Ok(share) => share,
        Err(err) => {
            yhlog(
                "error",
                &format!(
                    "Nextcloud OCS failed to update share: user_id={} share_id={} error={:?}",
                    user_id, share_row.id, err
                ),
            );
            return share_error_response(format, 500, "Failed to update share");
        }
    };
    let server_origin = infer_server_origin(&headers);
    let share_view = map_share_view(
        server_origin.as_deref(),
        &auth.user.username,
        &file_row,
        &updated_share,
    );
    share_success_response(format, &[share_view])
}

pub async fn delete_share_by_id(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<OcsShareQuery>,
) -> Response {
    let format = select_ocs_format(&headers, query.format.as_deref());
    let auth = match authenticate_basic(db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let Some((share_row, file_row)) = (match load_share_record_by_remote_id(&db, &auth, &id).await {
        Ok(result) => result,
        Err(response) => return response,
    }) else {
        return share_error_response(format, 404, "Share not found");
    };
    let user_id = auth.user.id.to_string();

    if ShareService::delete_share(db.as_ref(), &user_id, &share_row.id)
        .await
        .is_err()
    {
        return share_error_response(format, 500, "Failed to delete share");
    }
    let server_origin = infer_server_origin(&headers);
    let share_view = map_share_view(
        server_origin.as_deref(),
        &auth.user.username,
        &file_row,
        &share_row,
    );
    share_success_response(format, &[share_view])
}

pub async fn create_file_share(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    headers: HeaderMap,
    Query(query): Query<OcsFormatQuery>,
    Form(form): Form<OcsCreateShareForm>,
) -> Response {
    let format = select_ocs_format(&headers, query.format.as_deref());
    let auth = match authenticate_basic(db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    if form.share_type != 3 {
        return share_error_response(
            format,
            501,
            "Only public link shares are currently supported",
        );
    }

    let user_id = auth.user.id.to_string();
    let normalized_path = normalize_logical_path_without_trailing_slash(form.path.as_str());
    let Some(index_entry) = (match resolve_index_entry_for_path(&db, &auth, &normalized_path).await
    {
        Ok(entry) => entry,
        Err(response) => return response,
    }) else {
        return share_error_response(format, 404, "File not found");
    };

    let share = match ShareService::create_share(
        db.as_ref(),
        CreateShareParams {
            user_id: &user_id,
            file_index_id: &index_entry.id,
            password: form.password.clone(),
            expire_days: None,
            max_downloads: None,
            permissions: nextcloud_permissions_to_share_permissions(
                form.permissions,
                form.public_upload.unwrap_or(false),
                index_entry.is_dir,
            ),
            note: form.note.clone(),
            label: None,
            attributes: form.attributes.clone(),
            hide_download: false,
        },
    )
    .await
    {
        Ok(share) => share,
        Err(err) => {
            yhlog(
                "error",
                &format!(
                    "Nextcloud OCS failed to create share: user_id={} file_index_id={} path={} error={:?}",
                    user_id, index_entry.id, normalized_path, err
                ),
            );
            return share_error_response(format, 500, "Failed to create share");
        }
    };

    let server_origin = infer_server_origin(&headers);
    let share_view = map_share_view(
        server_origin.as_deref(),
        &auth.user.username,
        &index_entry,
        &share,
    );
    share_success_response(format, &[share_view])
}

#[allow(clippy::result_large_err)]
async fn resolve_index_entry_for_path(
    db: &Arc<DatabaseConnection>,
    auth: &AuthenticatedUser,
    normalized_path: &str,
) -> Result<Option<file_index::Model>, Response> {
    let user_id = auth.user.id.to_string();
    let Some(hub) = get_vfs_storage_hub().cloned() else {
        return Ok(None);
    };
    let storage: Arc<dyn VfsStorage> = hub
        .create_user_storage(
            Arc::clone(db),
            &user_id,
            &auth.user.role_id.to_string(),
            None,
        )
        .await
        .map_err(|err| {
            yhlog(
                "error",
                &format!(
                    "Nextcloud OCS failed to create storage while resolving path: user_id={} role_id={} path={} error={:?}",
                    user_id, auth.user.role_id, normalized_path, err
                ),
            );
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        })?;
    ensure_indexed_nextcloud_file_by_path(db, storage.as_ref(), &user_id, normalized_path)
        .await
        .map_err(|err| {
            yhlog(
                "error",
                &format!(
                    "Nextcloud OCS failed to ensure indexed path: user_id={} path={} error={:?}",
                    user_id, normalized_path, err
                ),
            );
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        })
}

#[allow(clippy::result_large_err)]
async fn load_shares_for_query(
    db: &Arc<DatabaseConnection>,
    headers: &HeaderMap,
    auth: &AuthenticatedUser,
    path: Option<&str>,
    include_subfiles: bool,
) -> Result<Vec<ShareView>, Response> {
    let user_id = auth.user.id.to_string();
    let server_origin = infer_server_origin(headers);
    let shares = if let Some(path) = path {
        let normalized = normalize_logical_path_without_trailing_slash(path);
        let index_entry = resolve_index_entry_for_path(db, auth, &normalized).await?;
        let mut query = file_share::Entity::find()
            .filter(file_share::Column::UserId.eq(user_id.as_str()))
            .filter(file_share::Column::IsDeleted.eq(false));
        let prefix = format!("{}/", normalized.trim_end_matches('/'));
        query = if include_subfiles {
            query.filter(
                file_share::Column::SnapshotPath
                    .eq(normalized.as_str())
                    .or(file_share::Column::SnapshotPath.starts_with(prefix.as_str())),
            )
        } else if let Some(index_entry) = &index_entry {
            query.filter(
                file_share::Column::FileIndexId
                    .eq(index_entry.id.as_str())
                    .or(file_share::Column::SnapshotPath.eq(normalized.as_str())),
            )
        } else {
            query.filter(file_share::Column::SnapshotPath.eq(normalized.as_str()))
        };
        query
            .all(db.as_ref())
            .await
            .map_err(|err| {
                yhlog(
                    "error",
                    &format!(
                        "Nextcloud OCS failed to load shares for path query: user_id={} path={} include_subfiles={} error={}",
                        user_id, normalized, include_subfiles, err
                    ),
                );
                StatusCode::INTERNAL_SERVER_ERROR.into_response()
            })?
            .into_iter()
            .filter_map(|share| {
                let file = index_entry
                    .clone()
                    .filter(|entry| entry.id == share.file_index_id)
                    .or_else(|| ShareService::fallback_file_from_share_snapshot(&share));
                file.map(|file| {
                    map_share_view(server_origin.as_deref(), &auth.user.username, &file, &share)
                })
            })
            .collect()
    } else {
        let share_rows = file_share::Entity::find()
            .filter(file_share::Column::UserId.eq(user_id.as_str()))
            .filter(file_share::Column::IsDeleted.eq(false))
            .all(db.as_ref())
            .await
            .map_err(|err| {
                yhlog(
                    "error",
                    &format!(
                        "Nextcloud OCS failed to load shares: user_id={} error={}",
                        user_id, err
                    ),
                );
                StatusCode::INTERNAL_SERVER_ERROR.into_response()
            })?;
        let mut out = Vec::new();
        for share in share_rows {
            let file = file_index::Entity::find()
                .filter(file_index::Column::UserId.eq(user_id.as_str()))
                .filter(file_index::Column::Id.eq(share.file_index_id.as_str()))
                .one(db.as_ref())
                .await
                .map_err(|err| {
                    yhlog(
                        "error",
                        &format!(
                            "Nextcloud OCS failed to load file index for share list: user_id={} share_id={} file_index_id={} error={}",
                            user_id, share.id, share.file_index_id, err
                        ),
                    );
                    StatusCode::INTERNAL_SERVER_ERROR.into_response()
                })?
                .or_else(|| ShareService::fallback_file_from_share_snapshot(&share));
            let Some(file) = file else {
                continue;
            };
            out.push(map_share_view(
                server_origin.as_deref(),
                &auth.user.username,
                &file,
                &share,
            ));
        }
        out
    };
    Ok(shares)
}

#[allow(clippy::result_large_err)]
async fn load_share_record_by_remote_id(
    db: &Arc<DatabaseConnection>,
    auth: &AuthenticatedUser,
    remote_id: &str,
) -> Result<Option<(file_share::Model, file_index::Model)>, Response> {
    let user_id = auth.user.id.to_string();
    let share_rows = file_share::Entity::find()
        .filter(file_share::Column::UserId.eq(user_id.as_str()))
        .filter(file_share::Column::IsDeleted.eq(false))
        .all(db.as_ref())
        .await
        .map_err(|err| {
            yhlog(
                "error",
                &format!(
                    "Nextcloud OCS failed to load shares for remote id lookup: user_id={} remote_id={} error={}",
                    user_id, remote_id, err
                ),
            );
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        })?;

    for share in share_rows {
        if derive_nextcloud_share_numeric_id(&share.id).to_string() != remote_id {
            continue;
        }
        let file = file_index::Entity::find()
            .filter(file_index::Column::UserId.eq(user_id.as_str()))
            .filter(file_index::Column::Id.eq(share.file_index_id.as_str()))
            .one(db.as_ref())
            .await
            .map_err(|err| {
                yhlog(
                    "error",
                    &format!(
                        "Nextcloud OCS failed to load file index for remote id lookup: user_id={} remote_id={} share_id={} file_index_id={} error={}",
                        user_id, remote_id, share.id, share.file_index_id, err
                    ),
                );
                StatusCode::INTERNAL_SERVER_ERROR.into_response()
            })?
            .or_else(|| ShareService::fallback_file_from_share_snapshot(&share));
        let Some(file) = file else {
            continue;
        };
        return Ok(Some((share, file)));
    }
    Ok(None)
}

fn parse_expire_days(value: &str) -> Option<u64> {
    if value.trim().is_empty() {
        return None;
    }
    let Ok(date) = chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d") else {
        return None;
    };
    let now = chrono::Utc::now().date_naive();
    let days = (date - now).num_days();
    if days <= 0 {
        Some(0)
    } else {
        Some(days as u64)
    }
}

fn nextcloud_update_permissions(
    bits: Option<i32>,
    current_upload: bool,
    is_dir: bool,
) -> UpdateSharePermissions {
    let Some(bits) = bits else {
        return UpdateSharePermissions::default();
    };
    UpdateSharePermissions {
        enable_direct: Some(true),
        can_upload: Some(if is_dir {
            (bits & 4) != 0 || current_upload
        } else {
            false
        }),
        can_update_no_create: Some((bits & 2) != 0),
        can_delete: Some((bits & 8) != 0),
    }
}

fn map_share_view(
    server_origin: Option<&str>,
    username: &str,
    file: &file_index::Model,
    share: &file_share::Model,
) -> ShareView {
    let remote_id = derive_nextcloud_share_numeric_id(&share.id);
    let file_source = derive_nextcloud_file_numeric_id(&file.user_id, &file.path);
    ShareView {
        remote_id,
        token: share.id.clone(),
        path: file.path.clone(),
        item_type: if file.is_dir { "folder" } else { "file" },
        item_source: file_source,
        file_source,
        share_type: 3,
        permissions: share_permissions_to_nextcloud_bits(share),
        created_at: share.created_at.timestamp(),
        share_with: String::new(),
        share_with_display_name: String::new(),
        owner_id: username.to_string(),
        owner_display_name: username.to_string(),
        password_protected: share.password.is_some(),
        url: build_public_url_from_origin(
            server_origin,
            format!("/index.php/s/{}", share.id).as_str(),
        ),
        note: share.note.clone().unwrap_or_default(),
        label: share.label.clone().unwrap_or_default(),
        attributes: share.attributes.clone().unwrap_or_default(),
        mimetype: if file.is_dir {
            "httpd/unix-directory".to_string()
        } else {
            nextcloud_guess_content_type(file.path.as_str()).to_string()
        },
        has_preview: nextcloud_supports_preview(file.path.as_str()),
        expiration: share
            .expire_at
            .map(|value| value.format("%Y-%m-%d").to_string()),
        hide_download: share.hide_download,
    }
}

fn share_success_response(format: OcsFormat, shares: &[ShareView]) -> Response {
    match format {
        OcsFormat::Json => ocs_json_response(
            StatusCode::OK,
            "ok",
            100,
            "OK",
            json!(shares.iter().map(share_to_json).collect::<Vec<_>>()),
        ),
        OcsFormat::Xml => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
            render_shares_xml(shares),
        )
            .into_response(),
    }
}

fn share_error_response(format: OcsFormat, status_code: u16, message: &str) -> Response {
    if status_code >= 500 {
        yhlog(
            "error",
            &format!(
                "Nextcloud OCS error response: status_code={} message={}",
                status_code, message
            ),
        );
    }
    match format {
        OcsFormat::Json => ocs_json_response(
            StatusCode::OK,
            "failure",
            status_code,
            message,
            json!({}),
        ),
        OcsFormat::Xml => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ocs><meta><status>failure</status><statuscode>{}</statuscode><message>{}</message></meta><data></data></ocs>",
                status_code,
                escape_xml(message),
            ),
        )
            .into_response(),
    }
}

fn share_to_json(share: &ShareView) -> Value {
    json!({
        "id": share.remote_id,
        "item_type": share.item_type,
        "item_source": share.item_source,
        "parent": share.item_source,
        "share_type": share.share_type,
        "share_with": share.share_with,
        "file_source": share.file_source,
        "file_target": share.path,
        "path": share.path,
        "permissions": share.permissions,
        "stime": share.created_at,
        "token": share.token,
        "url": share.url,
        "password": if share.password_protected { "set" } else { "" },
        "share_with_displayname": share.share_with_display_name,
        "share_with_displayname_unique": share.share_with_display_name,
        "note": share.note,
        "label": share.label,
        "expiration": share.expiration,
        "hide_download": share.hide_download,
        "mail_send": false,
        "uid_owner": share.owner_id,
        "uid_file_owner": share.owner_id,
        "displayname_file_owner": share.owner_display_name,
        "has_preview": if share.has_preview { 1 } else { 0 },
        "mimetype": share.mimetype,
        "attributes": share.attributes,
    })
}

fn render_shares_xml(shares: &[ShareView]) -> String {
    let elements = shares
        .iter()
        .map(render_share_element_xml)
        .collect::<Vec<_>>()
        .join("");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ocs><meta><status>ok</status><statuscode>100</statuscode><message>OK</message></meta><data>{}</data></ocs>",
        elements,
    )
}

fn render_share_element_xml(share: &ShareView) -> String {
    format!(
        "<element><id>{}</id><item_type>{}</item_type><item_source>{}</item_source><parent>{}</parent><share_type>{}</share_type><share_with>{}</share_with><file_source>{}</file_source><file_target>{}</file_target><path>{}</path><permissions>{}</permissions><stime>{}</stime><token>{}</token><url>{}</url><password>{}</password><share_with_displayname>{}</share_with_displayname><share_with_displayname_unique>{}</share_with_displayname_unique><note>{}</note><label>{}</label><expiration>{}</expiration><hide_download>{}</hide_download><uid_owner>{}</uid_owner><uid_file_owner>{}</uid_file_owner><displayname_file_owner>{}</displayname_file_owner><has_preview>{}</has_preview><mimetype>{}</mimetype><attributes>{}</attributes></element>",
        share.remote_id,
        share.item_type,
        share.item_source,
        share.item_source,
        share.share_type,
        escape_xml(&share.share_with),
        share.file_source,
        escape_xml(&share.path),
        escape_xml(&share.path),
        share.permissions,
        share.created_at,
        escape_xml(&share.token),
        escape_xml(&share.url),
        if share.password_protected { "1" } else { "" },
        escape_xml(&share.share_with_display_name),
        escape_xml(&share.share_with_display_name),
        escape_xml(&share.note),
        escape_xml(&share.label),
        escape_xml(share.expiration.as_deref().unwrap_or_default()),
        if share.hide_download { 1 } else { 0 },
        escape_xml(&share.owner_id),
        escape_xml(&share.owner_id),
        escape_xml(&share.owner_display_name),
        if share.has_preview { 1 } else { 0 },
        escape_xml(&share.mimetype),
        escape_xml(&share.attributes),
    )
}

fn nextcloud_permissions_to_share_permissions(
    bits: Option<i32>,
    public_upload: bool,
    is_dir: bool,
) -> SharePermissions {
    let bits = bits.unwrap_or(1);
    SharePermissions {
        enable_direct: true,
        can_upload: public_upload || (is_dir && (bits & 4) != 0),
        can_update_no_create: (bits & 2) != 0,
        can_delete: (bits & 8) != 0,
    }
}

fn share_permissions_to_nextcloud_bits(share: &file_share::Model) -> i32 {
    let mut bits = 1;
    if share.can_update_no_create {
        bits |= 2;
    }
    if share.can_upload {
        bits |= 4;
    }
    if share.can_delete {
        bits |= 8;
    }
    bits
}

fn render_capabilities_xml(data: &Value) -> String {
    let version = &data["version"];
    let status = &data["capabilities"]["core"]["status"];
    let files = &data["capabilities"]["files"];
    let notes = &data["capabilities"]["notes"];
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ocs>\n  <meta>\n    <status>ok</status>\n    <statuscode>100</statuscode>\n    <message>OK</message>\n  </meta>\n  <data>\n    <version>\n      <major>{}</major>\n      <minor>{}</minor>\n      <micro>{}</micro>\n      <string>{}</string>\n      <edition></edition>\n    </version>\n    <capabilities>\n      <core>\n        <pollinterval>60</pollinterval>\n        <webdav-root>remote.php/dav</webdav-root>\n        <status>\n          <installed>{}</installed>\n          <maintenance>{}</maintenance>\n          <needsDbUpgrade>{}</needsDbUpgrade>\n          <version>{}</version>\n          <versionstring>{}</versionstring>\n          <edition></edition>\n          <productname>{}</productname>\n          <extendedSupport>{}</extendedSupport>\n        </status>\n      </core>\n      <notes><api_version><element>{}</element></api_version><version>{}</version><notes_path>{}</notes_path></notes>\n      <files_sharing><api_enabled>true</api_enabled><default_permissions>31</default_permissions><search_min_length>1</search_min_length><group_sharing>false</group_sharing><sharee><query_lookup_default>false</query_lookup_default><always_show_unique>true</always_show_unique></sharee><user><send_mail>false</send_mail></user><public><enabled>true</enabled><multiple>true</multiple><upload>true</upload><supports_upload_only>true</supports_upload_only><password><enforced>false</enforced><askForOptionalPassword>false</askForOptionalPassword></password><expire_date><enabled>false</enabled><enforced>false</enforced></expire_date></public><resharing>true</resharing><federation><outgoing>false</outgoing><incoming>false</incoming></federation></files_sharing>\n      <files>\n        <bigfilechunking>{}</bigfilechunking>\n        <undelete>{}</undelete>\n        <versioning>{}</versioning>\n        <directEditing><supportsFileId>{}</supportsFileId></directEditing>\n      </files>\n    </capabilities>\n  </data>\n</ocs>",
        version["major"],
        version["minor"],
        version["micro"],
        escape_xml(version["string"].as_str().unwrap_or_default()),
        status["installed"],
        status["maintenance"],
        status["needsDbUpgrade"],
        escape_xml(status["version"].as_str().unwrap_or_default()),
        escape_xml(status["versionstring"].as_str().unwrap_or_default()),
        escape_xml(status["productname"].as_str().unwrap_or_default()),
        status["extendedSupport"],
        escape_xml(notes["api_version"][0].as_str().unwrap_or_default()),
        escape_xml(notes["version"].as_str().unwrap_or_default()),
        escape_xml(notes["notes_path"].as_str().unwrap_or_default()),
        files["bigfilechunking"],
        files["undelete"],
        files["versioning"],
        files["directEditing"]["supportsFileId"],
    )
}

fn ocs_json_response(
    status: StatusCode,
    meta_status: &str,
    status_code: u16,
    message: &str,
    data: Value,
) -> Response {
    let body = Json(json!({
        "ocs": {
            "meta": {
                "status": meta_status,
                "statuscode": status_code,
                "message": message
            },
            "data": data
        }
    }));
    (status, body).into_response()
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
