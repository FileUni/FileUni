use crate::about::{ReleaseArtifactKind, check_latest_release, get_runtime_version_info};
use axum::{
    Json as AxumJson,
    body::Body,
    extract::Request,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use rust_embed::RustEmbed;
#[cfg(debug_assertions)]
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use std::sync::Arc;
#[cfg(debug_assertions)]
use utoipa::ToSchema;
use yh_api_middlewares::get_context;
use yh_console_log::yhlog;
use yh_database::DbPool;
pub use yh_fast_kv_storage_hub::api::get_stats;
use yh_response::{AppError, Resp, error::ErrorCode};
use yh_task_registry::background_task_manager::types::TaskQueryRequest;
#[derive(RustEmbed)]
#[folder = "../../frontends/dist"]
#[cfg(not(tarpaulin_include))]
struct FrontendAssets;

pub async fn static_handler(req: axum::http::Request<axum::body::Body>) -> Response {
    let path_raw = req.uri().path();

    let path = if path_raw == "/" {
        "index.html".to_string()
    } else {
        path_raw.trim_start_matches('/').to_string()
    };
    match FrontendAssets::get(&path) {
        Some(content) => {
            let mime = mime_guess::from_path(&path).first_or_octet_stream();
            let data: Vec<u8> = content.data.to_vec();
            ([(axum::http::header::CONTENT_TYPE, mime.as_ref())], data).into_response()
        }
        None => {


            let mut current_path = path.as_str();
            while !current_path.is_empty() {
                if let Some((parent, _)) = current_path.rsplit_once('/') {
                    current_path = parent;
                    let index_attempt = format!("{}/index.html", current_path);
                    if let Some(content) = FrontendAssets::get(&index_attempt) {
                        let data: Vec<u8> = content.data.to_vec();
                        return ([(axum::http::header::CONTENT_TYPE, "text/html")], data)
                            .into_response();
                    }
                } else {
                    break;
                }
            }
            match FrontendAssets::get("index.html") {
                Some(content) => {
                    let data: Vec<u8> = content.data.to_vec();
                    ([(axum::http::header::CONTENT_TYPE, "text/html")], data).into_response()
                }
                None => (StatusCode::NOT_FOUND, "Frontend entry point not found").into_response(),
            }
        }
    }
}

#[cfg(debug_assertions)]
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct IpInfo {

    pub ip: String,
}

#[cfg(debug_assertions)]
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ClientIdInfo {

    pub client_id: String,
}

#[cfg_attr(debug_assertions, utoipa::path(
    get,
    path = "/api/v1/showip",
    tag = "system",
    responses(
        (status = 200, description = "Client IP address", body = Resp)
    )
))]
pub async fn showip(req: Request<Body>) -> Result<Response, AppError> {
    let context = get_context(&req);
    let data = JsonValue::Object(serde_json::Map::from_iter(vec![(
        "ip".to_string(),
        JsonValue::String((*context.client_ip).to_string()),
    )]));
    Ok(AxumJson(Resp::ok(context.request_id, context.client_ip, data)).into_response())
}

#[cfg_attr(debug_assertions, utoipa::path(
    get,
    path = "/api/v1/client-id",
    tag = "system",
    responses(
        (status = 200, description = "Client ID information", body = Resp)
    )
))]
pub async fn get_client_id(req: Request<Body>) -> Result<Response, AppError> {
    let context = get_context(&req);
    let client_id = match context.client_id.as_deref() {
        Some(value) => value,
        None => {
            yhlog(
                "warn",
                "Missing client_id in request context, using explicit fallback value",
            );
            "none"
        }
    };
    let data = serde_json::json!({
        "client_id": client_id
    });
    Ok(AxumJson(Resp::ok(context.request_id, context.client_ip, data)).into_response())
}

