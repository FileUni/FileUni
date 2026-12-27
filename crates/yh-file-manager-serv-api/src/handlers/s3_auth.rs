use crate::services::FileManagerService;
use axum::{
    Extension,
    response::{IntoResponse, Response},
};
use std::sync::Arc;
use yh_api_middlewares::request_context::RequestContext;
use yh_filemanager_vfs_storage_hub::business::services::UserSettingsService;
use yh_response::{AppError, Resp, error::ErrorCode};

#[utoipa::path(
    get,
    path = "/api/v1/file/s3-keys",
    responses((status = 200, description = "S3 keys retrieved successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn get_s3_keys(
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


    match UserSettingsService::get_user_settings(&service.db, user_id).await {
        Ok(Some(info)) => {
            let data = serde_json::json!({
                "access_key": info.s3_access_key,
                "secret_key": info.s3_secret_key
            });
            Ok((Resp::ok(context.request_id, context.client_ip, data)).into_response())
        }
        Ok(None) => {
            let data = serde_json::json!({
                "access_key": null,
                "secret_key": null
            });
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
    path = "/api/v1/file/s3-keys/regenerate",
    responses((status = 200, description = "S3 keys regenerated successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn regenerate_s3_keys(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    let _user_id = context.user_id.as_deref().ok_or_else(|| {
        AppError::unauthorized(
            "User not authenticated",
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    let keys = service
        .regenerate_s3_keys_for_user(&context, None)
        .await
        .map_err(|e| {
            let msg = e.to_string();
            let code = if msg.contains("No pools configured or initialized") {
                ErrorCode::StorageEngineUnavailable
            } else {
                ErrorCode::FileManagerDataAccessFailed
            };
            AppError::new(
                code,
                msg,
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
    let data = serde_json::json!({
        "access_key": keys.0,
        "secret_key": keys.1
    });
    Ok((Resp::ok(context.request_id, context.client_ip, data)).into_response())
}
