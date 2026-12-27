use super::common::UserApi;
use crate::models::{
    ForgotPasswordOptionsResponse, ForgotPasswordRequest, ResetPasswordBySecurityRequest,
    ResetPasswordRequest, VerifyCaptchaCodeRequest, VerifySecurityQuestionRequest,
    VerifySecurityQuestionResponse,
};
use crate::services::UserService;
use crate::utils::mask_identifier;
use axum::{
    Extension,
    extract::{Json as AxumJson, State},
    response::Json,
};
use std::sync::Arc;
use yh_api_middlewares::RequestContext;
use yh_captcha_code::{CaptchaPolicyInput, RiskTargetType, evaluate_captcha_policy};
use yh_response::{AppError, Resp, error::ErrorCode};

#[utoipa::path(
    post,
    path = "/api/v1/users/public/forgot-password/options",
    request_body = ForgotPasswordRequest,
    responses(
        (status = 200, description = "Get forgot password options", body = Resp),
        (status = 404, description = "User not found", body = Resp)
    )
)]
pub async fn forgot_password_options(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(req): AxumJson<ForgotPasswordRequest>,
) -> Result<Json<Resp>, AppError> {
    let normalized_identifier =
        crate::services::BloomService::normalize_identifier(&req.username_or_email_or_phone_or_uid);
    let identifier = normalized_identifier.trim();
    let policy = evaluate_captcha_policy(CaptchaPolicyInput {
        sentinel: &state.sentinel,
        client_ip: &ctx.client_ip,
        client_id: ctx.client_id.as_deref(),
        action: "FORGOT_OPTIONS",
        identifier: Some(identifier),
        user_id: None,
        risk_target: Some(identifier),
        risk_target_type: Some(RiskTargetType::Identifier),
    })
    .await;
    if policy.deny_request {
        return Err(state.error(&ctx, ErrorCode::TooManyAttempts, "Too many failed attempts"));
    }
    if policy.require_captcha {
        let captcha_token = req.captcha_token.as_deref().ok_or_else(|| {
            state.error(&ctx, ErrorCode::CaptchaRequired, "Captcha token required")
        })?;
        let verify_res = yh_captcha_code::CaptchaService::verify_captcha_challenge(
            captcha_token,
            req.captcha_code.as_deref(),
            Some(&ctx.client_ip),
            ctx.client_id.as_deref(),
        )
        .await;
        if !verify_res.success {
            if verify_res.token_invalidated {
                return Err(state.error(
                    &ctx,
                    ErrorCode::CaptchaRequired,
                    "Captcha expired or max attempts reached",
                ));
            }
            return Err(state.error(&ctx, ErrorCode::InvalidCaptcha, "Invalid captcha"));
        }
    }
    if !crate::services::BloomService::check_identifier(identifier).await {
        state
            .sentinel
            .report_auth_result(&ctx.client_ip, identifier, "FORGOT_OPTIONS", false)
            .await;
        return Err(state.error(&ctx, ErrorCode::UserNotFound, "User not found"));
    }
    let res = UserService::find_user_for_password_reset(&state.db, identifier).await;
    let is_success = matches!(res, Ok(Some(_)));
    state
        .sentinel
        .report_auth_result(&ctx.client_ip, identifier, "FORGOT_OPTIONS", is_success)
        .await;
    match res {
        Ok(Some(user)) => {
            let (enable_mobile_auth, enable_email_auth) =
                if let Some(config_manager) = &state.config_manager {
                    let config_arc = config_manager.get_config_arc();
                    let config_read = config_arc.read().await;
                    (
                        config_read.user_center.is_enable_mobile_auth(),
                        config_read.user_center.is_enable_email_auth(),
                    )
                } else {
                    (true, true)
                };
            let email = if enable_email_auth && user.email_verified {
                user.email.as_ref().map(|e| mask_identifier(e))
            } else {
                None
            };
            let phone = if enable_mobile_auth && user.phone_verified {
                user.phone.as_ref().map(|p| mask_identifier(p))
            } else {
                None
            };
            let security_question = user.security_question;
            if email.is_none() && phone.is_none() && user.security_answer.is_none() {
                return Err(state.error(
                    &ctx,
                    ErrorCode::FeatureDisabled,
                    "No available password recovery method is enabled for this account",
                ));
            }
            let options = ForgotPasswordOptionsResponse {
                user_id: user.id.to_string(),
                username: mask_identifier(&user.username),
                email,
                phone,
                has_security_question: user.security_answer.is_some(),
                security_question,
            };
            Ok(state.create_success_response_ctx(&ctx, options))
        }
        Ok(None) => Err(state.error(&ctx, ErrorCode::UserNotFound, "User not found")),
        Err(e) => Err(state.error(&ctx, ErrorCode::UserOperationFailed, e.to_string())),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/users/public/forgot-password/verify-security",
    request_body = VerifySecurityQuestionRequest,
    responses(
        (status = 200, description = "Verify security question and get reset token", body = Resp)
    )
)]
pub async fn verify_security_question_forgot(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(req): AxumJson<VerifySecurityQuestionRequest>,
) -> Result<Json<Resp>, AppError> {
    let normalized_identifier =
        crate::services::BloomService::normalize_identifier(&req.username_or_email_or_phone_or_uid);
    let identifier = normalized_identifier.as_str();
    let question = &req.security_question;
    let answer = &req.security_answer;
    let policy = evaluate_captcha_policy(CaptchaPolicyInput {
        sentinel: &state.sentinel,
        client_ip: &ctx.client_ip,
        client_id: ctx.client_id.as_deref(),
        action: "FORGOT_SECURITY",
        identifier: Some(identifier),
        user_id: None,
        risk_target: Some(identifier),
        risk_target_type: Some(RiskTargetType::Identifier),
    })
    .await;
    if policy.deny_request {
        return Err(state.error(&ctx, ErrorCode::TooManyAttempts, "Too many failed attempts"));
    }
    if policy.require_captcha {
        let captcha_token = req.captcha_token.as_deref().ok_or_else(|| {
            state.error(&ctx, ErrorCode::CaptchaRequired, "Captcha token required")
        })?;
        let verify_res = yh_captcha_code::CaptchaService::verify_captcha_challenge(
            captcha_token,
            req.captcha_code.as_deref(),
            Some(&ctx.client_ip),
            ctx.client_id.as_deref(),
        )
        .await;
        if !verify_res.success {
            if verify_res.token_invalidated {
                return Err(state.error(
                    &ctx,
                    ErrorCode::CaptchaRequired,
                    "Captcha expired or max attempts reached",
                ));
            } else {
                let error_code = match verify_res.biz_code.as_deref() {
                    Some("SECURITY_TIMEOUT") => ErrorCode::SecurityTimeout,
                    _ => ErrorCode::InvalidCaptcha,
                };
                return Err(state.error(&ctx, error_code, verify_res.message));
            }
        }
    }
    if !crate::services::BloomService::check_identifier(identifier).await {
        state
            .sentinel
            .report_auth_result(&ctx.client_ip, identifier, "FORGOT_SECURITY", false)
            .await;
        return Err(state.error(&ctx, ErrorCode::InvalidSecurityAnswer, "Invalid answer"));
    }
    let res =
        UserService::verify_user_by_security_question(&state.db, identifier, question, answer)
            .await;
    let is_success = matches!(res, Ok(Some(_)));
    state
        .sentinel
        .report_auth_result(&ctx.client_ip, identifier, "FORGOT_SECURITY", is_success)
        .await;
    match res {
        Ok(Some(user)) => {
            match yh_captcha_code::VerificationCodeService::generate_verification_token(
                Some(user.id.to_string().into()),
                &user.username,
                yh_captcha_code::TargetType::Phone,
                &ctx.client_ip,
                ctx.client_id.as_deref(),
            )
            .await
            {
                Ok(token) => {
                    let data = serde_json::json!({
                        "token": token,
                        "message": "Identity verified"
                    });
                    Ok(state.create_success_response_ctx(&ctx, data))
                }
                Err(e) => Err(state.error(&ctx, ErrorCode::UserOperationFailed, e.to_string())),
            }
        }
        Ok(None) => Err(state.error(&ctx, ErrorCode::InvalidSecurityAnswer, "Invalid answer")),
        Err(e) => Err(state.error(&ctx, ErrorCode::UserOperationFailed, e.to_string())),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/users/public/forgot-password/verify-code",
    request_body = VerifyCaptchaCodeRequest,
    responses(
        (status = 200, description = "Verify code and get reset token", body = Resp)
    )
)]
pub async fn verify_captcha_code_forgot(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(req): AxumJson<VerifyCaptchaCodeRequest>,
) -> Result<Json<Resp>, AppError> {
    let res = yh_captcha_code::VerificationCodeService::verify_captcha_code(
        &req.token,
        &req.code,
        Some(&ctx.client_ip),
        ctx.client_id.as_deref(),
    )
    .await;

    state
        .sentinel
        .report_auth_result(&ctx.client_ip, "unknown", "FORGOT_CODE", res.success)
        .await;
    if res.success {

        let target = match res.target.as_deref() {
            Some(v) => v,
            None => {
                return Err(state.error(
                    &ctx,
                    ErrorCode::UserOperationFailed,
                    "Verification target is missing",
                ));
            }
        };
        let target_type = match res.target_type {
            Some(v) => v,
            None => yh_captcha_code::TargetType::Email,
        };
        match yh_captcha_code::VerificationCodeService::generate_verification_token(
            res.user_id,
            target,
            target_type,
            &ctx.client_ip,
            ctx.client_id.as_deref(),
        )
        .await
        {
            Ok(token) => {
                let data = serde_json::json!({
                    "token": token,
                    "message": "Code verified"
                });
                Ok(state.create_success_response_ctx(&ctx, data))
            }
            Err(e) => Err(state.error(&ctx, ErrorCode::UserOperationFailed, e.to_string())),
        }
    } else {
        let error_code = match res.biz_code.as_deref() {
            Some("TOKEN_EXPIRED") => ErrorCode::TokenExpired,
            Some("SECURITY_TIMEOUT") => ErrorCode::SecurityTimeout,
            _ => ErrorCode::VerificationCodeError,
        };
        Err(state.error(&ctx, error_code, res.message))
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/users/public/forgot-password/reset",
    request_body = ResetPasswordRequest,
    responses(
        (status = 200, description = "Reset password", body = Resp)
    )
)]
pub async fn forgot_password_reset(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(req): AxumJson<ResetPasswordRequest>,
) -> Result<Json<Resp>, AppError> {
    let res = yh_captcha_code::VerificationCodeService::verify_token(
        &req.token,
        Some(&ctx.client_ip),
        ctx.client_id.as_deref(),
    )
    .await;
    if !res.success {
        return Err(state.error(
            &ctx,
            ErrorCode::InvalidToken,
            "Invalid reset token or token expired",
        ));
    }
    if res.user_id.as_deref() != Some(req.user_id.as_str()) {
        return Err(state.error(&ctx, ErrorCode::TokenMismatch, "Token mismatch"));
    }
    let user_id = match crate::utils::parse_user_id(&req.user_id) {
        Ok(user_id) => user_id,
        Err(e) => return Err(state.error(&ctx, ErrorCode::InvalidUserId, e)),
    };
    match crate::services::UserSecurityService::reset_password(
        &state.db,
        user_id,
        &req.new_password,
    )
    .await
    {
        Ok(true) => Ok(state.create_success_response_ctx(
            &ctx,
            serde_json::json!({"message": "Password reset successfully"}),
        )),
        _ => Err(state.error(
            &ctx,
            ErrorCode::UserOperationFailed,
            "Failed to reset password",
        )),
    }
}
