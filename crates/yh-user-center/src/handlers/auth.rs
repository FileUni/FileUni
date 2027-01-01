use super::common::UserApi;
use crate::models::{
    CaptchaPolicyRequest, CaptchaPolicyResponse, ForgotPasswordRequest, GraphicCaptcha,
    LoginRequest, LoginResponse, RefreshTokenRequest, RegisterUserRequest, UserResponse,
};
use crate::registration::RegistrationMethod;
use crate::services::{UserService, jwt_utils::JwtUtils};
use axum::{
    Extension,
    extract::{Json as AxumJson, State},
    response::Json,
};
use std::sync::Arc;
use yh_api_middlewares::RequestContext;
use yh_captcha_code::{CaptchaPolicyInput, RiskTargetType, evaluate_captcha_policy};
use yh_response::{AppError, Resp, error::ErrorCode};

async fn load_auth_feature_flags(state: &UserApi) -> (bool, bool, bool) {
    if let Some(config_manager) = &state.config_manager {
        let config_arc = config_manager.get_config_arc();
        let (enable_mobile_auth, enable_email_auth) = {
            let config_read = config_arc.read().await;
            let user_center = &config_read.user_center;
            (
                user_center.is_enable_mobile_auth(),
                user_center.is_enable_email_auth(),
            )
        };
        (
            crate::registration::registration_enabled().await,
            enable_mobile_auth,
            enable_email_auth,
        )
    } else {
        (
            crate::registration::registration_enabled().await,
            true,
            true,
        )
    }
}

fn registration_action(method: RegistrationMethod) -> &'static str {
    match method {
        RegistrationMethod::Username => "REGISTER_USERNAME",
        RegistrationMethod::Email => "REGISTER_EMAIL",
        RegistrationMethod::Phone => "REGISTER_PHONE",
    }
}

fn normalize_registration_identifier(
    method: RegistrationMethod,
    request: &RegisterUserRequest,
) -> Result<String, String> {
    match method {
        RegistrationMethod::Username => request
            .username
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(std::borrow::ToOwned::to_owned)
            .ok_or_else(|| "Username is required for username registration".to_string()),
        RegistrationMethod::Email => request
            .email
            .as_deref()
            .map(crate::utils::normalize_email)
            .filter(|value| !value.is_empty() && value.contains('@'))
            .ok_or_else(|| "Email is required for email registration".to_string()),
        RegistrationMethod::Phone => request
            .phone
            .as_deref()
            .ok_or_else(|| "Phone number is required for phone registration".to_string())
            .and_then(crate::utils::normalize_phone_strict),
    }
}

async fn verify_registration_captcha(
    state: &UserApi,
    ctx: &RequestContext,
    request: &RegisterUserRequest,
    method: RegistrationMethod,
    normalized_identifier: &str,
) -> Result<(), AppError> {
    let risk_target_type = match method {
        RegistrationMethod::Username => RiskTargetType::Identifier,
        RegistrationMethod::Email => RiskTargetType::Email,
        RegistrationMethod::Phone => RiskTargetType::Phone,
    };
    let policy = evaluate_captcha_policy(CaptchaPolicyInput {
        sentinel: &state.sentinel,
        client_ip: &ctx.client_ip,
        client_id: ctx.client_id.as_deref(),
        action: registration_action(method),
        identifier: matches!(method, RegistrationMethod::Username).then_some(normalized_identifier),
        user_id: None,
        risk_target: Some(normalized_identifier),
        risk_target_type: Some(risk_target_type),
    })
    .await;
    if policy.deny_request {
        return Err(state.error(
            ctx,
            ErrorCode::TooManyAttempts,
            "Too many registration attempts",
        ));
    }
    if !policy.require_captcha {
        return Ok(());
    }

    let captcha_token = request
        .captcha_token
        .as_deref()
        .ok_or_else(|| state.error(ctx, ErrorCode::CaptchaRequired, "Captcha token required"))?;
    let verify_res = yh_captcha_code::CaptchaService::verify_captcha_challenge(
        captcha_token,
        request.captcha_code.as_deref(),
        Some(&ctx.client_ip),
        ctx.client_id.as_deref(),
    )
    .await;
    if verify_res.success {
        return Ok(());
    }
    if verify_res.token_invalidated {
        return Err(state.error(
            ctx,
            ErrorCode::CaptchaRequired,
            "Captcha expired or max attempts reached",
        ));
    }
    Err(state.error(ctx, ErrorCode::InvalidCaptcha, "Invalid captcha"))
}

