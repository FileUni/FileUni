use crate::request_context::{RequestContext, UserInfo};
use crate::user_limiter::{UserIdRateLimitConfig, UserLimiter};
use async_trait::async_trait;
use axum::{
    extract::Request,
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::OnceCell;
use yh_response::{AppError, error::ErrorCode};

static USER_LIMITER: OnceCell<Option<Arc<UserLimiter>>> = OnceCell::const_new();

async fn build_user_limiter_from_config() -> Option<Arc<UserLimiter>> {
    USER_LIMITER
        .get_or_init(|| async {
            let config_arc = crate::config::get_middleware_config()?;
            let read = config_arc.read().await;
            let cfg = &read.middleware.user_id_rate_limit;
            let window_secs = yh_config_infra::config_require_clone!(
                cfg.window_secs,
                "middleware",
                "user_id_rate_limit.window_secs"
            );
            let max_requests = yh_config_infra::config_require_clone!(
                cfg.max_requests,
                "middleware",
                "user_id_rate_limit.max_requests"
            );
            let user_id_blacklist_enabled = yh_config_infra::config_require_clone!(
                cfg.user_id_blacklist_enabled,
                "middleware",
                "user_id_rate_limit.user_id_blacklist_enabled"
            );
            let max_userid_raw = yh_config_infra::config_require_clone!(
                cfg.max_userid,
                "middleware",
                "user_id_rate_limit.max_userid"
            );
            let max_userid = if max_userid_raw > u64::MAX as usize {
                u64::MAX
            } else {
                max_userid_raw as u64
            };
            Some(Arc::new(UserLimiter::new(UserIdRateLimitConfig {
                window_secs,
                max_requests,
                max_userid,
                user_id_blacklist_enabled,
            })))
        })
        .await
        .as_ref()
        .map(Arc::clone)
}

#[async_trait]
pub trait UserStatusChecker: Send + Sync {
    async fn check_user_status(&self, user_id: &str) -> Result<String, String>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {

    pub sub: Arc<str>,

    pub client_id: Arc<str>,

    pub sid: Arc<str>,

    pub role_id: i16,

    pub username: Arc<str>,

    pub status: Arc<str>,

    pub typ: Arc<str>,

    pub iat: i64,

    pub exp: i64,
}

#[derive(Debug, Clone)]
pub struct JwtConfig {

    pub jwt_header: Arc<str>,

    pub token_prefix: Arc<str>,

    pub access_token_secret: Arc<[u8]>,

    pub refresh_token_secret: Arc<[u8]>,
}
impl JwtConfig {

    pub fn new(
        jwt_header: impl Into<Arc<str>>,
        token_prefix: impl Into<Arc<str>>,
        access_token_secret: impl Into<Arc<[u8]>>,
        refresh_token_secret: impl Into<Arc<[u8]>>,
    ) -> Self {
        Self {
            jwt_header: jwt_header.into(),
            token_prefix: token_prefix.into(),
            access_token_secret: access_token_secret.into(),
            refresh_token_secret: refresh_token_secret.into(),
        }
    }
}

#[inline]
fn default_jwt_validation() -> Validation {
    Validation::new(Algorithm::HS256)
}
impl Default for JwtConfig {
    fn default() -> Self {
        Self {
            jwt_header: "Authorization".into(),
            token_prefix: "Bearer ".into(),
            access_token_secret: Arc::new(
                *b"INSECURE_DEFAULT_ACCESS_SECRET_32_CHARS_REQUIRED_BY_JWT",
            ),
            refresh_token_secret: Arc::new(
                *b"INSECURE_DEFAULT_REFRESH_SECRET_32_CHARS_REQUIRED_BY_JWT",
            ),
        }
    }
}

#[derive(Clone)]
pub struct JwtAuthMiddleware {
    pub config: Arc<JwtConfig>,
}
impl JwtAuthMiddleware {

    pub fn new(config: JwtConfig) -> Self {
        Self {
            config: Arc::new(config),
        }
    }

    pub fn generate_token(&self, claims: &Claims, is_refresh: bool) -> Result<String, String> {
        let header = Header::new(Algorithm::HS256);
        let secret = if is_refresh {
            &self.config.refresh_token_secret
        } else {
            &self.config.access_token_secret
        };
        encode(&header, claims, &EncodingKey::from_secret(secret))
            .map_err(|e| format!("Failed to generate token: {}", e))
    }

    pub fn validate_token(&self, token: &str, is_refresh: bool) -> Result<Claims, String> {
        let validation = default_jwt_validation();
        let secret = if is_refresh {
            &self.config.refresh_token_secret
        } else {
            &self.config.access_token_secret
        };
        let token_data = decode::<Claims>(token, &DecodingKey::from_secret(secret), &validation)
            .map_err(|e| format!("Failed to validate token: {}", e))?;
        Ok(token_data.claims)
    }
}

fn context_from_request(req: &Request) -> RequestContext {
    if let Some(ctx) = req.extensions().get::<RequestContext>() {
        ctx.to_owned()
    } else {
        RequestContext::default()
    }
}

#[allow(clippy::result_large_err)]
pub async fn jwt_auth_middleware(req: Request, next: Next) -> Result<Response, Response> {

    let path = req.uri().path();
    let query = req.uri().query().map_or("", |v| v);
    if (path.contains("/get-content")
        || path.contains("/archive/")
        || path.contains("/compress-download"))
        && query.contains("file_download_token=")
    {
        return Ok(next.run(req).await);
    }

    let context = context_from_request(&req);
    let config = req.extensions().get::<Arc<JwtConfig>>().ok_or_else(|| {
        yh_console_log::yhlog("error", "JWT config is missing in request extensions");
        let app_err = AppError::new(
            ErrorCode::InternalError,
            "JWT config missing".to_string(),
            Arc::clone(&context.request_id),
            Arc::clone(&context.client_ip),
        );
        app_err.into_response()
    })?;
    let header_name = config.jwt_header.as_ref();
    let token_prefix: &str = config.token_prefix.as_ref();


    let auth_header = req
        .headers()
        .get(header_name)
        .and_then(|h| h.to_str().ok())
        .filter(|s| s.starts_with(token_prefix))
        .ok_or_else(|| {
            let app_err = AppError::new(
                ErrorCode::Unauthorized,
                "Missing or invalid Authorization header".to_string(),
                Arc::clone(&context.request_id),
                Arc::clone(&context.client_ip),
            );
            app_err.into_response()
        })?;
    let token = match auth_header.strip_prefix(token_prefix) {
        Some(v) => v.trim_start(),
        None => "",
    };
    if token.is_empty() {
        let app_err = AppError::new(
            ErrorCode::Unauthorized,
            "Empty token".to_string(),
            Arc::clone(&context.request_id),
            Arc::clone(&context.client_ip),
        );
        return Err(app_err.into_response());
    }
    let validation = default_jwt_validation();
    let claims = decode::<Claims>(
        token,
        &DecodingKey::from_secret(&config.access_token_secret),
        &validation,
    )
    .map_err(|e| {
        yh_console_log::yhlog("warn", &format!("JWT token validation failed: {}", e));
        let app_err = AppError::new(
            ErrorCode::Unauthorized,
            format!("Token validation failed: {}", e),
            Arc::clone(&context.request_id),
            Arc::clone(&context.client_ip),
        );
        app_err.into_response()
    })?
    .claims;

    if claims.typ.as_ref() != "access" {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "JWT token type mismatch: expected access, found {}",
                claims.typ
            ),
        );
        let app_err = AppError::new(
            ErrorCode::Unauthorized,
            "Invalid token type".to_string(),
            Arc::clone(&context.request_id),
            Arc::clone(&context.client_ip),
        );
        return Err(app_err.into_response());
    }
    let mut context = context;

    if let Some(user_limiter) = build_user_limiter_from_config().await
        && let Err(e) = user_limiter.run(&claims.sub).await
    {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "User ID rate limit blocked request: user_id={}, reason={}",
                claims.sub, e
            ),
        );
        let app_err = AppError::new(
            ErrorCode::TooManyAttempts,
            e,
            Arc::clone(&context.request_id),
            Arc::clone(&context.client_ip),
        );
        return Err(app_err.into_response());
    }

    if let Some(checker) = req.extensions().get::<Arc<dyn UserStatusChecker>>() {
        match checker.check_user_status(&claims.sub).await {
            Ok(status) => {
                if status == "banned" || status == "inactive" {
                    yh_console_log::yhlog(
                        "warn",
                        &format!("User {} is {} in real-time check", claims.sub, status),
                    );
                    return Err(StatusCode::FORBIDDEN.into_response());
                }
            }
            Err(e) => {
                yh_console_log::yhlog("error", &format!("User status check failed: {}", e));
                return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
            }
        }
    }
    let user_id = claims.sub;
    let user_info = UserInfo {
        user_id: Arc::clone(&user_id),
        session_id: Some(claims.sid),
        role_id: claims.role_id,
        username: Some(claims.username),
        status: Some(claims.status),
    };
    context.user_info = Some(user_info);
    yh_console_log::yhlog("debug", &format!("Auth success for user: {}", user_id));
    context.user_id = Some(user_id);
    context.token = Some(token.into());
    let mut req = req;
    req.extensions_mut().insert(context);
    Ok(next.run(req).await)
}


