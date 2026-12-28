use super::common::UserApi;
use crate::services::UserService;
use crate::services::totp::{TotpError, TotpService};
use axum::Extension;
use axum::{
    extract::{Json as AxumJson, Path, State},
    response::Json,
};
use serde_json;
use std::sync::Arc;
use yh_api_middlewares::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};
#[axum::debug_handler]
#[utoipa::path(
    get,
    path = "/api/v1/users/auth/sessions",
    responses(
        (status = 200, description = "Sessions retrieved successfully", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 500, description = "Internal server error", body = Resp)
    )
)]
pub async fn get_sessions(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog("info", "Process get sessions request");
    let user_info = ctx.user_info.as_ref().ok_or_else(|| {
        yh_console_log::yhlog(
            "error",
            "User info missing in RequestContext despite JWT middleware",
        );
        state.error(
            &ctx,
            ErrorCode::UserContextMissing,
            "User information missing",
        )
    })?;
    let user_id_str = user_info.user_id.as_ref();
    let current_sid = user_info.session_id.as_deref();
    match UserService::get_user_sessions(&state.db, user_id_str, current_sid).await {
        Ok((sessions, total, max_devices, can_add_more)) => {
            let response_data = serde_json::json!({
                "sessions": sessions,
                "total": total,
                "max_devices": max_devices,
                "can_add_more": can_add_more
            });
            Ok(state.create_success_response_ctx(&ctx, response_data))
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Get sessions failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::SessionOperationFailed,
                "Failed to retrieve session list",
            ))
        }
    }
}

