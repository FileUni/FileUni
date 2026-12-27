use super::common::{app_error_from_file_operation, map_file_operation_error_code};
use crate::file_download_token_service::verify_file_download_token;
use crate::services::FileManagerService;
use crate::services::thumbnail::ThumbnailClearScope;
use axum::{
    Extension, Json,
    extract::Query,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use utoipa::{IntoParams, ToSchema};
use yh_api_middlewares::request_context::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};
use yh_task_registry::BackgroundTaskManager;

const THUMBNAIL_ADMIN_TASK_TIMEOUT: Duration = Duration::from_secs(24 * 3600);

fn spawn_thumbnail_admin_task<F>(
    task_name: &'static str,
    task_manager: Arc<BackgroundTaskManager>,
    task_id: uuid::Uuid,
    timeout_message: &'static str,
    task: F,
) where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    tokio::spawn(async move {
        if tokio::time::timeout(THUMBNAIL_ADMIN_TASK_TIMEOUT, task)
            .await
            .is_err()
        {
            yh_console_log::yhlog(
                "error",
                &format!(
                    "Thumbnail admin task '{}' timed out after 24 hours",
                    task_name
                ),
            );
            let _ = task_manager.fail_task(task_id, timeout_message).await;
        }
    });
}
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct ThumbnailTokenQuery {
    pub file_download_token: String,
}
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct ThumbnailStatusQuery {
    pub path: String,
}
#[derive(Debug, Deserialize, ToSchema)]
pub struct ThumbnailToggleRequest {
    pub path: String,
    pub disabled: bool,
}
#[derive(Debug, Deserialize, ToSchema)]
pub struct ThumbnailClearRequest {
    pub path: Option<String>,
}
#[derive(Debug, Serialize, ToSchema)]
pub struct ThumbnailStatusResponse {
    pub disabled: bool,
}

#[utoipa::path(
    get,
    path = "/api/v1/file/thumbnail",
    params(ThumbnailTokenQuery),
    responses(
        (status = 200, description = "Thumbnail retrieved"),
        (status = 404, description = "Thumbnail not available"),
        (status = 429, description = "System busy")
    )
)]
pub async fn get_thumbnail(
    Extension(service): Extension<Arc<FileManagerService>>,
    Query(query): Query<ThumbnailTokenQuery>,
) -> Result<Response, AppError> {
    let file_download_token_key = service.get_binary_download_token_key().await.map_err(|e| {
        AppError::new(
            ErrorCode::ConfigValidationFailed,
            e.to_string(),
            "".into(),
            "".into(),
        )
    })?;
    let token_data = match verify_file_download_token(
        &query.file_download_token,
        &file_download_token_key,
    )
    .await
    {
        Ok(data) => data,
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::InvalidToken,
                format!("Invalid token: {}", e),
                "".into(),
                "".into(),
            ));
        }
    };
    let storage = service
        .storage_hub
        .create_scoped_engine_with_pool(
            service.db.to_owned(),
            &token_data.user_id,
            &token_data.role_id,
            &token_data.pool_name,
            Some(service.journal_logger.to_owned()),
        )
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::InternalError,
                e.to_string(),
                "".into(),
                "".into(),
            )
        })?;
    let logical_path = crate::utils::normalize_logical_path(&token_data.file_path);
    let (bytes, content_type) = service
        .get_thumbnail_bytes(
            storage,
            &logical_path,
            &token_data.user_id,
            &token_data.role_id,
        )
        .await
        .map_err(|e| {
            let message = e.to_string();
            map_thumbnail_error(&message)
        })?;
    let mut headers = HeaderMap::new();
    if let Ok(hv) = content_type.parse() {
        headers.insert(header::CONTENT_TYPE, hv);
    }
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("private, max-age=600"),
    );
    Ok((StatusCode::OK, headers, axum::body::Body::from(bytes)).into_response())
}

