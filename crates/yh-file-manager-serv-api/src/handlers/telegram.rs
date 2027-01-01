use crate::services::FileManagerService;
use axum::{
    Extension, Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use utoipa::ToSchema;
use std::sync::Arc;
use yh_api_middlewares::request_context::RequestContext;
use yh_filemanager_vfs_storage_hub::TelegramLoginStatus;
use yh_response::{AppError, Resp, error::ErrorCode};

#[derive(Debug, Deserialize, ToSchema)]
pub struct TelegramBackendRequest {
    pub backend_name: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TelegramPhoneRequest {
    pub backend_name: Option<String>,
    pub phone: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TelegramCodeRequest {
    pub backend_name: Option<String>,
    pub code: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TelegramPasswordRequest {
    pub backend_name: Option<String>,
    pub password: String,
}

fn require_admin(context: &RequestContext) -> Result<(), AppError> {
    if context.is_admin() {
        Ok(())
    } else {
        Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            context.request_id.clone(),
            context.client_ip.clone(),
        ))
    }
}

fn backend_for(
    service: &FileManagerService,
    context: &RequestContext,
    backend_name: Option<&str>,
) -> Result<(String, Arc<yh_filemanager_vfs_storage_hub::TelegramBackend>), AppError> {
    let backends = service.storage_hub.telegram_backends();
    if backends.is_empty() {
        return Err(AppError::new(
            ErrorCode::InvalidParameter,
            "No telegram storage backend is configured",
            context.request_id.clone(),
            context.client_ip.clone(),
        ));
    }
    match backend_name {
        Some(name) => backends
            .into_iter()
            .find(|(pool, _)| pool == name)
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::InvalidParameter,
                    format!("Telegram storage backend not found: {name}"),
                    context.request_id.clone(),
                    context.client_ip.clone(),
                )
            }),
        None => backends.into_iter().next().ok_or_else(|| {
            AppError::new(
                ErrorCode::InvalidParameter,
                "No telegram storage backend is configured",
                context.request_id.clone(),
                context.client_ip.clone(),
            )
        }),
    }
}

fn status_response(
    context: &RequestContext,
    backend_name: &str,
    status: TelegramLoginStatus,
) -> Result<Response, AppError> {
    let mut data = serde_json::to_value(status).map_err(|err| {
        AppError::new(
            ErrorCode::SerializationFailed,
            err.to_string(),
            context.request_id.clone(),
            context.client_ip.clone(),
        )
    })?;
    if let Some(object) = data.as_object_mut() {
        object.insert(
            "backend_name".to_string(),
            serde_json::Value::String(backend_name.to_string()),
        );
    }
    Ok((
        StatusCode::OK,
        Json(Resp::ok_with_data(
            context.request_id.clone(),
            context.client_ip.clone(),
            data,
        )),
    )
        .into_response())
}

fn login_error(context: &RequestContext, err: impl std::fmt::Display) -> AppError {
    AppError::new(
        ErrorCode::InvalidParameter,
        err.to_string(),
        context.request_id.clone(),
        context.client_ip.clone(),
    )
}

#[utoipa::path(
    get,
    path = "/api/v1/file/admin/telegram/status",
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn telegram_status(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    require_admin(&context)?;
    let (backend_name, backend) = backend_for(&service, &context, None)?;
    let status = backend
        .login_status()
        .await
        .map_err(|err| login_error(&context, err))?;
    status_response(&context, &backend_name, status)
}

#[utoipa::path(
    post,
    path = "/api/v1/file/admin/telegram/login/phone",
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn telegram_login_phone(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<TelegramPhoneRequest>,
) -> Result<Response, AppError> {
    require_admin(&context)?;
    let (backend_name, backend) = backend_for(&service, &context, req.backend_name.as_deref())?;
    let flow = backend
        .login_flow()
        .await
        .map_err(|err| login_error(&context, err))?;
    let status = flow
        .request_code(&req.phone)
        .await
        .map_err(|err| login_error(&context, err))?;
    status_response(&context, &backend_name, status)
}

#[utoipa::path(
    post,
    path = "/api/v1/file/admin/telegram/login/code",
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn telegram_login_code(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<TelegramCodeRequest>,
) -> Result<Response, AppError> {
    require_admin(&context)?;
    let (backend_name, backend) = backend_for(&service, &context, req.backend_name.as_deref())?;
    let flow = backend
        .login_flow()
        .await
        .map_err(|err| login_error(&context, err))?;
    let status = flow
        .submit_code(&req.code)
        .await
        .map_err(|err| login_error(&context, err))?;
    status_response(&context, &backend_name, status)
}

#[utoipa::path(
    post,
    path = "/api/v1/file/admin/telegram/login/password",
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn telegram_login_password(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<TelegramPasswordRequest>,
) -> Result<Response, AppError> {
    require_admin(&context)?;
    let (backend_name, backend) = backend_for(&service, &context, req.backend_name.as_deref())?;
    let flow = backend
        .login_flow()
        .await
        .map_err(|err| login_error(&context, err))?;
    let status = flow
        .submit_password(&req.password)
        .await
        .map_err(|err| login_error(&context, err))?;
    status_response(&context, &backend_name, status)
}

#[utoipa::path(
    post,
    path = "/api/v1/file/admin/telegram/rebuild-index",
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn telegram_rebuild_index(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<TelegramBackendRequest>,
) -> Result<Response, AppError> {
    require_admin(&context)?;
    let user_id = context.user_id.as_deref().ok_or_else(|| {
        AppError::unauthorized(
            "User not authenticated",
            context.request_id.clone(),
            context.client_ip.clone(),
        )
    })?;
    let (backend_name, backend) = backend_for(&service, &context, req.backend_name.as_deref())?;
    let storage = backend
        .storage_for_user(Arc::clone(&service.db), user_id)
        .await
        .map_err(|err| login_error(&context, err))?;
    let rebuilt = storage
        .rebuild_index()
        .await
        .map_err(|err| login_error(&context, err))?;
    Ok((
        StatusCode::OK,
        Json(Resp::ok_with_data(
            context.request_id.clone(),
            context.client_ip.clone(),
            serde_json::json!({ "backend_name": backend_name, "rebuilt_files": rebuilt }),
        )),
    )
        .into_response())
}