#[cfg_attr(debug_assertions, utoipa::path(
    get,
    path = "/api/v1/cache",
    tag = "system",
    responses(
        (status = 200, description = "Cache system status", body = Resp)
    )
))]
pub async fn cache_status(req: Request<Body>) -> Result<Response, AppError> {
    let context = get_context(&req);
    let request_id = context.request_id;
    let client_ip = context.client_ip;
    match get_stats().await {
        Ok(stats) => {
            let stats_val = match serde_json::to_value(stats) {
                Ok(v) => v,
                Err(e) => {
                    yhlog("error", &format!("Failed to serialize cache stats: {}", e));
                    return Err(AppError::new(
                        ErrorCode::InternalError,
                        "Failed to serialize cache statistics",
                        request_id,
                        client_ip,
                    ));
                }
            };
            Ok(AxumJson(Resp::ok(request_id, client_ip, stats_val)).into_response())
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Failed to get cache stats: {}", e));
            Err(AppError::new(
                ErrorCode::InternalError,
                "Failed to get cache statistics",
                request_id,
                client_ip,
            ))
        }
    }
}

#[cfg_attr(debug_assertions, utoipa::path(
    get,
    path = "/api/v1/ping",
    tag = "system",
    responses(
        (status = 200, description = "Health check", body = Resp)
    )
))]
pub async fn ping(_req: Request<Body>) -> Result<Response, AppError> {
    Ok(AxumJson(Resp::ok_default()).into_response())
}

#[cfg_attr(debug_assertions, utoipa::path(
    get,
    path = "/api/v1/system/version",
    responses(
        (status = 200, description = "Current runtime version", body = Resp)
    ),
    tag = "system"
))]
pub async fn get_public_version(req: Request<Body>) -> Result<Response, AppError> {
    let context = get_context(&req);
    let payload = get_runtime_version_info();
    Ok(AxumJson(Resp::ok_with_data(
        context.request_id,
        context.client_ip,
        payload,
    ))
    .into_response())
}

#[cfg_attr(debug_assertions, utoipa::path(
    get,
    path = "/api/v1/system/os-info",
    responses(
        (status = 200, description = "Current runtime OS information", body = Resp)
    ),
    tag = "system"
))]
pub async fn get_system_os_info(req: Request<Body>) -> Result<Response, AppError> {
    let context = get_context(&req);
    let payload = crate::get_os_info();
    Ok(AxumJson(Resp::ok_with_data(
        context.request_id,
        context.client_ip,
        payload,
    ))
    .into_response())
}

#[cfg_attr(debug_assertions, utoipa::path(
    get,
    path = "/api/v1/admin/about/latest-release",
    responses(
        (status = 200, description = "Latest release information for current server target", body = Resp)
    ),
    tag = "Admin: About",
    security(("jwt" = []))
))]
pub async fn admin_check_latest_release(
    axum::Extension(db): axum::Extension<Arc<DbPool>>,
    req: Request<Body>,
) -> Result<Response, AppError> {
    let context = get_context(&req);
    let Some(user_info) = &context.user_info else {
        return Err(AppError::new(
            ErrorCode::Unauthorized,
            "Authentication required",
            context.request_id,
            context.client_ip,
        ));
    };

    let allowed = yh_user_center::services::UserService::has_permission(
        db.as_ref(),
        user_info.user_id.as_ref(),
        user_info.role_id,
        "admin.access",
    )
    .await
    .map_err(|error| {
        yhlog(
            "error",
            &format!(
                "Failed to evaluate admin permission for about latest release: {}",
                error
            ),
        );
        AppError::new(
            ErrorCode::InternalError,
            "Failed to validate admin permission",
            Arc::clone(&context.request_id),
            Arc::clone(&context.client_ip),
        )
    })?;

    if !allowed {
        return Err(AppError::new(
            ErrorCode::Forbidden,
            "Admin access required",
            context.request_id,
            context.client_ip,
        ));
    }

    let current_version = get_runtime_version_info().version;
    let payload = check_latest_release(&current_version, ReleaseArtifactKind::Cli)
        .await
        .map_err(|error| {
            yhlog(
                "error",
                &format!(
                    "Failed to check latest release for CLI about modal: {}",
                    error
                ),
            );
            AppError::new(
                ErrorCode::InternalError,
                "Failed to check latest release",
                Arc::clone(&context.request_id),
                Arc::clone(&context.client_ip),
            )
        })?;

    Ok(AxumJson(Resp::ok_with_data(
        context.request_id,
        context.client_ip,
        payload,
    ))
    .into_response())
}