#[utoipa::path(
    get,
    path = "/api/v1/file/thumbnail/status",
    params(ThumbnailStatusQuery),
    responses((status = 200, description = "Thumbnail status", body = Resp)),
    security(("jwt" = []))
)]
pub async fn get_thumbnail_status(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Query(query): Query<ThumbnailStatusQuery>,
) -> Result<Response, AppError> {
    let storage = service.get_storage_for_user(&context).await.map_err(|e| {
        app_error_from_file_operation(
            e.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    let logical_path = crate::utils::normalize_logical_path(&query.path);
    service
        .ensure_thumbnail_allowed_for_context_path(&context, &logical_path)
        .await
        .map_err(|e| {
            app_error_from_file_operation(
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
    let info = storage.stat(&logical_path).await.map_err(|e| {
        AppError::new(
            ErrorCode::FileNotFound,
            e.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    if !info.is_dir {
        return Err(AppError::new(
            ErrorCode::DirectoryOperationNotAllowed,
            "Thumbnail status only supports directory",
            context.request_id,
            context.client_ip,
        ));
    }
    let disabled = service
        .is_thumbnail_disabled(storage, &logical_path)
        .await
        .map_err(|e| {
            app_error_from_file_operation(
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
    let data = ThumbnailStatusResponse { disabled };
    Ok((
        StatusCode::OK,
        Json(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            data,
        )),
    )
        .into_response())
}

#[utoipa::path(
    post,
    path = "/api/v1/file/thumbnail/disable",
    request_body = ThumbnailToggleRequest,
    responses((status = 200, description = "Thumbnail toggle updated", body = Resp)),
    security(("jwt" = []))
)]
pub async fn set_thumbnail_disabled(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<ThumbnailToggleRequest>,
) -> Result<Response, AppError> {
    let storage = service.get_storage_for_user(&context).await.map_err(|e| {
        app_error_from_file_operation(
            e.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    let logical_path = crate::utils::normalize_logical_path(&req.path);
    service
        .ensure_thumbnail_allowed_for_context_path(&context, &logical_path)
        .await
        .map_err(|e| {
            app_error_from_file_operation(
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
    let info = storage.stat(&logical_path).await.map_err(|e| {
        AppError::new(
            ErrorCode::FileNotFound,
            e.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    if !info.is_dir {
        return Err(AppError::new(
            ErrorCode::DirectoryOperationNotAllowed,
            "Thumbnail toggle only supports directory",
            context.request_id,
            context.client_ip,
        ));
    }
    service
        .set_thumbnail_disabled(storage, &logical_path, req.disabled)
        .await
        .map_err(|e| {
            app_error_from_file_operation(
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
    Ok((
        StatusCode::OK,
        Json(Resp::ok(
            context.request_id,
            context.client_ip,
            serde_json::json!({"disabled": req.disabled}),
        )),
    )
        .into_response())
}

#[utoipa::path(
    post,
    path = "/api/v1/file/thumbnail/clear",
    request_body = ThumbnailClearRequest,
    responses((status = 200, description = "Thumbnail cache cleared", body = Resp)),
    security(("jwt" = []))
)]
pub async fn clear_thumbnail_cache(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<ThumbnailClearRequest>,
) -> Result<Response, AppError> {
    let storage = service.get_storage_for_user(&context).await.map_err(|e| {
        app_error_from_file_operation(
            e.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    let scope = if let Some(path) = req.path {
        let logical = crate::utils::normalize_logical_path(&path);
        service
            .ensure_thumbnail_allowed_for_context_path(&context, &logical)
            .await
            .map_err(|e| {
                app_error_from_file_operation(
                    e.to_string(),
                    context.request_id.to_owned(),
                    context.client_ip.to_owned(),
                )
            })?;
        let info = storage.stat(&logical).await.map_err(|e| {
            AppError::new(
                ErrorCode::FileNotFound,
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
        if !info.is_dir {
            return Err(AppError::new(
                ErrorCode::DirectoryOperationNotAllowed,
                "Thumbnail clear only supports directory",
                context.request_id,
                context.client_ip,
            ));
        }
        ThumbnailClearScope::Directory(logical)
    } else {
        ThumbnailClearScope::All
    };
    let count = service
        .clear_thumbnail_cache(storage, scope)
        .await
        .map_err(|e| {
            app_error_from_file_operation(
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
    Ok((
        StatusCode::OK,
        Json(Resp::ok(
            context.request_id,
            context.client_ip,
            serde_json::json!({"cleared": count}),
        )),
    )
        .into_response())
}

#[utoipa::path(
    post,
    path = "/api/v1/file/admin/thumbnail/clear-all",
    responses((status = 200, description = "Thumbnail cache cleared", body = Resp)),
    security(("jwt" = []))
)]
pub async fn clear_thumbnail_cache_all_users(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(task_manager): Extension<Arc<BackgroundTaskManager>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    if !context.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            context.request_id,
            context.client_ip,
        ));
    }
    let users =
        yh_filemanager_vfs_storage_hub::business::services::UserSettingsService::list_all_settings(
            &service.db,
        )
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::DatabaseError,
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
    let total_users = users.len();
    let task_id = task_manager
        .create_task(
            "admin",
            "admin_thumbnail_clear_all",
            serde_json::json!({ "total_users": total_users }),
        )
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::TaskExecutionFailed,
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
    let service_bg = service.to_owned();
    let task_manager_bg = task_manager.to_owned();
    let timeout_task_manager = Arc::clone(&task_manager_bg);
    spawn_thumbnail_admin_task(
        "thumbnail_clear_all",
        timeout_task_manager,
        task_id,
        "Thumbnail clear-all task timed out after 24 hours",
        async move {
            let mut cleared = 0u64;
            let mut failed = 0usize;
            for (idx, user) in users.into_iter().enumerate() {
                let progress = (((idx + 1) as f64 / total_users.max(1) as f64) * 100.0) as i32;
                match service_bg.get_storage_by_user_id(&user.user_id).await {
                    Ok(storage) => match service_bg
                        .clear_thumbnail_cache(storage, ThumbnailClearScope::All)
                        .await
                    {
                        Ok(count) => {
                            cleared += count;
                        }
                        Err(err) => {
                            failed += 1;
                            yh_console_log::yhlog(
                                "warn",
                                &format!(
                                    "[task_id={task_id}] Thumbnail clear-all failed for user_id={}: {}",
                                    user.user_id, err
                                ),
                            );
                        }
                    },
                    Err(err) => {
                        failed += 1;
                        yh_console_log::yhlog(
                            "warn",
                            &format!(
                                "[task_id={task_id}] Thumbnail clear-all: build storage failed for user_id={}: {}",
                                user.user_id, err
                            ),
                        );
                        if let Err(e) = task_manager_bg
                            .update_task_full(
                                task_id,
                                progress,
                                Some("running"),
                                Some(&format!(
                                    "failed to build storage for user {}: {}",
                                    user.user_id, err
                                )),
                            )
                            .await
                        {
                            yh_console_log::yhlog(
                                "warn",
                                &format!(
                                    "[task_id={task_id}] Thumbnail clear-all: update_task_full failed: {e}"
                                ),
                            );
                        }
                    }
                }
                if let Err(e) = task_manager_bg
                    .update_task_full(
                        task_id,
                        progress,
                        Some("running"),
                        Some(&format!("cleared thumbnails: {}", cleared)),
                    )
                    .await
                {
                    yh_console_log::yhlog(
                        "warn",
                        &format!(
                            "[task_id={task_id}] Thumbnail clear-all: update_task_full failed: {e}"
                        ),
                    );
                }
            }

            if let Err(e) = task_manager_bg
                .update_task_full(
                    task_id,
                    100,
                    Some("success"),
                    Some(&format!(
                        "Cleared {} thumbnails. Failures: {}",
                        cleared, failed
                    )),
                )
                .await
            {
                yh_console_log::yhlog(
                    "warn",
                    &format!(
                        "[task_id={task_id}] Thumbnail clear-all: update_task_full failed: {e}"
                    ),
                );
            }
            let _ = task_manager_bg.success_task(task_id).await;
        },
    );
    Ok((
        StatusCode::OK,
        Json(Resp::ok(
            context.request_id,
            context.client_ip,
            serde_json::json!({"task_id": task_id, "total_users": total_users}),
        )),
    )
        .into_response())
}
fn map_thumbnail_error(message: &str) -> AppError {
    let lowered = message.to_lowercase();
    if lowered.contains("busy") {
        AppError::new(ErrorCode::TooManyAttempts, message, "".into(), "".into())
    } else if lowered.contains("generation failed") || lowered.contains("output is empty") {
        AppError::new(
            ErrorCode::ThumbnailGenerationFailed,
            message,
            "".into(),
            "".into(),
        )
    } else if lowered.contains("not supported")
        || lowered.contains("disabled")
        || lowered.contains("size")
        || lowered.contains("not configured")
    {
        AppError::new(
            ErrorCode::ThumbnailNotSupported,
            message,
            "".into(),
            "".into(),
        )
    } else if lowered.contains("not found") {
        AppError::new(ErrorCode::FileNotFound, message, "".into(), "".into())
    } else {
        let code = map_file_operation_error_code(message);
        AppError::new(code, message, "".into(), "".into())
    }
}