#[utoipa::path(
    delete,
    path = "/api/v1/users/auth/sessions/{session_id}",
    params(
        ("session_id" = String, Path, description = "Session ID")
    ),
    responses(
        (status = 200, description = "Session deleted successfully", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 404, description = "Session not found", body = Resp),
        (status = 500, description = "Internal server error", body = Resp)
    )
)]
pub async fn delete_session(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(session_id): Path<String>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog(
        "info",
        &format!("Process delete session request: {}", session_id),
    );
    let user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::UserContextMissing,
            "User information missing",
        )
    })?;
    let user_id_str = user_info.user_id.as_ref();
    match UserService::delete_session(&state.db, user_id_str, &session_id).await {
        Ok(true) => {
            yh_console_log::yhlog(
                "info",
                &format!("Session deleted successfully: {}", session_id),
            );
            Ok(state.create_success_response_ctx(
                &ctx,
                serde_json::json!({"message": "Session logged out successfully"}),
            ))
        }
        Ok(false) => Err(state.error(&ctx, ErrorCode::SessionNotFound, "Session not found")),
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Delete session failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::SessionOperationFailed,
                "Failed to logout session",
            ))
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/users/auth/sessions/batch-delete",
    request_body = BatchDeleteSessionsRequest,
    responses(
        (status = 200, description = "Sessions deleted successfully", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 500, description = "Internal server error", body = Resp)
    )
)]
pub async fn batch_delete_sessions(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(request): AxumJson<BatchDeleteSessionsRequest>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog(
        "info",
        &format!(
            "Process batch delete sessions request: {} sessions",
            request.session_ids.len()
        ),
    );
    let user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::UserContextMissing,
            "User information missing",
        )
    })?;
    let user_id_str = user_info.user_id.as_ref();
    if request.session_ids.is_empty() {
        return Err(state.error(
            &ctx,
            ErrorCode::InvalidParameter,
            "Session ID list cannot be empty",
        ));
    }
    match UserService::batch_delete_sessions(&state.db, user_id_str, &request.session_ids).await {
        Ok(deleted_count) => {
            yh_console_log::yhlog(
                "info",
                &format!(
                    "Batch delete sessions successful: {} sessions deleted",
                    deleted_count
                ),
            );
            let response_data = serde_json::json!({
                "deleted_count": deleted_count,
                "message": format!("Successfully logged out {} sessions", deleted_count)
            });
            Ok(state.create_success_response_ctx(&ctx, response_data))
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Batch delete sessions failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::SessionOperationFailed,
                "Failed to perform batch logout",
            ))
        }
    }
}
#[derive(serde::Deserialize, utoipa::ToSchema)]
pub struct BatchDeleteSessionsRequest {
    pub session_ids: Vec<String>,
}
#[derive(serde::Deserialize, utoipa::ToSchema)]
pub struct PublicSessionRequest {
    pub username_or_email_or_phone_or_uid: String,
    pub password: String,
    pub totp_code: Option<String>,
}
async fn verify_public_session_totp(
    state: &UserApi,
    ctx: &RequestContext,
    user_id: i64,
    totp_code: Option<&str>,
) -> Result<(), AppError> {
    TotpService::verify_session_access(state.db.as_ref(), user_id, totp_code)
        .await
        .map_err(|error| {
            let code = match error {
                TotpError::Required => ErrorCode::TotpRequired,
                TotpError::Invalid => ErrorCode::TotpInvalid,
                TotpError::TooManyAttempts => ErrorCode::TooManyAttempts,
                _ => ErrorCode::InternalError,
            };
            state.error(ctx, code, error.to_string())
        })
}
#[utoipa::path(
    post,
    path = "/api/v1/users/public/sessions/list",
    request_body = PublicSessionRequest,
    responses(
        (status = 200, description = "Sessions retrieved successfully", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 500, description = "Internal server error", body = Resp)
    )
)]
pub async fn public_get_sessions(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(request): AxumJson<PublicSessionRequest>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog("info", "Process public get sessions request");
    let user = crate::check_user_by_password::CheckUserByPasswordService::check_user_by_password(
        &state.db,
        &request.username_or_email_or_phone_or_uid,
        &request.password,
    )
    .await;
    let user = match user {
        Ok(Some(info)) => info,
        Ok(None) => {
            return Err(state.error(
                &ctx,
                ErrorCode::InvalidCredentials,
                "Invalid username or password",
            ));
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Public get sessions failed: {}", e));
            return Err(state.error(
                &ctx,
                ErrorCode::SessionOperationFailed,
                "Failed to retrieve session list",
            ));
        }
    };

    if user.status == "inactive" {
        return Err(state.error(
            &ctx,
            ErrorCode::AccountDisabled,
            "User account has been disabled",
        ));
    }
    verify_public_session_totp(&state, &ctx, user.id, request.totp_code.as_deref()).await?;
    let user_id_str = user.id.to_string();
    match UserService::get_user_sessions(&state.db, &user_id_str, None).await {
        Ok((sessions, total, max_devices, can_add_more)) => {
            let response_data = serde_json::json!({
                "sessions": sessions,
                "total": total,
                "max_devices": max_devices,
                "can_add_more": can_add_more
            });
            Ok(state.create_success_response_ctx(&ctx, response_data))
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Get sessions failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::SessionOperationFailed,
                "Failed to retrieve session list",
            ))
        }
    }
}
#[derive(serde::Deserialize, utoipa::ToSchema)]
pub struct PublicSessionDeleteRequest {
    pub username_or_email_or_phone_or_uid: String,
    pub password: String,
    pub session_id: String,
    pub totp_code: Option<String>,
}