#[cfg_attr(debug_assertions, utoipa::path(
    post,
    path = "/api/v1/admin/system/tasks/query",
    request_body = TaskQueryRequest,
    responses(
        (status = 200, description = "Task list", body = Resp)
    ),
    tag = "Admin: System",
    security(("jwt" = []))
))]
pub async fn admin_query_tasks(
    axum::Extension(task_manager): axum::Extension<Arc<yh_task_registry::BackgroundTaskManager>>,
    req: Request<Body>,
) -> Result<Response, AppError> {
    let (parts, body) = req.into_parts();


    let req_for_context = Request::from_parts(parts, Body::empty());
    let context = get_context(&req_for_context);
    let is_admin = context.is_admin();
    let request_id = context.request_id;
    let client_ip = context.client_ip;

    if !is_admin {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            request_id,
            client_ip,
        ));
    }

    let bytes = match axum::body::to_bytes(body, usize::MAX).await {
        Ok(v) => v,
        Err(e) => {
            yhlog("error", &format!("Failed to read request body: {}", e));
            return Err(AppError::new(
                ErrorCode::InvalidParameter,
                "Failed to read request body",
                request_id,
                client_ip,
            ));
        }
    };
    let query: TaskQueryRequest = match serde_json::from_slice(&bytes) {
        Ok(v) => v,
        Err(e) => {
            yhlog("error", &format!("Failed to parse request body: {}", e));
            return Err(AppError::new(
                ErrorCode::InvalidParameter,
                "Invalid JSON body",
                request_id,
                client_ip,
            ));
        }
    };
    match task_manager.query_tasks(query).await {
        Ok((tasks, total)) => {
            let data = serde_json::json!({
                "tasks": tasks,
                "total": total
            });
            Ok(AxumJson(Resp::ok_with_data(request_id, client_ip, data)).into_response())
        }
        Err(e) => {
            yhlog("error", &format!("Failed to query tasks: {}", e));
            Err(AppError::new(
                ErrorCode::InternalError,
                "Failed to query tasks",
                request_id,
                client_ip,
            ))
        }
    }
}

#[cfg_attr(debug_assertions, utoipa::path(
    post,
    path = "/api/v1/admin/system/tasks/cancel/{id}",
    params(
        ("id" = uuid::Uuid, Path, description = "Task ID")
    ),
    responses(
        (status = 200, description = "Task cancelled", body = Resp)
    ),
    tag = "Admin: System",
    security(("jwt" = []))
))]
pub async fn admin_cancel_task(
    axum::Extension(task_manager): axum::Extension<Arc<yh_task_registry::BackgroundTaskManager>>,
    axum::extract::Path(id): axum::extract::Path<uuid::Uuid>,
    req: Request<Body>,
) -> Result<Response, AppError> {
    let context = get_context(&req);
    if !context.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            context.request_id,
            context.client_ip,
        ));
    }
    match task_manager.cancel_task(id).await {
        Ok(success) => {
            if success {
                Ok(AxumJson(Resp::ok_empty(context.request_id, context.client_ip)).into_response())
            } else {
                Err(AppError::new(
                    ErrorCode::TaskNotFound,
                    "Task not found or not in cancelable state",
                    context.request_id,
                    context.client_ip,
                ))
            }
        }
        Err(e) => {
            yhlog("error", &format!("Failed to cancel task: {}", e));
            Err(AppError::new(
                ErrorCode::InternalError,
                "Failed to cancel task",
                context.request_id,
                context.client_ip,
            ))
        }
    }
}

#[cfg_attr(debug_assertions, utoipa::path(
    get,
    path = "/api/v1/admin/system/tasks/scheduled",
    responses(
        (status = 200, description = "Scheduled jobs status", body = Resp)
    ),
    tag = "Admin: System",
    security(("jwt" = []))
))]
pub async fn admin_get_scheduled_jobs(
    axum::Extension(task_manager): axum::Extension<Arc<yh_task_registry::BackgroundTaskManager>>,
    req: Request<Body>,
) -> Result<Response, AppError> {
    let context = get_context(&req);
    if !context.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            context.request_id,
            context.client_ip,
        ));
    }
    match task_manager.get_scheduled_jobs_status().await {
        Ok(jobs) => Ok(AxumJson(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            jobs,
        ))
        .into_response()),
        Err(e) => {
            yhlog("error", &format!("Failed to get scheduled jobs: {}", e));
            Err(AppError::new(
                ErrorCode::InternalError,
                "Failed to get scheduled jobs",
                context.request_id,
                context.client_ip,
            ))
        }
    }
}
