use super::common::UserApi;
use crate::models::{
    SendVerificationCodeRequest, UserResponse, VerifyCaptchaCodeRequest,
    VerifySecurityQuestionRequest, VerifySecurityQuestionResponse,
};
use crate::registration::RegistrationMethod;
use crate::services::UserService;
use axum::{
    Extension,
    extract::{Json as AxumJson, Path, State},
    response::Json,
};
use std::sync::Arc;
use yh_api_middlewares::RequestContext;
use yh_captcha_code::{CaptchaPolicyInput, RiskTargetType, evaluate_captcha_policy};
use yh_response::{AppError, Resp, error::ErrorCode};

async fn load_auth_feature_flags(state: &UserApi) -> (bool, bool) {
    if let Some(config_manager) = &state.config_manager {
        let config_arc = config_manager.get_config_arc();
        let config_read = config_arc.read().await;
        (
            config_read.user_center.is_enable_mobile_auth(),
            config_read.user_center.is_enable_email_auth(),
        )
    } else {
        (true, true)
    }
}

async fn load_registration_methods() -> crate::registration::RegistrationMethodCapabilities {
    crate::registration::get_registration_method_capabilities().await
}

fn is_registration_scene(scene: &str) -> bool {
    matches!(scene, "register_email" | "register_phone")
}

fn registration_method_from_target_type(target_type: &str) -> RegistrationMethod {
    if target_type == "phone" {
        RegistrationMethod::Phone
    } else {
        RegistrationMethod::Email
    }
}

fn normalize_verification_target(target: &str, target_type: &str) -> Result<String, String> {
    if target_type == "phone" {
        crate::utils::normalize_phone_strict(target)
    } else {
        let email = crate::utils::normalize_email(target);
        if !email.contains('@') {
            return Err("Invalid email format".to_string());
        }
        Ok(email)
    }
}

fn resolve_default_scene(target_type: &str, user_id_present: bool) -> &'static str {
    match (target_type, user_id_present) {
        ("email", true) => "bind_email",
        ("phone", true) => "bind_phone",
        ("email", false) => "register_email",
        ("phone", false) => "register_phone",
        _ => "register_email",
    }
}

fn ensure_bind_request_owner<'a>(
    state: &UserApi,
    ctx: &'a RequestContext,
    requested_user_id: Option<&'a str>,
) -> Result<Arc<str>, AppError> {
    let user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            ctx,
            ErrorCode::Unauthorized,
            "Authentication required for contact binding",
        )
    })?;
    if let Some(user_id) = requested_user_id
        && user_id != user_info.user_id.as_ref()
    {
        return Err(state.error(
            ctx,
            ErrorCode::PermissionDenied,
            "Cannot bind contact information for another user",
        ));
    }
    Ok(Arc::clone(&user_info.user_id))
}