#[utoipa::path(
    post,
    path = "/api/v1/users/public/sessions/delete",
    request_body = PublicSessionDeleteRequest,
    responses(
        (status = 200, description = "Session deleted successfully", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 404, description = "Session not found", body = Resp),
        (status = 500, description = "Internal server error", body = Resp)
    )
)]
pub async fn public_delete_session(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(request): AxumJson<PublicSessionDeleteRequest>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog("info", "Process public delete session request");

    let user = crate::check_user_by_password::CheckUserByPasswordService::check_user_by_password(
        &state.db,
        &request.username_or_email_or_phone_or_uid,
        &request.password,
    )
    .await;
    let user = match user {
        Ok(Some(info)) => info,
        Ok(None) => {
            return Err(state.error(
                &ctx,
                ErrorCode::InvalidCredentials,
                "Invalid username or password",
            ));
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Public delete session failed: {}", e));
            return Err(state.error(
                &ctx,
                ErrorCode::SessionOperationFailed,
                "Failed to logout session",
            ));
        }
    };

    if user.status == "inactive" {
        return Err(state.error(
            &ctx,
            ErrorCode::AccountDisabled,
            "User account has been disabled",
        ));
    }
    verify_public_session_totp(&state, &ctx, user.id, request.totp_code.as_deref()).await?;
    let user_id_str = user.id.to_string();
    match UserService::delete_session(&state.db, &user_id_str, &request.session_id).await {
        Ok(true) => {
            yh_console_log::yhlog(
                "info",
                &format!("Session deleted successfully: {}", request.session_id),
            );
            Ok(state.create_success_response_ctx(
                &ctx,
                serde_json::json!({"message": "Session logged out successfully"}),
            ))
        }
        Ok(false) => Err(state.error(&ctx, ErrorCode::SessionNotFound, "Session not found")),
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Delete session failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::SessionOperationFailed,
                "Failed to logout session",
            ))
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/users/public/sessions/delete-all",
    request_body = PublicSessionRequest,
    responses(
        (status = 200, description = "All sessions deleted successfully", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 500, description = "Internal server error", body = Resp)
    )
)]
pub async fn public_delete_all_sessions(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(request): AxumJson<PublicSessionRequest>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog("info", "Process public delete all sessions request");

    let user = crate::check_user_by_password::CheckUserByPasswordService::check_user_by_password(
        &state.db,
        &request.username_or_email_or_phone_or_uid,
        &request.password,
    )
    .await;
    let user = match user {
        Ok(Some(info)) => info,
        Ok(None) => {
            return Err(state.error(
                &ctx,
                ErrorCode::InvalidCredentials,
                "Invalid username or password",
            ));
        }
        Err(e) => {
            yh_console_log::yhlog(
                "error",
                &format!("Public delete all sessions failed: {}", e),
            );
            return Err(state.error(
                &ctx,
                ErrorCode::SessionOperationFailed,
                "Failed to logout all sessions",
            ));
        }
    };

    if user.status == "inactive" {
        return Err(state.error(
            &ctx,
            ErrorCode::AccountDisabled,
            "User account has been disabled",
        ));
    }
    verify_public_session_totp(&state, &ctx, user.id, request.totp_code.as_deref()).await?;
    let user_id_str = user.id.to_string();

    let (sessions, _, _, _) =
        match UserService::get_user_sessions(&state.db, &user_id_str, None).await {
            Ok(result) => result,
            Err(e) => {
                yh_console_log::yhlog("error", &format!("Get sessions failed: {}", e));
                return Err(state.error(
                    &ctx,
                    ErrorCode::SessionOperationFailed,
                    "Failed to retrieve session list",
                ));
            }
        };

    let session_ids: Vec<String> = sessions.into_iter().map(|s| s.id).collect();
    if session_ids.is_empty() {
        return Ok(state.create_success_response_ctx(
            &ctx,
            serde_json::json!({"message": "No active sessions found"}),
        ));
    }
    match UserService::batch_delete_sessions(&state.db, &user_id_str, &session_ids).await {
        Ok(deleted_count) => {
            yh_console_log::yhlog(
                "info",
                &format!(
                    "All sessions deleted successfully: {} sessions deleted",
                    deleted_count
                ),
            );
            let response_data = serde_json::json!({
                "deleted_count": deleted_count,
                "message": format!("Successfully logged out {} sessions", deleted_count)
            });
            Ok(state.create_success_response_ctx(&ctx, response_data))
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Batch delete sessions failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::SessionOperationFailed,
                "Failed to logout all sessions",
            ))
        }
    }
}
