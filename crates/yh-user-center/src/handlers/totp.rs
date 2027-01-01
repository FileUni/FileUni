use super::common::UserApi;
use crate::models::{
    AdminResetTotpRequest, TotpBackupCodesResponse, TotpBeginRequest, TotpBeginResponse,
    TotpCodeRequest, TotpConfirmRequest, TotpStatusResponse,
};
use crate::services::UserService;
use crate::services::totp::{TotpError, TotpService};
use axum::{
    Extension,
    extract::{Json as AxumJson, Path, State},
    http::{HeaderMap, HeaderValue, header},
    response::{IntoResponse, Json},
};
use std::sync::Arc;
use yh_api_middlewares::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};

fn current_user_id(state: &UserApi, ctx: &RequestContext) -> Result<i64, AppError> {
    let user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            ctx,
            ErrorCode::UserContextMissing,
            "User information missing",
        )
    })?;
    crate::utils::parse_user_id(&user_info.user_id)
        .map_err(|error| state.error(ctx, ErrorCode::InvalidUserId, error))
}
fn map_totp_error(state: &UserApi, ctx: &RequestContext, error: TotpError) -> AppError {
    let code = match error {
        TotpError::Required => ErrorCode::TotpRequired,
        TotpError::Invalid => ErrorCode::TotpInvalid,
        TotpError::NotEnabled => ErrorCode::TotpNotEnabled,
        TotpError::AlreadyEnabled => ErrorCode::TotpAlreadyEnabled,
        TotpError::InvalidPassword => ErrorCode::InvalidPassword,
        TotpError::TooManyAttempts => ErrorCode::TooManyAttempts,
        TotpError::Internal(_) => ErrorCode::InternalError,
    };
    state.error(ctx, code, error.to_string())
}
fn no_store(json: Json<Resp>) -> impl IntoResponse {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    (headers, json)
}

#[utoipa::path(
    get,
    path = "/api/v1/users/me/totp/status",
    responses(
        (status = 200, description = "Authenticator status", body = TotpStatusResponse),
        (status = 401, description = "Unauthorized", body = Resp)
    ),
    security(("jwt" = []))
)]
pub async fn totp_status(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
) -> Result<Json<Resp>, AppError> {
    let user_id = current_user_id(&state, &ctx)?;
    let (enabled, backup_remaining) = TotpService::status(state.db.as_ref(), user_id)
        .await
        .map_err(|error| map_totp_error(&state, &ctx, error))?;
    Ok(state.create_success_response_ctx(
        &ctx,
        TotpStatusResponse {
            enabled,
            backup_remaining,
        },
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/users/me/totp/begin",
    request_body = TotpBeginRequest,
    responses(
        (status = 200, description = "Authenticator setup started", body = TotpBeginResponse),
        (status = 400, description = "Already enabled or invalid password", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp)
    ),
    security(("jwt" = []))
)]
pub async fn totp_begin(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(request): AxumJson<TotpBeginRequest>,
) -> Result<impl IntoResponse, AppError> {
    let user_id = current_user_id(&state, &ctx)?;
    let user = UserService::get_user_by_id(state.db.as_ref(), user_id)
        .await
        .map_err(|error| state.error(&ctx, ErrorCode::UserDataAccessFailed, error.to_string()))?
        .ok_or_else(|| state.error(&ctx, ErrorCode::UserNotFound, "User does not exist"))?;
    let output = TotpService::begin(state.db.as_ref(), &user, &request.password)
        .await
        .map_err(|error| {
            yh_console_log::yhlog("warn", &format!("TOTP begin failed user_id={} error={}", user_id, error));
            map_totp_error(&state, &ctx, error)
        })?;
    yh_console_log::yhlog("info", &format!("TOTP begin user_id={}", user_id));
    Ok(no_store(state.create_success_response_ctx(
        &ctx,
        TotpBeginResponse {
            secret: output.secret,
            otpauth_url: output.otpauth_url,
            setup_token: output.setup_token,
        },
    )))
}

#[utoipa::path(
    post,
    path = "/api/v1/users/me/totp/confirm",
    request_body = TotpConfirmRequest,
    responses(
        (status = 200, description = "Authenticator enabled", body = TotpBackupCodesResponse),
        (status = 400, description = "Invalid setup token or code", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp)
    ),
    security(("jwt" = []))
)]
pub async fn totp_confirm(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(request): AxumJson<TotpConfirmRequest>,
) -> Result<impl IntoResponse, AppError> {
    let user_id = current_user_id(&state, &ctx)?;
    let backup_codes = TotpService::confirm(
        state.db.as_ref(),
        user_id,
        &request.setup_token,
        &request.code,
    )
    .await
    .map_err(|error| {
        yh_console_log::yhlog("warn", &format!("TOTP confirm failed user_id={} error={}", user_id, error));
        map_totp_error(&state, &ctx, error)
    })?;
    yh_console_log::yhlog("info", &format!("TOTP confirm saved user_id={}", user_id));
    Ok(no_store(state.create_success_response_ctx(
        &ctx,
        TotpBackupCodesResponse { backup_codes },
    )))
}

