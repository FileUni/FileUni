use super::common::UserApi;
use crate::models::ResetPasswordBySecurityRequest;
use crate::services::UserService;
use axum::Extension;
use axum::{
    extract::{Json as AxumJson, State},
    response::Json,
};
use std::sync::Arc;
use yh_api_middlewares::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};
#[utoipa::path(
    post,
    path = "/api/v1/users/public/reset-password-by-security",
    request_body = ResetPasswordBySecurityRequest,
    responses(
        (status = 200, description = "Password reset successfully", body = Resp),
        (status = 400, description = "Bad request", body = Resp),
        (status = 500, description = "Internal server error", body = Resp)
    )
)]
pub async fn reset_password_by_security(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(reset_request): AxumJson<ResetPasswordBySecurityRequest>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog(
        "info",
        "Process reset password by security question request",
    );
    let identifier = reset_request.username_or_email_or_phone_or_uid.trim();
    let security_question = reset_request.security_question.trim();
    let security_answer = reset_request.security_answer.trim();
    let new_password = reset_request.new_password.trim();

    if identifier.is_empty() {
        return Err(state.error(
            &ctx,
            ErrorCode::InvalidParameter,
            "Identifier cannot be empty",
        ));
    }
    if security_question.is_empty() || security_answer.is_empty() {
        return Err(state.error(
            &ctx,
            ErrorCode::SecurityQuestionRequired,
            "Security question and answer cannot be empty",
        ));
    }
    if new_password.is_empty() {
        return Err(state.error(
            &ctx,
            ErrorCode::InvalidParameter,
            "New password cannot be empty",
        ));
    }

    if new_password.len() < 6 {
        return Err(state.error(
            &ctx,
            ErrorCode::InvalidPassword,
            "Password must be at least 6 characters long",
        ));
    }

    match UserService::reset_password_by_security(
        &state.db,
        identifier,
        security_question,
        security_answer,
        new_password,
    )
    .await
    {
        Ok(success) => {
            if success {
                yh_console_log::yhlog(
                    "info",
                    &format!("Password reset successfully for: {}", identifier),
                );
                let response_data = serde_json::json!({
                    "message": "Password reset successfully",
                    "identifier": identifier
                });
                Ok(state.create_success_response_ctx(&ctx, response_data))
            } else {
                yh_console_log::yhlog(
                    "warn",
                    &format!("Password reset failed for: {}", identifier),
                );
                Err(state.error(
                    &ctx,
                    ErrorCode::InvalidSecurityAnswer,
                    "Password reset failed, please check user information",
                ))
            }
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Password reset failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::UserOperationFailed,
                "Failed to reset password",
            ))
        }
    }
}
