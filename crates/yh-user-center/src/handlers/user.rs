use super::common::UserApi;
use crate::models::{
    ChangePasswordRequest, DeleteAccountRequest, UpdateProfileRequest,
    UpdateSecurityQuestionRequest, UpdateUsernameRequest, UserEntitlementsResponse, UserResponse,
};
use crate::services::UserService;
use axum::Extension;
use axum::{
    extract::{Json as AxumJson, Path, State},
    http::StatusCode,
    response::Json,
};
use std::sync::Arc;
use yh_api_middlewares::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};
#[utoipa::path(
    get,
    path = "/api/v1/users/auth/me",
    responses(
        (status = 200, description = "User information retrieved successfully", body = UserResponse),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 404, description = "User not found", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn me(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog("info", "Process get current user request");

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
    let user_id = crate::utils::parse_user_id(&user_info.user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;
    match UserService::get_user_by_id(&state.db, user_id).await {
        Ok(Some(user)) => {
            let user_response = UserResponse::from(user);
            Ok(state.create_success_response_ctx(&ctx, user_response))
        }
        Ok(None) => Err(state.error(&ctx, ErrorCode::UserNotFound, "User does not exist")),
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Get user failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::UserDataAccessFailed,
                "Failed to retrieve user information",
            ))
        }
    }
}
#[utoipa::path(
    get,
    path = "/api/v1/users/auth/me/entitlements",
    responses(
        (status = 200, description = "User entitlements retrieved successfully", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn me_entitlements(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
) -> Result<Json<Resp>, AppError> {
    let user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::UserContextMissing,
            "User information missing",
        )
    })?;
    let entitlements = UserService::resolve_entitlements(
        state.db.as_ref(),
        user_info.user_id.as_ref(),
        user_info.role_id,
    )
    .await
    .map_err(|e| state.error(&ctx, ErrorCode::UserDataAccessFailed, e.to_string()))?;
    let response_data = UserEntitlementsResponse {
        user_id: user_info.user_id.to_string(),
        role_id: user_info.role_id,
        effective_permissions: entitlements
            .permissions
            .into_iter()
            .map(|p| p.to_string())
            .collect(),
        allow_overrides: entitlements
            .allow_overrides
            .into_iter()
            .map(|p| p.to_string())
            .collect(),
        deny_overrides: entitlements
            .deny_overrides
            .into_iter()
            .map(|p| p.to_string())
            .collect(),
    };
    Ok(state.create_success_response_ctx(&ctx, response_data))
}

#[utoipa::path(
    post,
    path = "/api/v1/users/auth/security-question",
    request_body = UpdateSecurityQuestionRequest,
    responses(
        (status = 200, description = "Security question updated successfully", body = UserResponse),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 400, description = "Bad Request", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn update_security_question(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(update_request): AxumJson<UpdateSecurityQuestionRequest>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog("info", "Process update security question request");

    let user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::UserContextMissing,
            "User information missing",
        )
    })?;
    let user_id = crate::utils::parse_user_id(&user_info.user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;
    let security_question = update_request.security_question.trim();
    let security_answer = update_request.security_answer.trim();

    if security_question.is_empty() || security_answer.is_empty() {
        return Err(state.error(
            &ctx,
            ErrorCode::SecurityQuestionRequired,
            "Security question and answer cannot be empty",
        ));
    }

    match UserService::update_security_question(
        &state.db,
        user_id,
        security_question,
        security_answer,
    )
    .await
    {
        Ok(success) => {
            if success {
                yh_console_log::yhlog("info", "Security question updated successfully");

                if let Ok(Some(user)) = UserService::get_user_by_id(&state.db, user_id).await {
                    let user_response = UserResponse::from(user);
                    Ok(state.create_success_response_ctx(&ctx, user_response))
                } else {
                    Err(state.error(&ctx, ErrorCode::UserNotFound, "User does not exist"))
                }
            } else {
                Err(state.error(
                    &ctx,
                    ErrorCode::ProfileUpdateFailed,
                    "Failed to update security question and answer",
                ))
            }
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Security question update failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::ProfileUpdateFailed,
                "Failed to update security question and answer",
            ))
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/users/auth/{user_id}/change-password",
    params(
        ("user_id" = String, Path, description = "User ID")
    ),
    request_body = ChangePasswordRequest,
    responses(
        (status = 200, description = "Password changed successfully", body = Resp),
        (status = 400, description = "Bad Request", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 404, description = "User does not exist", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn change_password(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(user_id): Path<String>,
    AxumJson(change_request): AxumJson<ChangePasswordRequest>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog("info", "Process change password request");

    let user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::UserContextMissing,
            "User information missing",
        )
    })?;

    if user_info.user_id.as_ref() != user_id {
        return Err(state.error(
            &ctx,
            ErrorCode::PermissionDenied,
            "Permission denied to modify another user's password",
        ));
    }
    let parsed_user_id = crate::utils::parse_user_id(&user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;

    if change_request.old_password.is_empty() || change_request.new_password.is_empty() {
        return Err(state.error(
            &ctx,
            ErrorCode::InvalidParameter,
            "Password fields cannot be empty",
        ));
    }

    match UserService::change_password(&state.db, parsed_user_id, change_request).await {
        Ok(success) => {
            if success {
                yh_console_log::yhlog("info", "Password changed successfully");
                Ok(state.create_success_response_ctx(&ctx, ()))
            } else {
                Err(state.error(
                    &ctx,
                    ErrorCode::PasswordMismatch,
                    "Invalid current password",
                ))
            }
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Change password failed: {}", e));
            let err_msg = e.to_string();
            Err(state.error(&ctx, ErrorCode::UserOperationFailed, err_msg))
        }
    }
}

#[utoipa::path(
    put,
    path = "/api/v1/users/auth/{user_id}/username",
    params(
        ("user_id" = String, Path, description = "User ID")
    ),
    request_body = UpdateUsernameRequest,
    responses(
        (status = 200, description = "Username changed successfully", body = Resp),
        (status = 400, description = "Bad Request", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 404, description = "User does not exist", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn change_username(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(user_id): Path<String>,
    AxumJson(update_request): AxumJson<UpdateUsernameRequest>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog("info", "Process change username request");

    let user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::UserContextMissing,
            "User information missing",
        )
    })?;

    if user_info.user_id.as_ref() != user_id {
        return Err(state.error(
            &ctx,
            ErrorCode::PermissionDenied,
            "Permission denied to modify another user's username",
        ));
    }
    let parsed_user_id = crate::utils::parse_user_id(&user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;

    let new_username = update_request.new_username.trim();
    if new_username.is_empty() {
        return Err(state.error(
            &ctx,
            ErrorCode::InvalidParameter,
            "New username cannot be empty",
        ));
    }

    match UserService::update_username(&state.db, parsed_user_id, new_username).await {
        Ok(success) => {
            if success {
                yh_console_log::yhlog("info", "Username changed successfully");
                Ok(state.create_success_response_ctx(&ctx, ()))
            } else {
                Err(state.error(
                    &ctx,
                    ErrorCode::UsernameAlreadyInUse,
                    "Invalid username format or already in use",
                ))
            }
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Change username failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::UserOperationFailed,
                "Failed to change username",
            ))
        }
    }
}