#[utoipa::path(
    post,
    path = "/api/v1/users/me/totp/disable",
    request_body = TotpCodeRequest,
    responses(
        (status = 200, description = "Authenticator disabled", body = Resp),
        (status = 400, description = "Invalid code or not enabled", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp)
    ),
    security(("jwt" = []))
)]
pub async fn totp_disable(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(request): AxumJson<TotpCodeRequest>,
) -> Result<Json<Resp>, AppError> {
    let user_id = current_user_id(&state, &ctx)?;
    TotpService::disable(state.db.as_ref(), user_id, &request.code)
        .await
        .map_err(|error| {
            yh_console_log::yhlog("warn", &format!("TOTP disable failed user_id={} error={}", user_id, error));
            map_totp_error(&state, &ctx, error)
        })?;
    yh_console_log::yhlog("info", &format!("TOTP disable user_id={}", user_id));
    Ok(state.create_success_response_ctx(&ctx, serde_json::json!({})))
}

#[utoipa::path(
    post,
    path = "/api/v1/users/me/totp/regenerate",
    request_body = TotpCodeRequest,
    responses(
        (status = 200, description = "Backup codes regenerated", body = TotpBackupCodesResponse),
        (status = 400, description = "Invalid code or not enabled", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp)
    ),
    security(("jwt" = []))
)]
pub async fn totp_regenerate(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(request): AxumJson<TotpCodeRequest>,
) -> Result<impl IntoResponse, AppError> {
    let user_id = current_user_id(&state, &ctx)?;
    let backup_codes = TotpService::regenerate(state.db.as_ref(), user_id, &request.code)
        .await
        .map_err(|error| map_totp_error(&state, &ctx, error))?;
    Ok(no_store(state.create_success_response_ctx(
        &ctx,
        TotpBackupCodesResponse { backup_codes },
    )))
}

#[utoipa::path(
    post,
    path = "/api/v1/users/admin/users/{user_id}/reset-totp",
    params(("user_id" = String, Path, description = "User ID")),
    request_body = AdminResetTotpRequest,
    responses(
        (status = 200, description = "User authenticator reset", body = Resp),
        (status = 401, description = "Unauthorized or operator authenticator code required", body = Resp),
        (status = 403, description = "Forbidden", body = Resp),
        (status = 404, description = "User not found", body = Resp)
    ),
    security(("jwt" = []))
)]
pub async fn admin_reset_totp(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(user_id): Path<String>,
    request: Option<AxumJson<AdminResetTotpRequest>>,
) -> Result<Json<Resp>, AppError> {
    let operator_id = current_user_id(&state, &ctx)?;
    let target_user_id = crate::utils::parse_user_id(&user_id)
        .map_err(|error| state.error(&ctx, ErrorCode::InvalidUserId, error))?;
    let target = UserService::get_user_by_id(state.db.as_ref(), target_user_id)
        .await
        .map_err(|error| state.error(&ctx, ErrorCode::UserDataAccessFailed, error.to_string()))?;
    if target.is_none() {
        return Err(state.error(&ctx, ErrorCode::UserNotFound, "User not found"));
    }
    let operator_code = request
        .as_ref()
        .and_then(|AxumJson(body)| body.totp_code.as_deref());
    let was_enabled = TotpService::admin_reset(
        state.db.as_ref(),
        operator_id,
        operator_code,
        target_user_id,
    )
    .await
    .map_err(|error| map_totp_error(&state, &ctx, error))?;
    Ok(state.create_success_response_ctx(&ctx, serde_json::json!({"reset": was_enabled})))
}
