use crate::services::FileManagerService;
use axum::{
    Extension, Json,
    response::{IntoResponse, Response},
};
use std::sync::Arc;
use yh_api_middlewares::request_context::RequestContext;
use yh_filemanager_vfs_storage_hub::business::services::SshKeyService;
use yh_response::{AppError, Resp, error::ErrorCode};

#[utoipa::path(
    get,
    path = "/api/v1/file/ssh-key",
    responses((status = 200, description = "SSH keys retrieved successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn get_ssh_key(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    let user_id = context.user_id.as_deref().ok_or_else(|| {
        AppError::unauthorized(
            "User not authenticated",
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    match SshKeyService::list_keys(&service.db, user_id).await {
        Ok(keys) => {
            let data = serde_json::to_value(keys).map_err(|e| {
                AppError::new(
                    ErrorCode::SerializationFailed,
                    e.to_string(),
                    context.request_id.to_owned(),
                    context.client_ip.to_owned(),
                )
            })?;
            Ok((Resp::ok(context.request_id, context.client_ip, data)).into_response())
        }
        Err(e) => Err(AppError::new(
            ErrorCode::FileManagerDataAccessFailed,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/ssh-key",
    request_body = serde_json::Value,
    responses((status = 200, description = "SSH key saved successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn set_ssh_key(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<serde_json::Value>,
) -> Result<Response, AppError> {
    let user_id = context.user_id.as_deref().ok_or_else(|| {
        AppError::unauthorized(
            "User not authenticated",
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    let key_name = req
        .get("key_name")
        .and_then(|v| v.as_str())
        .map_or("default", |v| v);
    let public_key = req
        .get("public_key")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            AppError::new(
                ErrorCode::InvalidParameter,
                "Public key is required",
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
    if public_key.is_empty() {
        return Err(AppError::new(
            ErrorCode::InvalidParameter,
            "Public key is required",
            context.request_id,
            context.client_ip,
        ));
    }
    match SshKeyService::add_key(&service.db, user_id, key_name, public_key, None).await {
        Ok(_) => Ok((Resp::ok_empty(context.request_id, context.client_ip)).into_response()),
        Err(e) => Err(AppError::new(
            ErrorCode::FileManagerDataAccessFailed,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}

#[utoipa::path(
    delete,
    path = "/api/v1/file/ssh-key",
    request_body = serde_json::Value,
    responses((status = 200, description = "SSH key deleted successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn delete_ssh_key(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<serde_json::Value>,
) -> Result<Response, AppError> {
    let user_id = context.user_id.as_deref().ok_or_else(|| {
        AppError::unauthorized(
            "User not authenticated",
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    let key_id = req.get("id").and_then(|v| v.as_str()).ok_or_else(|| {
        AppError::new(
            ErrorCode::InvalidParameter,
            "Key ID is required",
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    if key_id.is_empty() {
        return Err(AppError::new(
            ErrorCode::InvalidParameter,
            "Key ID is required",
            context.request_id,
            context.client_ip,
        ));
    }
    match SshKeyService::delete_key(&service.db, user_id, key_id).await {
        Ok(_) => Ok((Resp::ok_empty(context.request_id, context.client_ip)).into_response()),
        Err(e) => Err(AppError::new(
            ErrorCode::FileManagerDataAccessFailed,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}