async fn resolve_forgot_password_target(
    state: &UserApi,
    ctx: &RequestContext,
    user_id: &str,
    target_type: &str,
) -> Result<String, AppError> {
    let parsed_user_id = crate::utils::parse_user_id(user_id)
        .map_err(|e| state.error(ctx, ErrorCode::InvalidUserId, e))?;
    let user = UserService::get_user_by_id(&state.db, parsed_user_id)
        .await
        .map_err(|e| state.error(ctx, ErrorCode::UserOperationFailed, e.to_string()))?
        .ok_or_else(|| state.error(ctx, ErrorCode::UserNotFound, "User not found"))?;

    match target_type {
        "email" => user.email.filter(|_| user.email_verified).ok_or_else(|| {
            state.error(
                ctx,
                ErrorCode::VerificationCodeError,
                "Verified email is not available for password recovery",
            )
        }),
        "phone" => user.phone.filter(|_| user.phone_verified).ok_or_else(|| {
            state.error(
                ctx,
                ErrorCode::VerificationCodeError,
                "Verified phone is not available for password recovery",
            )
        }),
        _ => Err(state.error(
            ctx,
            ErrorCode::InvalidTargetType,
            "Target type must be phone or email",
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/users/public/send-code",
    request_body = SendVerificationCodeRequest,
    responses(
        (status = 200, description = "Verification code sent successfully", body = Resp),
        (status = 400, description = "Bad request", body = Resp),
        (status = 500, description = "Internal server error", body = Resp)
    )
)]
pub async fn send_verification_code(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(send_request): AxumJson<SendVerificationCodeRequest>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog("info", "Process send verification code request");
    let target_type = send_request.target_type.trim();
    if !matches!(target_type, "phone" | "email") {
        return Err(state.error(
            &ctx,
            ErrorCode::InvalidTargetType,
            "Target type must be phone or email",
        ));
    }

    let requested_user_id = send_request
        .user_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let requested_scene = send_request
        .scene
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let bind_owned_user_id = if matches!(requested_scene, Some("bind_email" | "bind_phone")) {
        Some(ensure_bind_request_owner(
            state.as_ref(),
            &ctx,
            requested_user_id,
        )?)
    } else {
        None
    };
    let user_id_opt = if let Some(user_id) = bind_owned_user_id {
        Some(user_id)
    } else {
        requested_user_id.map(Arc::from)
    };
    let effective_scene = requested_scene
        .map(str::to_string)
        .unwrap_or_else(|| resolve_default_scene(target_type, user_id_opt.is_some()).to_string());
    if is_registration_scene(&effective_scene) {
        let registration_methods = load_registration_methods().await;
        let method = registration_method_from_target_type(target_type);
        if !registration_methods.any_enabled() {
            return Err(state.error(
                &ctx,
                ErrorCode::RegistrationDisabled,
                "User registration is disabled",
            ));
        }
        if !registration_methods.is_enabled(method) {
            return Err(state.error(
                &ctx,
                ErrorCode::FeatureDisabled,
                crate::registration::method_unavailable_message(method, &registration_methods),
            ));
        }
    } else {
        let (enable_mobile_auth, enable_email_auth) = load_auth_feature_flags(state.as_ref()).await;
        if target_type == "phone" && !enable_mobile_auth {
            return Err(state.error(
                &ctx,
                ErrorCode::FeatureDisabled,
                "Phone verification and login are disabled",
            ));
        }
        if target_type == "email" && !enable_email_auth {
            return Err(state.error(
                &ctx,
                ErrorCode::FeatureDisabled,
                "Email verification and login are disabled",
            ));
        }
    }


    if let Some(uid) = &user_id_opt {
        crate::utils::parse_user_id(uid)
            .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;
    }

    let normalized_target = if effective_scene == "forgot_password" {
        let user_id = user_id_opt.as_deref().ok_or_else(|| {
            state.error(
                &ctx,
                ErrorCode::InvalidParameter,
                "Forgot password verification requires user_id",
            )
        })?;
        resolve_forgot_password_target(state.as_ref(), &ctx, user_id, target_type).await?
    } else {
        let target = send_request
            .target
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                state.error(
                    &ctx,
                    ErrorCode::InvalidParameter,
                    "Target (phone or email) cannot be empty",
                )
            })?;
        normalize_verification_target(target, target_type)
            .map_err(|e| state.error(&ctx, ErrorCode::InvalidParameter, e))?
    };
    if effective_scene == "register_email"
        && UserService::get_user_by_email(&state.db, &normalized_target)
            .await
            .map_err(|e| state.error(&ctx, ErrorCode::UserOperationFailed, e.to_string()))?
            .is_some()
    {
        return Err(state.error(
            &ctx,
            ErrorCode::UsernameAlreadyInUse,
            "Email is already used by another user",
        ));
    }
    if effective_scene == "register_phone"
        && UserService::get_user_by_phone(&state.db, &normalized_target)
            .await
            .map_err(|e| state.error(&ctx, ErrorCode::UserOperationFailed, e.to_string()))?
            .is_some()
    {
        return Err(state.error(
            &ctx,
            ErrorCode::UsernameAlreadyInUse,
            "Phone number is already used by another user",
        ));
    }

    let risk_target_type = if target_type == "phone" {
        RiskTargetType::Phone
    } else {
        RiskTargetType::Email
    };
    let policy = evaluate_captcha_policy(CaptchaPolicyInput {
        sentinel: &state.sentinel,
        client_ip: &ctx.client_ip,
        client_id: ctx.client_id.as_deref(),
        action: "SEND_CODE",
        identifier: None,
        user_id: user_id_opt.as_deref(),
        risk_target: Some(normalized_target.as_str()),
        risk_target_type: Some(risk_target_type),
    })
    .await;
    if policy.deny_request {
        return Err(state.error(&ctx, ErrorCode::TooManyAttempts, "Request too frequent"));
    }
    if policy.require_captcha {
        let captcha_token = send_request.captcha_token.as_deref().ok_or_else(|| {
            state.error(&ctx, ErrorCode::CaptchaRequired, "Captcha token required")
        })?;
        let verify_res = yh_captcha_code::CaptchaService::verify_captcha_challenge(
            captcha_token,
            send_request.captcha_code.as_deref(),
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
    let t_type = if target_type == "phone" {
        yh_captcha_code::TargetType::Phone
    } else {
        yh_captcha_code::TargetType::Email
    };
    let result = match yh_captcha_code::VerificationCodeService::send_captcha_code(
        user_id_opt,
        normalized_target.as_str(),
        t_type,
        &ctx.client_ip,
        ctx.client_id.as_deref(),
        Some(effective_scene.as_str()),
    )
    .await
    {
        Ok(res) => {
            state
                .sentinel
                .report_auth_result(
                    &ctx.client_ip,
                    normalized_target.as_str(),
                    "SEND_CODE",
                    true,
                )
                .await;
            res
        }
        Err(e) => {
            state
                .sentinel
                .report_auth_result(
                    &ctx.client_ip,
                    normalized_target.as_str(),
                    "SEND_CODE",
                    false,
                )
                .await;
            yh_console_log::yhlog("warn", &format!("Send verification code failed: {}", e));
            let code = match e.biz_code() {
                "TOO_MANY_ATTEMPTS" => ErrorCode::TooManyAttempts,
                "SECURITY_TIMEOUT" => ErrorCode::SecurityTimeout,
                "INVALID_PARAMETER" => ErrorCode::InvalidParameter,
                _ => ErrorCode::TooManyAttempts,
            };
            return Err(state.error(&ctx, code, e.to_string()));
        }
    };
    yh_console_log::yhlog(
        "info",
        &format!(
            "Verification code sent to {}: {}",
            target_type, result.target
        ),
    );
    let response_data = serde_json::json!({
        "token": result.token,
        "target": result.target,
        "target_type": result.target_type,
        "message": "Verification code sent successfully",
        "expires_in": 300
    });
    Ok(state.create_success_response_ctx(&ctx, response_data))
}
#[utoipa::path(
    post,
    path = "/api/v1/users/public/{user_id}/verify-phone",
    params(
        ("user_id" = String, Path, description = "User ID")
    ),
    request_body = VerifyCaptchaCodeRequest,
    responses(
        (status = 200, description = "Phone verified successfully", body = Resp),
        (status = 400, description = "Bad request", body = Resp),
        (status = 409, description = "Phone already used by other user", body = Resp),
        (status = 500, description = "Internal server error", body = Resp)
    )
)]
pub async fn verify_phone(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(user_id): Path<String>,
    AxumJson(verify_request): AxumJson<VerifyCaptchaCodeRequest>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog(
        "info",
        &format!("Process verify phone request for user: {}", user_id),
    );

    let parsed_user_id = crate::utils::parse_user_id(&user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;
    let (enable_mobile_auth, _) = load_auth_feature_flags(state.as_ref()).await;
    if !enable_mobile_auth {
        return Err(state.error(
            &ctx,
            ErrorCode::FeatureDisabled,
            "Phone verification and login are disabled",
        ));
    }
    let user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::Unauthorized,
            "Authentication required for phone binding",
        )
    })?;
    if user_info.user_id.as_ref() != user_id {
        return Err(state.error(
            &ctx,
            ErrorCode::PermissionDenied,
            "Cannot verify phone for another user",
        ));
    }

    let token = verify_request.token.trim();
    let input_code = verify_request.code.trim();
    if token.is_empty() || input_code.is_empty() {
        return Err(state.error(
            &ctx,
            ErrorCode::InvalidParameter,
            "Verification code info cannot be empty",
        ));
    }

    let verify_result = yh_captcha_code::VerificationCodeService::verify_captcha_code(
        token,
        input_code,
        Some(&ctx.client_ip),
        ctx.client_id.as_deref(),
    )
    .await;
    if !verify_result.success {
        let error_code = match verify_result.biz_code.as_deref() {
            Some("TOKEN_EXPIRED") => ErrorCode::TokenExpired,
            Some("SECURITY_TIMEOUT") => ErrorCode::SecurityTimeout,
            _ => ErrorCode::VerificationCodeError,
        };
        return Err(state.error(&ctx, error_code, verify_result.message));
    }
    if let Some(target_type) = verify_result.target_type {
        if !matches!(target_type, yh_captcha_code::TargetType::Phone) {
            return Err(state.error(
                &ctx,
                ErrorCode::InvalidTargetType,
                "Verification code type mismatch",
            ));
        }
    } else {
        return Err(state.error(
            &ctx,
            ErrorCode::VerificationCodeError,
            "Verification code type info missing",
        ));
    }
    if verify_result.user_id.as_deref() != Some(user_id.as_str()) {
        return Err(state.error(
            &ctx,
            ErrorCode::TokenMismatch,
            "Verification code does not belong to the current user",
        ));
    }

    let phone = verify_result.target.ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::VerificationCodeError,
            "Phone number info missing",
        )
    })?;

    if let Ok(Some(_existing_user)) = UserService::get_user_by_phone(&state.db, &phone).await
        && let Ok(Some(current_user)) = UserService::get_user_by_id(&state.db, parsed_user_id).await
        && current_user.phone.as_deref() != Some(phone.as_ref())
    {
        return Err(state.error(
            &ctx,
            ErrorCode::UsernameAlreadyInUse,
            "Phone number already used by another user",
        ));
    }

    match UserService::verify_phone(&state.db, parsed_user_id, &phone).await {
        Ok(success) => {
            if success {
                yh_console_log::yhlog(
                    "info",
                    &format!("Phone verified and bound successfully: {}", phone),
                );

                if let Ok(Some(user)) = UserService::get_user_by_id(&state.db, parsed_user_id).await
                {
                    let user_response = UserResponse::from(user);
                    Ok(state.create_success_response_ctx(&ctx, user_response))
                } else {
                    Err(state.error(&ctx, ErrorCode::UserNotFound, "User does not exist"))
                }
            } else {
                Err(state.error(
                    &ctx,
                    ErrorCode::UserOperationFailed,
                    "Phone verification failed",
                ))
            }
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Phone verification failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::UserOperationFailed,
                "Phone verification failed",
            ))
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/users/public/{user_id}/verify-email",
    params(
        ("user_id" = String, Path, description = "User ID")
    ),
    request_body = VerifyCaptchaCodeRequest,
    responses(
        (status = 200, description = "Email verified successfully", body = Resp),
        (status = 400, description = "Bad request", body = Resp),
        (status = 409, description = "Email already used by other user", body = Resp),
        (status = 500, description = "Internal server error", body = Resp)
    )
)]
pub async fn verify_email(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    Path(user_id): Path<String>,
    AxumJson(verify_request): AxumJson<VerifyCaptchaCodeRequest>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog(
        "info",
        &format!("Process verify email request for user: {}", user_id),
    );

    let parsed_user_id = crate::utils::parse_user_id(&user_id)
        .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;
    let (_, enable_email_auth) = load_auth_feature_flags(state.as_ref()).await;
    if !enable_email_auth {
        return Err(state.error(
            &ctx,
            ErrorCode::FeatureDisabled,
            "Email verification and login are disabled",
        ));
    }
    let user_info = ctx.user_info.as_ref().ok_or_else(|| {
        state.error(
            &ctx,
            ErrorCode::Unauthorized,
            "Authentication required for email binding",
        )
    })?;
    if user_info.user_id.as_ref() != user_id {
        return Err(state.error(
            &ctx,
            ErrorCode::PermissionDenied,
            "Cannot verify email for another user",
        ));
    }

    let token = verify_request.token.trim();
    let input_code = verify_request.code.trim();
    if token.is_empty() || input_code.is_empty() {
        return Err(state.error(
            &ctx,
            ErrorCode::InvalidParameter,
            "Verification code info cannot be empty",
        ));
    }

    let verify_result = yh_captcha_code::VerificationCodeService::verify_captcha_code(
        token,
        input_code,
        Some(&ctx.client_ip),
        ctx.client_id.as_deref(),
    )
    .await;
    if !verify_result.success {
        let error_code = match verify_result.biz_code.as_deref() {
            Some("TOKEN_EXPIRED") => ErrorCode::TokenExpired,
            Some("SECURITY_TIMEOUT") => ErrorCode::SecurityTimeout,
            _ => ErrorCode::VerificationCodeError,
        };
        return Err(state.error(&ctx, error_code, verify_result.message));
    }

    if let Some(target_type) = verify_result.target_type {
        if !matches!(target_type, yh_captcha_code::TargetType::Email) {
            return Err(state.error(
                &ctx,
                ErrorCode::InvalidTargetType,
                "Verification code type mismatch",
            ));
        }
    } else {
        return Err(state.error(
            &ctx,
            ErrorCode::VerificationCodeError,
            "Verification code type info missing",
        ));
    }
    if verify_result.user_id.as_deref() != Some(user_id.as_str()) {
        return Err(state.error(
            &ctx,
            ErrorCode::TokenMismatch,
            "Verification code does not belong to the current user",
        ));
    }

    let email = verify_result
        .target
        .ok_or_else(|| state.error(&ctx, ErrorCode::VerificationCodeError, "Email info missing"))?;

    if let Ok(Some(_existing_user)) = UserService::get_user_by_email(&state.db, &email).await
        && let Ok(Some(current_user)) = UserService::get_user_by_id(&state.db, parsed_user_id).await
        && current_user.email.as_deref() != Some(email.as_ref())
    {
        return Err(state.error(
            &ctx,
            ErrorCode::UsernameAlreadyInUse,
            "Email already used by another user",
        ));
    }

    match UserService::verify_email(&state.db, parsed_user_id, &email).await {
        Ok(success) => {
            if success {
                yh_console_log::yhlog(
                    "info",
                    &format!("Email verified and bound successfully: {}", email),
                );

                if let Ok(Some(user)) = UserService::get_user_by_id(&state.db, parsed_user_id).await
                {
                    let user_response = UserResponse::from(user);
                    Ok(state.create_success_response_ctx(&ctx, user_response))
                } else {
                    Err(state.error(&ctx, ErrorCode::UserNotFound, "User does not exist"))
                }
            } else {
                Err(state.error(
                    &ctx,
                    ErrorCode::UserOperationFailed,
                    "Email verification failed",
                ))
            }
        }
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Email verification failed: {}", e));
            Err(state.error(
                &ctx,
                ErrorCode::UserOperationFailed,
                "Email verification failed",
            ))
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/users/public/verify-security-question",
    request_body = VerifySecurityQuestionRequest,
    responses(
        (status = 200, description = "Security question verified successfully", body = Resp),
        (status = 400, description = "Bad request", body = Resp),
        (status = 500, description = "Internal server error", body = Resp)
    )
)]
pub async fn verify_security_question(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(verify_request): AxumJson<VerifySecurityQuestionRequest>,
) -> Result<Json<Resp>, AppError> {
    yh_console_log::yhlog("info", "Process verify security question request");
    let normalized_identifier = crate::services::BloomService::normalize_identifier(
        &verify_request.username_or_email_or_phone_or_uid,
    );
    let identifier = normalized_identifier.trim();
    let security_question = verify_request.security_question.trim();
    let security_answer = verify_request.security_answer.trim();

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
    if !crate::services::BloomService::check_identifier(identifier).await {
        let response_data = VerifySecurityQuestionResponse {
            success: false,
            message: "Security question verification failed".to_string(),
            user_id: None,
        };
        return Ok(state.create_success_response_ctx(&ctx, response_data));
    }

    match UserService::verify_user_by_security_question(
        &state.db,
        identifier,
        security_question,
        security_answer,
    )
    .await
    {
        Ok(Some(user)) => {
            yh_console_log::yhlog(
                "info",
                &format!(
                    "Security question verified successfully for user: {}",
                    user.username
                ),
            );
            let response_data = VerifySecurityQuestionResponse {
                success: true,
                message: "Security question verified successfully".to_string(),
                user_id: Some(user.id.to_string()),
            };
            Ok(state.create_success_response_ctx(&ctx, response_data))
        }
        Ok(None) => {
            yh_console_log::yhlog(
                "warn",
                &format!("Security question verification failed for: {}", identifier),
            );
            let response_data = VerifySecurityQuestionResponse {
                success: false,
                message: "Security question verification failed".to_string(),
                user_id: None,
            };
            Ok(state.create_success_response_ctx(&ctx, response_data))
        }
        Err(e) => {
            yh_console_log::yhlog(
                "error",
                &format!("Security question verification failed: {}", e),
            );
            Err(state.error(
                &ctx,
                ErrorCode::UserOperationFailed,
                "Failed to verify security question",
            ))
        }
    }
}
