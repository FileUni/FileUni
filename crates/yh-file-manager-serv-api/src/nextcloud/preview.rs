use super::common::{EnsureIndexedFileError, resolve_indexed_file_by_nextcloud_id};
use crate::FileManagerService;
use axum::Extension;
use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use sea_orm::DbErr;
use serde::Deserialize;
use std::sync::Arc;
use yh_console_log::yhlog;
use yh_filemanager_vfs_storage_hub::business::entities::file_index;
use yh_filemanager_vfs_storage_hub::business::services::nextcloud::{
    nextcloud_guess_content_type, nextcloud_supports_image_preview_fallback,
};
use yh_user_center::nextcloud::auth::authenticate_basic;

#[derive(Debug, Deserialize)]
pub struct NextcloudPreviewQuery {
    #[serde(rename = "fileId")]
    pub file_id: Option<String>,
    pub x: Option<u32>,
    pub y: Option<u32>,
    pub a: Option<u8>,
    pub mode: Option<String>,
    #[serde(rename = "forceIcon")]
    pub force_icon: Option<u8>,
}

pub async fn get_preview(
    Extension(service): Extension<Arc<FileManagerService>>,
    headers: HeaderMap,
    Query(query): Query<NextcloudPreviewQuery>,
) -> Response {
    let auth = match authenticate_basic(service.db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let Some(file_id) = query.file_id else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let user_id = auth.user.id.to_string();
    let role_id = auth.user.role_id.to_string();
    let file = match resolve_file_by_nextcloud_id(
        service.as_ref(),
        &user_id,
        &role_id,
        file_id.as_str(),
    )
    .await
    {
        Ok(Some(file)) => file,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(err) => {
            yhlog(
                "error",
                &format!(
                    "Nextcloud preview failed to resolve file: user_id={} role_id={} file_id={} error={}",
                    user_id, role_id, file_id, err
                ),
            );
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    if file.is_dir {
        return StatusCode::NOT_FOUND.into_response();
    }

    let storage = match service.get_storage_by_id(&user_id, &role_id).await {
        Ok(storage) => storage,
        Err(err) => {
            yhlog(
                "error",
                &format!(
                    "Nextcloud preview failed to resolve storage: user_id={} role_id={} file_id={} error={}",
                    user_id, role_id, file_id, err
                ),
            );
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    let logical_path = file.path.clone();
    let (bytes, content_type) = match service
        .get_thumbnail_bytes_for_nextcloud_preview(
            Arc::clone(&storage),
            logical_path.as_str(),
            &user_id,
            &role_id,
        )
        .await
    {
        Ok(result) => result,
        Err(_) => {
            if nextcloud_supports_image_preview_fallback(logical_path.as_str()) {
                match storage.read(logical_path.as_str()).await {
                    Ok((bytes, _meta)) => (
                        bytes,
                        nextcloud_guess_content_type(logical_path.as_str()).to_string(),
                    ),
                    Err(_) => return StatusCode::NOT_FOUND.into_response(),
                }
            } else {
                return StatusCode::NOT_FOUND.into_response();
            }
        }
    };
    let mut response = (StatusCode::OK, axum::body::Body::from(bytes)).into_response();
    if let Ok(value) = content_type.parse() {
        response.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("private, max-age=600"),
    );
    response
}

pub(crate) async fn resolve_file_by_nextcloud_id(
    service: &FileManagerService,
    user_id: &str,
    role_id: &str,
    file_id: &str,
) -> Result<Option<file_index::Model>, sea_orm::DbErr> {
    let storage = match service.get_storage_by_id(user_id, role_id).await {
        Ok(storage) => storage,
        Err(_) => return Ok(None),
    };
    match resolve_indexed_file_by_nextcloud_id(
        &service.db,
        storage.as_ref(),
        user_id,
        "/",
        file_id,
        |_, is_dir| !is_dir,
    )
    .await
    {
        Ok(file) => Ok(file),
        Err(EnsureIndexedFileError::Lookup | EnsureIndexedFileError::Upsert) => {
            Err(DbErr::Custom("Failed to resolve preview file".to_string()))
        }
        Err(EnsureIndexedFileError::Storage(_)) => Ok(None),
    }
}