async fn verify_registration_code(
    state: &UserApi,
    ctx: &RequestContext,
    request: &RegisterUserRequest,
    method: RegistrationMethod,
    normalized_identifier: &str,
) -> Result<(), AppError> {
    if matches!(method, RegistrationMethod::Username) {
        return Ok(());
    }

    let verification_token = request.verification_token.as_deref().ok_or_else(|| {
        state.error(
            ctx,
            ErrorCode::VerificationCodeError,
            "Verification token is required",
        )
    })?;
    let verification_code = request
        .verification_code
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            state.error(
                ctx,
                ErrorCode::VerificationCodeError,
                "Verification code is required",
            )
        })?;

    let verify_result = yh_captcha_code::VerificationCodeService::verify_captcha_code(
        verification_token,
        verification_code,
        Some(&ctx.client_ip),
        ctx.client_id.as_deref(),
    )
    .await;
    if !verify_result.success {
        let error_code = match verify_result.biz_code.as_deref() {
            Some("TOKEN_EXPIRED") => ErrorCode::TokenExpired,
            Some("SECURITY_TIMEOUT") => ErrorCode::SecurityTimeout,
            Some("IP_MISMATCH" | "DEVICE_MISMATCH" | "TOKEN_USED" | "TOKEN_CONCURRENT_USE") => {
                ErrorCode::TokenMismatch
            }
            _ => ErrorCode::VerificationCodeError,
        };
        return Err(state.error(ctx, error_code, verify_result.message));
    }

    if verify_result.user_id.is_some() {
        return Err(state.error(
            ctx,
            ErrorCode::TokenMismatch,
            "Verification code cannot be reused for registration",
        ));
    }

    let expected_target_type = match method {
        RegistrationMethod::Email => yh_captcha_code::TargetType::Email,
        RegistrationMethod::Phone => yh_captcha_code::TargetType::Phone,
        RegistrationMethod::Username => return Ok(()),
    };
    if verify_result.target_type != Some(expected_target_type) {
        return Err(state.error(
            ctx,
            ErrorCode::InvalidTargetType,
            "Verification code type mismatch",
        ));
    }

    let verified_target = verify_result.target.ok_or_else(|| {
        state.error(
            ctx,
            ErrorCode::VerificationCodeError,
            "Verified target information is missing",
        )
    })?;
    if verified_target.as_ref() != normalized_identifier {
        return Err(state.error(
            ctx,
            ErrorCode::TokenMismatch,
            "Verification code does not match the current registration target",
        ));
    }
    Ok(())
}

#[utoipa::path(
    post,
    path = "/api/v1/users/public/refresh-token",
    request_body = RefreshTokenRequest,
    responses(
        (status = 200, description = "Token refreshed successfully", body = LoginResponse),
        (status = 401, description = "Invalid refresh token", body = Resp)
    )
)]
pub async fn refresh_token(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(refresh_request): AxumJson<RefreshTokenRequest>,
) -> Result<Json<Resp>, AppError> {
    match JwtUtils::refresh_access_token_with_blacklist(&state.db, &refresh_request.refresh_token)
        .await
    {
        Ok(tokens) => {

            let claims = JwtUtils::check_token("refresh", &refresh_request.refresh_token)
                .await
                .map_err(|e| state.error(&ctx, ErrorCode::Unauthorized, e))?;
            let user_id = crate::utils::parse_user_id(&claims.sub)
                .map_err(|e| state.error(&ctx, ErrorCode::InvalidUserId, e))?;
            match UserService::get_user_by_id(&state.db, user_id).await {
                Ok(Some(user)) => Ok(state.create_success_response_ctx(
                    &ctx,
                    LoginResponse {
                        user: UserResponse::from(user),
                        tokens,
                    },
                )),
                _ => Err(state.error(&ctx, ErrorCode::UserNotFound, "User not found")),
            }
        }
        Err(e) => Err(state.error(&ctx, ErrorCode::Unauthorized, e)),
    }
}
#[utoipa::path(
    post,
    path = "/api/v1/users/public/register",
    request_body = RegisterUserRequest,
    responses(
        (status = 200, description = "User registered successfully", body = LoginResponse),
        (status = 403, description = "Registration is disabled", body = Resp)
    )
)]
pub async fn register(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(register_request): AxumJson<RegisterUserRequest>,
) -> Result<Json<Resp>, AppError> {
    let method = RegistrationMethod::from_register_request(
        register_request
            .method
            .as_deref()
            .filter(|value| !value.trim().is_empty()),
        register_request.username.as_deref(),
        register_request.email.as_deref(),
        register_request.phone.as_deref(),
    )
    .map_err(|error| state.error(&ctx, ErrorCode::InvalidParameter, error))?;
    let normalized_identifier = normalize_registration_identifier(method, &register_request)
        .map_err(|error| state.error(&ctx, ErrorCode::InvalidParameter, error))?;
    let registration_methods = crate::registration::get_registration_method_capabilities().await;
    if !registration_methods.any_enabled() {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "Registration attempt from {} rejected: registration disabled (username={}, email={}, phone={}, email_configured={}, phone_configured={})",
                ctx.client_ip,
                registration_methods.username,
                registration_methods.email,
                registration_methods.phone,
                registration_methods.email_configured,
                registration_methods.phone_configured,
            ),
        );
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

    verify_registration_captcha(
        state.as_ref(),
        &ctx,
        &register_request,
        method,
        &normalized_identifier,
    )
    .await?;
    verify_registration_code(
        state.as_ref(),
        &ctx,
        &register_request,
        method,
        &normalized_identifier,
    )
    .await?;

    let result = UserService::register_user(&state.db, register_request).await;
    state
        .sentinel
        .report_auth_result(
            &ctx.client_ip,
            &normalized_identifier,
            registration_action(method),
            result.is_ok(),
        )
        .await;
    match result {
        Ok(user) => {
            let user_response = UserResponse::from(user);
            Ok(state.create_success_response_ctx(&ctx, user_response))
        }
        Err(e) => {
            let message = e.to_string();
            if message.contains(crate::password_policy::FRONTEND_PASSWORD_DIGEST_ERROR) {
                Err(state.error(&ctx, ErrorCode::InvalidParameter, message))
            } else {
                Err(state.error(&ctx, ErrorCode::UserOperationFailed, message))
            }
        }
    }
}
#[derive(serde::Deserialize, utoipa::IntoParams)]
pub struct CaptchaQuery {


