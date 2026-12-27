pub mod base_auth;
pub mod clientid_limiter;
pub mod config;
pub mod context_middleware;
pub mod cors;
pub mod ip_limiter;
pub mod jwt_auth;
pub mod request_context;
pub mod user_limiter;

pub use base_auth::YhBaseAuth;
pub use clientid_limiter::ClientIdLimiter;
pub use config::{
    BaseAuthConfig, ClientIdRateLimitConfig, ContextConfig, CorsConfig, IpRateLimitConfig,
    MiddlewareAppConfig, MiddlewareConfigManager, UserIdRateLimitConfig, get_middleware_config,
    get_middleware_config_manager, init_middleware_config,
};
pub use context_middleware::ContextMiddleware;
pub use cors::CorsMiddleware;
pub use ip_limiter::IpLimiter;
pub use jwt_auth::{
    JwtAuthMiddleware, JwtConfig, UserStatusChecker, admin_permission_middleware,
    jwt_auth_middleware, optional_jwt_auth_middleware,
};
pub use request_context::{RequestContext, UserInfo, get_context};
pub use user_limiter::UserLimiter;

pub use axum::middleware;