#[utoipa::path(
    put,
    path = "/api/v1/users/auth/{user_id}/profile",
    params(
        ("user_id" = String, Path, description = "User ID")
    ),
    request_body = UpdateProfileRequest,
    responses(
        (status = 200, description = "Profile updated successfully", body = UserResponse),
        (status = 400, description = "Bad Request", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 404, description = "User does not exist", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn update_profile(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(user_id): Path<String>,
    AxumJson(update_request): AxumJson<UpdateProfileRequest>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog("info", "Process update profile request");

    let user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::UserContextMissing,
            "User information missing",
        )
    })?;

    if user_info.user_id.as_ref() != user_id {
        return Err(state.error(
            &ctx,
            ErrorCode::PermissionDenied,
            "Permission denied to modify another user's profile",
        ));
    }
    let parsed_user_id = crate::utils::parse_user_id(&user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;

    match UserService::update_profile(&state.db, parsed_user_id, update_request).await {
        Ok(Some(user)) => {
            yh_console_log::yhlog("info", "Profile updated successfully");
            let user_response = UserResponse::from(user);
            Ok(state.create_success_response_ctx(&ctx, user_response))
        }
        Ok(None) => Err(state.error(&ctx, ErrorCode::UserNotFound, "User does not exist")),
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Update profile failed: {}", e));
            let err_msg = e.to_string();
            let code = if err_msg.contains("already been used") {
                ErrorCode::UsernameAlreadyInUse
            } else {
                ErrorCode::ProfileUpdateFailed
            };
            Err(state.error(&ctx, code, err_msg))
        }
    }
}

#[utoipa::path(
    delete,
    path = "/api/v1/users/auth/{user_id}/delete-account",
    params(
        ("user_id" = String, Path, description = "User ID")
    ),
    request_body = DeleteAccountRequest,
    responses(
        (status = 200, description = "Account deregistered successfully", body = Resp),
        (status = 400, description = "Bad Request", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 403, description = "Forbidden", body = Resp),
        (status = 404, description = "User does not exist", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn delete_account(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(user_id): Path<String>,
    AxumJson(delete_request): AxumJson<DeleteAccountRequest>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog("info", "Process delete account request");

    let user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::UserContextMissing,
            "User information missing",
        )
    })?;

    if user_info.user_id.as_ref() != user_id {
        return Err(state.error(
            &ctx,
            ErrorCode::PermissionDenied,
            "Permission denied to deregister another user's account",
        ));
    }

    if user_info.role_id == 0 {
        return Err(state.error(
            &ctx,
            ErrorCode::PermissionDenied,
            "Administrator accounts cannot be deregistered",
        ));
    }
    let parsed_user_id = crate::utils::parse_user_id(&user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;

    if delete_request.password.trim().is_empty() {
        return Err(state.error(
            &ctx,
            ErrorCode::InvalidParameter,
            "Password cannot be empty",
        ));
    }

    match UserService::delete_account(&state.db, parsed_user_id, &delete_request.password).await {
        Ok(success) => {
            if success {
                yh_console_log::yhlog("info", "Account deleted successfully");
                Ok(state.create_success_response_ctx(&ctx, ()))
            } else {
                Err(state.error(
                    &ctx,
                    ErrorCode::InvalidPassword,
                    "Password verification failed",
                ))
            }
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Delete account failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::UserOperationFailed,
                "Failed to deregister account",
            ))
        }
    }
}