    pub old_captcha_id: Option<String>,


    pub scene: Option<String>,

    pub risk_target: Option<String>,


    pub risk_target_type: Option<String>,


    pub risk_user_id: Option<String>,
}
#[utoipa::path(
    get,
    path = "/api/v1/users/public/captcha",
    params(
        CaptchaQuery
    ),
    responses(
        (status = 200, description = "Graphic captcha generated", body = GraphicCaptcha),
        (status = 429, description = "Too many requests / Refresh too frequent", body = Resp),
        (status = 500, description = "Internal server error", body = Resp)
    )
)]
pub async fn get_captcha(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    axum::extract::Query(query): axum::extract::Query<CaptchaQuery>,
) -> Result<Json<Resp>, AppError> {
    let risk_target_type = query
        .risk_target_type
        .as_deref()
        .and_then(RiskTargetType::parse);
    let normalized_target = query.risk_target.as_deref().map(|raw| {
        if let Some(target_type) = risk_target_type {
            target_type.normalize(raw)
        } else {
            crate::services::BloomService::normalize_identifier(raw)
        }
    });
    let identifier_for_policy = if risk_target_type == Some(RiskTargetType::Identifier) {
        query.risk_target.as_deref()
    } else {
        None
    };
    let risk_user_id = query
        .risk_user_id
        .as_deref()
        .or_else(|| ctx.user_info.as_ref().map(|user| user.user_id.as_ref()));
    let scene = query.scene.as_deref().unwrap_or("CAPTCHA");
    let policy = evaluate_captcha_policy(CaptchaPolicyInput {
        sentinel: &state.sentinel,
        client_ip: &ctx.client_ip,
        client_id: ctx.client_id.as_deref(),
        action: scene,
        identifier: identifier_for_policy,
        user_id: risk_user_id,
        risk_target: normalized_target.as_deref(),
        risk_target_type,
    })
    .await;
    let risk_context = yh_captcha_code::captcha_service::CaptchaRiskContext {
        user_id: risk_user_id,
        target: normalized_target.as_deref(),
    };
    match yh_captcha_code::CaptchaService::create_graphic_captcha_with_context(
        &ctx.client_ip,
        ctx.client_id.as_deref(),
        query.old_captcha_id.as_deref(),
        risk_context,
        Some(policy.difficulty),
    )
    .await
    {
        Ok(captcha) => Ok(state.create_success_response_ctx(&ctx, captcha)),
        Err(e) => {
            let code = match e.biz_code() {
                "TOO_MANY_ATTEMPTS" => ErrorCode::TooManyAttempts,
                "SECURITY_TIMEOUT" => ErrorCode::SecurityTimeout,
                "INVALID_PARAMETER" => ErrorCode::InvalidParameter,
                _ => ErrorCode::InternalError,
            };
            Err(state.error(&ctx, code, e.to_string()))
        }
    }
}
#[utoipa::path(
    post,
    path = "/api/v1/users/public/captcha/policy",
    request_body = CaptchaPolicyRequest,
    responses(
        (status = 200, description = "Captcha policy evaluated", body = CaptchaPolicyResponse),
        (status = 400, description = "Bad Request", body = Resp)
    )
)]
pub async fn get_captcha_policy(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(request): AxumJson<CaptchaPolicyRequest>,
) -> Result<Json<Resp>, AppError> {
    let scene = request.scene.trim();
    if scene.is_empty() {
        return Err(state.error(&ctx, ErrorCode::InvalidParameter, "Scene cannot be empty"));
    }
    let risk_target_type = request
        .risk_target_type
        .as_deref()
        .and_then(RiskTargetType::parse);
    let normalized_target = request.risk_target.as_deref().map(|raw| {
        if let Some(target_type) = risk_target_type {
            target_type.normalize(raw)
        } else {
            yh_captcha_code::normalize_identifier(raw)
        }
    });
    let identifier_for_policy = if risk_target_type == Some(RiskTargetType::Identifier) {
        request.risk_target.as_deref()
    } else {
        None
    };
    let risk_user_id = request
        .risk_user_id
        .as_deref()
        .or_else(|| ctx.user_info.as_ref().map(|user| user.user_id.as_ref()));
    let policy = evaluate_captcha_policy(CaptchaPolicyInput {
        sentinel: &state.sentinel,
        client_ip: &ctx.client_ip,
        client_id: ctx.client_id.as_deref(),
        action: scene,
        identifier: identifier_for_policy,
        user_id: risk_user_id,
        risk_target: normalized_target.as_deref(),
        risk_target_type,
    })
    .await;
    let response = CaptchaPolicyResponse {
        require_captcha: policy.require_captcha,
        deny_request: policy.deny_request,
        risk_level: policy.risk_level,
        difficulty: policy.difficulty,
    };
    Ok(state.create_success_response_ctx(&ctx, response))
}
#[utoipa::path(
    post,
    path = "/api/v1/users/public/login",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Login successful", body = LoginResponse),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 400, description = "Bad Request", body = Resp),
        (status = 429, description = "Too many attempts", body = Resp)
    )
)]
pub async fn login(
    headers: axum::http::HeaderMap,
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(login_request): AxumJson<LoginRequest>,
) -> Result<Json<Resp>, AppError> {
    let raw_identifier = login_request.username_or_email_or_phone_or_uid.as_str();
    let normalized_identifier = crate::services::BloomService::normalize_identifier(raw_identifier);
    let policy = evaluate_captcha_policy(CaptchaPolicyInput {
        sentinel: &state.sentinel,
        client_ip: &ctx.client_ip,
        client_id: ctx.client_id.as_deref(),
        action: "LOGIN",
        identifier: Some(&normalized_identifier),
        user_id: None,
        risk_target: Some(&normalized_identifier),
        risk_target_type: Some(RiskTargetType::Identifier),
    })
    .await;
    if policy.deny_request {
        return Err(state.error(&ctx, ErrorCode::TooManyAttempts, "Too many failed attempts"));
    }
    if policy.require_captcha {
        let captcha_token = login_request.captcha_token.as_deref().ok_or_else(|| {
            state.error(&ctx, ErrorCode::CaptchaRequired, "Captcha token required")
        })?;
        let verify_res = yh_captcha_code::CaptchaService::verify_captcha_challenge(
            captcha_token,
            login_request.captcha_code.as_deref(),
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
                return Err(state.error(&ctx, ErrorCode::InvalidCaptcha, "Invalid captcha"));
            }
        }
    }


    if !crate::services::BloomService::check_identifier(&normalized_identifier).await {

        let delay = rand::Rng::gen_range(&mut rand::thread_rng(), 10..50);
        tokio::time::sleep(tokio::time::Duration::from_millis(delay)).await;
        return Err(state.error(&ctx, ErrorCode::InvalidCredentials, "Invalid credentials"));
    }
    let user_agent = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok());
    let res = UserService::login(
        &state.db,
        login_request,
        ctx.client_id.as_deref(),
        Some(&ctx.client_ip),
        user_agent,
    )
    .await;
    let password_verified = res.is_ok()
        || matches!(&res, Err(error) if error.to_string().contains(crate::consts::ERR_TOTP_REQUIRED));
    state
        .sentinel
        .report_auth_result(&ctx.client_ip, &normalized_identifier, "LOGIN", password_verified)
        .await;
    match res {
        Ok(Some((user, tokens))) => Ok(state.create_success_response_ctx(
            &ctx,
            LoginResponse {
                user: UserResponse::from(user),
                tokens,
            },
        )),
        Ok(None) => Err(state.error(&ctx, ErrorCode::InvalidCredentials, "Invalid credentials")),
        Err(e) => {
            let error_msg = e.to_string();
            if error_msg.contains(crate::password_policy::FRONTEND_PASSWORD_DIGEST_ERROR) {
                return Err(state.error(&ctx, ErrorCode::InvalidParameter, error_msg));
            }
            if error_msg.contains(crate::consts::ERR_MAX_DEVICES_EXCEEDED) {
                return Err(state.error(&ctx, ErrorCode::MaxDevicesExceeded, error_msg));
            }
            if error_msg.contains(crate::consts::ERR_TOTP_REQUIRED) {
                return Err(state.error(
                    &ctx,
                    ErrorCode::TotpRequired,
                    "Authenticator code required",
                ));
            }
            if error_msg.contains(crate::consts::ERR_TOTP_TOO_MANY_ATTEMPTS) {
                return Err(state.error(&ctx, ErrorCode::TooManyAttempts, "Too many failed attempts"));
            }
            if error_msg.contains(crate::consts::ERR_TOTP_INVALID) {
                return Err(state.error(
                    &ctx,
                    ErrorCode::TotpInvalid,
                    "Invalid authenticator or backup code",
                ));
            }
            Err(state.error(&ctx, ErrorCode::UserOperationFailed, error_msg))
        }
    }
}
#[utoipa::path(
    post,
    path = "/api/v1/users/public/forgot-password",
    request_body = ForgotPasswordRequest,
    responses(
        (status = 200, description = "Request processed", body = Resp)
    )
)]
pub async fn forgot_password(
    State(state): State<Arc<UserApi>>,
    Extension(ctx): Extension<RequestContext>,
    AxumJson(forgot_request): AxumJson<ForgotPasswordRequest>,
) -> Result<Json<Resp>, AppError> {
    let normalized_identifier = crate::services::BloomService::normalize_identifier(
        &forgot_request.username_or_email_or_phone_or_uid,
    );
    let identifier = normalized_identifier.trim();
    let policy = evaluate_captcha_policy(CaptchaPolicyInput {
        sentinel: &state.sentinel,
        client_ip: &ctx.client_ip,
        client_id: ctx.client_id.as_deref(),
        action: "FORGOT_PASSWORD",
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
        let captcha_token = forgot_request.captcha_token.as_deref().ok_or_else(|| {
            state.error(&ctx, ErrorCode::CaptchaRequired, "Captcha token required")
        })?;
        let verify_res = yh_captcha_code::CaptchaService::verify_captcha_challenge(
            captcha_token,
            forgot_request.captcha_code.as_deref(),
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
                return Err(state.error(
                    &ctx,
                    ErrorCode::InvalidCaptcha,
                    "Invalid or expired captcha code",
                ));
            }
        }
    }

    if !crate::services::BloomService::check_identifier(identifier).await {

        let delay = rand::Rng::gen_range(&mut rand::thread_rng(), 10..50);
        tokio::time::sleep(tokio::time::Duration::from_millis(delay)).await;

        return Ok(state.create_success_response_ctx(
            &ctx,
            serde_json::json!({"message": "If exists, code sent"}),
        ));
    }
    match UserService::find_user_for_password_reset(&state.db, identifier).await {
        Ok(Some(user)) => {
            let (_, enable_mobile_auth, enable_email_auth) =
                load_auth_feature_flags(state.as_ref()).await;
            let mut target = String::new();
            let mut target_type = yh_captcha_code::TargetType::Email;
            if enable_email_auth
                && user.email_verified
                && let Some(email) = user.email
            {
                target = email;
                target_type = yh_captcha_code::TargetType::Email;
            } else if enable_mobile_auth
                && user.phone_verified
                && let Some(phone) = user.phone
            {
                target = phone;
                target_type = yh_captcha_code::TargetType::Phone;
            }
            if !target.is_empty() {
                let _ = yh_captcha_code::VerificationCodeService::send_captcha_code(
                    Some(user.id.to_string().into()),
                    &target,
                    target_type,
                    &ctx.client_ip,
                    ctx.client_id.as_deref(),
                    Some("forgot_password"),
                )
                .await;
            }
            Ok(state.create_success_response_ctx(
                &ctx,
                serde_json::json!({"message": "If exists, code sent"}),
            ))
        }
        _ => Ok(state.create_success_response_ctx(
            &ctx,
            serde_json::json!({"message": "If exists, code sent"}),
        )),
    }
}