#[allow(clippy::result_large_err)]
pub async fn admin_permission_middleware(req: Request, next: Next) -> Result<Response, Response> {
    let context = context_from_request(&req);
    if let Some(user_info) = &context.user_info {
        if user_info.role_id != 0 {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "Non-admin user attempted admin access: user_id={}, role_id={}",
                    user_info.user_id, user_info.role_id
                ),
            );
            let app_err = AppError::new(
                ErrorCode::Forbidden,
                "Admin access required".to_string(),
                Arc::clone(&context.request_id),
                Arc::clone(&context.client_ip),
            );
            return Err(app_err.into_response());
        }
        Ok(next.run(req).await)
    } else {
        let app_err = AppError::new(
            ErrorCode::Unauthorized,
            "Authentication required".to_string(),
            Arc::clone(&context.request_id),
            Arc::clone(&context.client_ip),
        );
        Err(app_err.into_response())
    }
}

pub async fn optional_jwt_auth_middleware(req: Request, next: Next) -> Response {
    let Some(config) = req.extensions().get::<Arc<JwtConfig>>() else {
        yh_console_log::yhlog(
            "warn",
            "Optional JWT middleware skipped: JWT config is missing",
        );
        return next.run(req).await;
    };
    let header_name = config.jwt_header.as_ref();
    let token_prefix: &str = config.token_prefix.as_ref();
    if let Some(auth_header) = req.headers().get(header_name).and_then(|h| h.to_str().ok())
        && auth_header.starts_with(token_prefix)
    {
        let token = auth_header.strip_prefix(token_prefix).map_or("", |v| v);
        let validation = default_jwt_validation();
        if let Ok(token_data) = decode::<Claims>(
            token,
            &DecodingKey::from_secret(&config.access_token_secret),
            &validation,
        ) {
            let claims = token_data.claims;
            if claims.typ.as_ref() == "access" {
                let user_info = UserInfo {
                    user_id: claims.sub,
                    session_id: Some(claims.sid),
                    role_id: claims.role_id,
                    username: Some(claims.username),
                    status: Some(claims.status),
                };
                let mut context = context_from_request(&req);
                context.user_info = Some(user_info);
                let mut req = req;
                req.extensions_mut().insert(context);
                return next.run(req).await;
            }
        }
    }
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Request as HttpRequest;
    use chrono::Utc;
    use yh_config_infra::RequestContext as InfraRequestContext;

    fn sample_claims(token_type: &str) -> Claims {
        let now = Utc::now().timestamp();
        Claims {
            sub: Arc::from("user-1"),
            client_id: Arc::from("cid-1"),
            sid: Arc::from("sid-1"),
            role_id: 100,
            username: Arc::from("user"),
            status: Arc::from("active"),
            typ: Arc::from(token_type),
            iat: now,
            exp: now + 3600,
        }
    }

    #[test]
    fn test_jwt_generate_and_validate_access_token() {
        let cfg = JwtConfig::new(
            "Authorization",
            "Bearer ",
            b"01234567890123456789012345678901".as_slice(),
            b"98765432109876543210987654321098".as_slice(),
        );
        let middleware = JwtAuthMiddleware::new(cfg);
        let claims = sample_claims("access");
        let token = middleware.generate_token(&claims, false);
        assert!(token.is_ok());
        let validated = match token {
            Ok(v) => middleware.validate_token(&v, false),
            Err(_) => Err("token generation failed".to_string()),
        };
        assert!(validated.is_ok());
        if let Ok(v) = validated {
            assert_eq!(v.sub.as_ref(), "user-1");
            assert_eq!(v.typ.as_ref(), "access");
        }
    }

    #[test]
    fn test_jwt_rejects_wrong_secret() {
        let cfg_a = JwtConfig::new(
            "Authorization",
            "Bearer ",
            b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".as_slice(),
            b"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".as_slice(),
        );
        let cfg_b = JwtConfig::new(
            "Authorization",
            "Bearer ",
            b"cccccccccccccccccccccccccccccccc".as_slice(),
            b"dddddddddddddddddddddddddddddddd".as_slice(),
        );
        let middleware_a = JwtAuthMiddleware::new(cfg_a);
        let middleware_b = JwtAuthMiddleware::new(cfg_b);
        let claims = sample_claims("access");
        let token = middleware_a.generate_token(&claims, false);
        assert!(token.is_ok());
        let validated = match token {
            Ok(v) => middleware_b.validate_token(&v, false),
            Err(_) => Err("token generation failed".to_string()),
        };
        assert!(validated.is_err());
    }

    #[test]
    fn test_jwt_config_default_values() {
        let cfg = JwtConfig::default();
        assert_eq!(cfg.jwt_header.as_ref(), "Authorization");
        assert_eq!(cfg.token_prefix.as_ref(), "Bearer ");
        assert!(!cfg.access_token_secret.is_empty());
        assert!(!cfg.refresh_token_secret.is_empty());
    }

    #[test]
    fn test_jwt_generate_and_validate_refresh_token() {
        let cfg = JwtConfig::new(
            "Authorization",
            "Bearer ",
            b"01234567890123456789012345678901".as_slice(),
            b"98765432109876543210987654321098".as_slice(),
        );
        let middleware = JwtAuthMiddleware::new(cfg);
        let claims = sample_claims("refresh");
        let token = middleware.generate_token(&claims, true);
        assert!(token.is_ok());
        if let Ok(t) = token {
            let validated = middleware.validate_token(&t, true);
            assert!(validated.is_ok());
            if let Ok(v) = validated {
                assert_eq!(v.typ.as_ref(), "refresh");
            }
        }
    }

    #[test]
    fn test_jwt_validate_invalid_token_fails() {
        let middleware = JwtAuthMiddleware::new(JwtConfig::default());
        let result = middleware.validate_token("invalid.token.value", false);
        assert!(result.is_err());
    }

    #[test]
    fn test_context_from_request_with_and_without_context() {
        let req_without_ctx = HttpRequest::builder().body(axum::body::Body::empty());
        assert!(req_without_ctx.is_ok());
        if let Ok(req) = req_without_ctx {
            let ctx = context_from_request(&req);
            assert!(ctx.request_id.is_empty());
            assert!(ctx.client_ip.is_empty());
        }

        let req_with_body = HttpRequest::builder().body(axum::body::Body::empty());
        assert!(req_with_body.is_ok());
        if let Ok(mut req) = req_with_body {
            let existing = InfraRequestContext {
                request_id: Arc::from("rid-ctx"),
                client_ip: Arc::from("10.0.0.1"),
                client_id: Some(Arc::from("cid-ctx")),
                user_info: None,
                user_id: Some(Arc::from("uid-ctx")),
                token: Some(Arc::from("tk-ctx")),
            };
            req.extensions_mut().insert(existing);
            let ctx = context_from_request(&req);
            assert_eq!(ctx.request_id.as_ref(), "rid-ctx");
            assert_eq!(ctx.client_ip.as_ref(), "10.0.0.1");
            assert_eq!(ctx.client_id.as_deref(), Some("cid-ctx"));
            assert_eq!(ctx.user_id.as_deref(), Some("uid-ctx"));
            assert_eq!(ctx.token.as_deref(), Some("tk-ctx"));
        }
    }
}
