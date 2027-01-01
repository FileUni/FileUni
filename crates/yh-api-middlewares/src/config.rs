use serde::{Deserialize, Serialize};
use std::sync::Arc;
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct ContextConfig {
    #[config(
        desc_zh = "请求ID的HTTP头名称，用于请求链路追踪",
        desc_en = "Request ID HTTP header name for request tracing",
        example = "x-request-id"
    )]
    pub request_id_header: Option<Arc<str>>,
    #[config(
        desc_zh = "客户端IP来源HTTP头名称列表，逗号分隔，按优先顺序搜索",
        desc_en = "Client IP source HTTP header names list, comma-separated, searched in priority order",
        example = "x-forwarded-for,x-real-ip"
    )]
    pub getip_headers: Option<Arc<str>>,
}

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct CorsConfig {
    #[config(
        desc_zh = "跨域请求允许的来源，* 表示允许所有来源",
        desc_en = "Allowed origins for cross-origin requests, * means allow all origins",
        example = "*"
    )]
    pub allowed_origin: Option<Arc<str>>,
    #[config(
        desc_zh = "跨域请求允许的HTTP方法，逗号分隔",
        desc_en = "Allowed HTTP methods for cross-origin requests, comma-separated",
        example = "GET,POST,PUT,DELETE,OPTIONS"
    )]
    pub allowed_methods: Option<Arc<str>>,
    #[config(
        desc_zh = "跨域请求允许的HTTP头，逗号分隔",
        desc_en = "Allowed HTTP headers for cross-origin requests, comma-separated",
        example = "Content-Type,Authorization,X-Client-Id"
    )]
    pub allowed_headers: Option<Arc<str>>,
    #[config(
        desc_zh = "是否允许跨域请求携带凭证（如Cookie）",
        desc_en = "Whether to allow cross-origin requests to carry credentials (such as cookies)",
        example = "false"
    )]
    pub allow_credentials: Option<bool>,
}

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct RateLimitConfig {
    #[config(
        desc_zh = "限流时间窗口长度（秒），在此窗口内统计请求数量",
        desc_en = "Rate limit time window length (seconds), requests are counted within this window",
        example = "60"
    )]
    pub window_secs: Option<u64>,
    #[config(
        desc_zh = "限流窗口内允许的最大请求数，超出将被拒绝",
        desc_en = "Maximum requests allowed within rate limit window, requests beyond will be rejected",
        example = "100"
    )]
    pub max_requests: Option<u64>,
}

impl RateLimitConfig {
    pub fn get_window_secs(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.window_secs,
            "middleware",
            "rate_limit.window_secs"
        )
    }
    pub fn get_max_requests(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.max_requests,
            "middleware",
            "rate_limit.max_requests"
        )
    }
}

pub type IpRateLimitConfig = RateLimitConfig;

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct BaseAuthConfig {
    #[config(
        desc_zh = "访问受保护的OpenAPI文档所需的HTTP Basic认证用户名",
        desc_en = "HTTP Basic Authentication username for accessing protected OpenAPI documentation",
        example = "admin"
    )]
    pub username: Option<Arc<str>>,
    #[config(
        desc_zh = "访问受保护的OpenAPI文档所需的HTTP Basic认证密码",
        desc_en = "HTTP Basic Authentication password for accessing protected OpenAPI documentation",
        example = "admin888"
    )]
    pub password: Option<Arc<str>>,
    #[config(
        desc_zh = "是否为OpenAPI JSON文档启用Basic认证",
        desc_en = "Whether to enable Basic Authentication for OpenAPI JSON documentation",
        example = "true"
    )]
    pub openapi_json_enable_baseauth: Option<bool>,
}

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct BruteForceConfig {
    #[config(
        desc_zh = "是否启用暴力破解防护功能",
        desc_en = "Whether to enable brute force protection feature",
        example = "true"
    )]
    pub enabled: Option<bool>,
    #[config(
        desc_zh = "单个IP+用户组合允许的最大失败次数",
        desc_en = "Maximum failures allowed per IP + User combination",
        example = "5"
    )]
    pub max_failures_per_user_ip: Option<u32>,
    #[config(
        desc_zh = "单个IP全局允许的最大失败次数",
        desc_en = "Maximum global failures allowed per IP",
        example = "20"
    )]
    pub max_failures_per_ip_global: Option<u32>,
    #[config(
        desc_zh = "触发防护后的锁定时长（秒）",
        desc_en = "Lockout duration in seconds after protection is triggered",
        example = "300"
    )]
    pub lockout_secs: Option<u64>,
    #[config(
        desc_zh = "是否启用指数退避锁定机制",
        desc_en = "Whether to enable exponential backoff lockout mechanism",
        example = "true"
    )]
    pub enable_exponential_backoff: Option<bool>,
}

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct ClientIdRateLimitConfig {
    #[config(
        desc_zh = "限流时间窗口长度（秒）",
        desc_en = "Rate limit time window length (seconds)",
        example = "60"
    )]
    pub window_secs: Option<u64>,
    #[config(
        desc_zh = "时间窗口内允许的最大请求数",
        desc_en = "Maximum requests allowed within time window",
        example = "150"
    )]
    pub max_requests: Option<u64>,
    #[config(
        desc_zh = "客户端ID来源HTTP头名称",
        desc_en = "Client ID source HTTP header name",
        example = "x-client-id"
    )]
    pub client_id_header: Option<Arc<str>>,
    #[config(
        desc_zh = "客户端ID来源Cookie名称",
        desc_en = "Client ID source Cookie name",
        example = "client-id"
    )]
    pub client_id_cookie: Option<Arc<str>>,
    #[config(
        desc_zh = "是否启用客户端ID黑名单校验",
        desc_en = "Whether to enable client ID blacklist validation",
        example = "false"
    )]
    pub client_id_blacklist_enabled: Option<bool>,
    #[config(
        desc_zh = "最大跟踪客户端ID数量",
        desc_en = "Maximum number of tracked client IDs",
        example = "500"
    )]
    pub max_cid: Option<usize>,
}

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct UserIdRateLimitConfig {
    #[config(
        desc_zh = "限流时间窗口长度（秒）",
        desc_en = "Rate limit time window length (seconds)",
        example = "60"
    )]
    pub window_secs: Option<u64>,
    #[config(
        desc_zh = "时间窗口内允许的最大请求数",
        desc_en = "Maximum requests allowed within time window",
        example = "200"
    )]
    pub max_requests: Option<u64>,
    #[config(
        desc_zh = "是否启用用户ID黑名单校验",
        desc_en = "Whether to enable user ID blacklist validation",
        example = "false"
    )]
    pub user_id_blacklist_enabled: Option<bool>,
    #[config(
        desc_zh = "最大跟踪用户ID数量",
        desc_en = "Maximum number of tracked user IDs",
        example = "100"
    )]
    pub max_userid: Option<usize>,
}

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct MiddlewareConfig {
    #[config(
        desc_zh = "请求上下文配置，包括请求ID和IP获取",
        desc_en = "Request context configuration, including request ID and IP retrieval"
    )]
    pub context: ContextConfig,
    #[config(
        desc_zh = "跨域资源共享配置，控制CORS行为",
        desc_en = "Cross-Origin Resource Sharing configuration, controls CORS behavior"
    )]
    pub cors: CorsConfig,
    #[config(
        desc_zh = "IP地址限流配置，防止滥用和DDoS攻击",
        desc_en = "IP address rate limit configuration, prevents abuse and DDoS attacks"
    )]
    pub ip_rate_limit: RateLimitConfig,
    #[config(
        desc_zh = "暴力破解防护配置",
        desc_en = "Brute force protection configuration"
    )]
    pub brute_force: BruteForceConfig,
    #[config(
        desc_zh = "客户端ID限流配置",
        desc_en = "Client ID rate limit configuration"
    )]
    pub client_id_rate_limit: ClientIdRateLimitConfig,
    #[config(
        desc_zh = "用户ID限流配置",
        desc_en = "User ID rate limit configuration"
    )]
    pub user_id_rate_limit: UserIdRateLimitConfig,
    #[config(
        desc_zh = "OpenAPI文档访问控制的Basic认证配置",
        desc_en = "Basic Authentication configuration for OpenAPI documentation access control"
    )]
    pub base_auth: BaseAuthConfig,
}

impl MiddlewareConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_min_len!(
            self.base_auth.username,
            s,
            "base_auth.username",
            3,
            errors
        );
        yh_config_infra::config_collect_min_len!(
            self.base_auth.password,
            s,
            "base_auth.password",
            8,
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.base_auth.openapi_json_enable_baseauth,
            s,
            "base_auth.openapi_json_enable_baseauth",
            errors
        );
        yh_config_infra::config_collect_not_empty!(
            self.context.request_id_header,
            s,
            "context.request_id_header",
            errors
        );
        yh_config_infra::config_collect_not_empty!(
            self.context.getip_headers,
            s,
            "context.getip_headers",
            errors
        );
        yh_config_infra::config_collect_not_empty!(
            self.cors.allowed_origin,
            s,
            "cors.allowed_origin",
            errors
        );
        yh_config_infra::config_collect_not_empty!(
            self.cors.allowed_methods,
            s,
            "cors.allowed_methods",
            errors
        );
        yh_config_infra::config_collect_not_empty!(
            self.cors.allowed_headers,
            s,
            "cors.allowed_headers",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.cors.allow_credentials,
            s,
            "cors.allow_credentials",
            errors
        );
        if self.cors.allow_credentials == Some(true)
            && self.cors.allowed_origin.as_deref() == Some("*")
        {
            errors.push(format!(
                "[{}] cors.allowed_origin cannot be '*' when cors.allow_credentials=true",
                s
            ));
        }
        yh_config_infra::config_collect_gt_zero!(
            self.ip_rate_limit.window_secs,
            s,
            "ip_rate_limit.window_secs",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.ip_rate_limit.max_requests,
            s,
            "ip_rate_limit.max_requests",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.brute_force.enabled,
            s,
            "brute_force.enabled",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.brute_force.max_failures_per_user_ip,
            s,
            "brute_force.max_failures_per_user_ip",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.brute_force.max_failures_per_ip_global,
            s,
            "brute_force.max_failures_per_ip_global",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.brute_force.lockout_secs,
            s,
            "brute_force.lockout_secs",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.brute_force.enable_exponential_backoff,
            s,
            "brute_force.enable_exponential_backoff",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.client_id_rate_limit.window_secs,
            s,
            "client_id_rate_limit.window_secs",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.client_id_rate_limit.max_requests,
            s,
            "client_id_rate_limit.max_requests",
            errors
        );
        yh_config_infra::config_collect_not_empty!(
            self.client_id_rate_limit.client_id_header,
            s,
            "client_id_rate_limit.client_id_header",
            errors
        );
        yh_config_infra::config_collect_not_empty!(
            self.client_id_rate_limit.client_id_cookie,
            s,
            "client_id_rate_limit.client_id_cookie",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.client_id_rate_limit.client_id_blacklist_enabled,
            s,
            "client_id_rate_limit.client_id_blacklist_enabled",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.client_id_rate_limit.max_cid,
            s,
            "client_id_rate_limit.max_cid",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.user_id_rate_limit.window_secs,
            s,
            "user_id_rate_limit.window_secs",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.user_id_rate_limit.max_requests,
            s,
            "user_id_rate_limit.max_requests",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.user_id_rate_limit.user_id_blacklist_enabled,
            s,
            "user_id_rate_limit.user_id_blacklist_enabled",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.user_id_rate_limit.max_userid,
            s,
            "user_id_rate_limit.max_userid",
            errors
        );
    }
    pub fn get_request_id_header(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.context.request_id_header,
            "middleware",
            "context.request_id_header"
        )
    }
    pub fn get_getip_headers(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.context.getip_headers,
            "middleware",
            "context.getip_headers"
        )
    }
    pub fn get_allowed_origin(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.cors.allowed_origin,
            "middleware",
            "cors.allowed_origin"
        )
    }
    pub fn get_allowed_methods(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.cors.allowed_methods,
            "middleware",
            "cors.allowed_methods"
        )
    }
    pub fn get_allowed_headers(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.cors.allowed_headers,
            "middleware",
            "cors.allowed_headers"
        )
    }
    pub fn is_allow_credentials(&self) -> bool {
        yh_config_infra::config_require_clone!(
            self.cors.allow_credentials,
            "middleware",
            "cors.allow_credentials"
        )
    }
    pub fn get_base_auth_username(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.base_auth.username,
            "middleware",
            "base_auth.username"
        )
    }
    pub fn get_base_auth_password(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.base_auth.password,
            "middleware",
            "base_auth.password"
        )
    }
    pub fn is_openapi_json_enable_baseauth(&self) -> bool {
        yh_config_infra::config_require_clone!(
            self.base_auth.openapi_json_enable_baseauth,
            "middleware",
            "base_auth.openapi_json_enable_baseauth"
        )
    }
}

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct MiddlewareAppConfig {
    #[config(
        desc_zh = "API中间件全局配置（CORS、限流、认证）",
        desc_en = "API Middleware global configuration (CORS, Rate Limit, Auth)"
    )]
    pub middleware: MiddlewareConfig,
}

impl ConfigApp for MiddlewareAppConfig {
    fn get_section_name() -> &'static str {
        "middleware"
    }
}

impl MiddlewareAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.middleware.validate(Self::get_section_name(), errors);
    }
}

pub struct MiddlewareConfigManager {
    pub inner: BaseConfigManager<MiddlewareAppConfig>,
}

impl MiddlewareConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(MiddlewareConfigManager { inner })
    }
    pub fn get_config_arc(&self) -> Arc<tokio::sync::RwLock<Arc<MiddlewareAppConfig>>> {
        self.inner.get_config_arc()
    }
    pub async fn validate(&self) -> Result<(), String> {
        self.inner
            .with_config(|app_config| {
                let mut errors = Vec::new();
                app_config.validate(&mut errors);
                if errors.is_empty() {
                    Ok(())
                } else {
                    Err(errors.join(", "))
                }
            })
            .await
    }
}

impl_config_manager_boilerplate!(
    MiddlewareConfigManager,
    MiddlewareAppConfig,
    MIDDLEWARE_CONFIG_MANAGER,
    init_middleware_config,
    get_middleware_config_manager
);

pub fn get_middleware_config() -> Option<Arc<tokio::sync::RwLock<Arc<MiddlewareAppConfig>>>> {
    MIDDLEWARE_CONFIG_MANAGER.get().map(|m| m.get_config_arc())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_app_config() -> MiddlewareAppConfig {
        MiddlewareAppConfig {
            middleware: MiddlewareConfig {
                base_auth: BaseAuthConfig {
                    username: Some("admin".into()),
                    password: Some("password123".into()),
                    openapi_json_enable_baseauth: Some(true),
                },
                context: ContextConfig {
                    request_id_header: Some("x-rid".into()),
                    getip_headers: Some("x-ip".into()),
                },
                cors: CorsConfig {
                    allowed_origin: Some("https://example.com".into()),
                    allowed_methods: Some("GET".into()),
                    allowed_headers: Some("Content-Type".into()),
                    allow_credentials: Some(true),
                },
                ip_rate_limit: RateLimitConfig {
                    window_secs: Some(60),
                    max_requests: Some(100),
                },
                brute_force: BruteForceConfig {
                    enabled: Some(true),
                    max_failures_per_user_ip: Some(5),
                    max_failures_per_ip_global: Some(20),
                    lockout_secs: Some(300),
                    enable_exponential_backoff: Some(false),
                },
                client_id_rate_limit: ClientIdRateLimitConfig {
                    window_secs: Some(60),
                    max_requests: Some(150),
                    client_id_header: Some("x-client-id".into()),
                    client_id_cookie: Some("client-id".into()),
                    client_id_blacklist_enabled: Some(false),
                    max_cid: Some(500),
                },
                user_id_rate_limit: UserIdRateLimitConfig {
                    window_secs: Some(60),
                    max_requests: Some(200),
                    user_id_blacklist_enabled: Some(false),
                    max_userid: Some(100),
                },
            },
        }
    }

    #[test]
    fn test_middleware_config_validation() {
        let mut cfg = valid_app_config();
        let mut errors = Vec::new();
        cfg.validate(&mut errors);
        assert!(
            errors.is_empty(),
            "Valid config should produce no errors, got: {:?}",
            errors
        );


        cfg.middleware.base_auth.username = Some("ad".into());
        let mut errors = Vec::new();
        cfg.validate(&mut errors);
        assert!(!errors.is_empty(), "Short username should produce error");
    }

    #[test]
    fn test_rate_limit_config_none() {
        let config = RateLimitConfig {
            window_secs: None,
            max_requests: None,
        };
        assert_eq!(config.window_secs, None);
        assert_eq!(config.max_requests, None);
    }

    #[test]
    fn test_client_id_rate_limit_config() {
        let config = ClientIdRateLimitConfig {
            window_secs: Some(60),
            max_requests: Some(150),
            client_id_header: Some("x-client-id".into()),
            client_id_cookie: Some("client-id".into()),
            client_id_blacklist_enabled: Some(false),
            max_cid: Some(500),
        };

        assert_eq!(config.window_secs, Some(60));
        assert_eq!(config.max_requests, Some(150));
    }

    #[test]
    fn test_user_id_rate_limit_config() {
        let config = UserIdRateLimitConfig {
            window_secs: Some(60),
            max_requests: Some(200),
            user_id_blacklist_enabled: Some(false),
            max_userid: Some(100),
        };

        assert_eq!(config.window_secs, Some(60));
        assert_eq!(config.max_requests, Some(200));
    }

    #[test]
    fn test_middleware_config_getters() {
        let cfg = valid_app_config();
        assert_eq!(cfg.middleware.get_request_id_header(), "x-rid");
        assert_eq!(cfg.middleware.get_getip_headers(), "x-ip");
        assert_eq!(cfg.middleware.get_allowed_origin(), "https://example.com");
        assert_eq!(cfg.middleware.get_allowed_methods(), "GET");
        assert_eq!(cfg.middleware.get_allowed_headers(), "Content-Type");
        assert!(cfg.middleware.is_allow_credentials());
        assert_eq!(cfg.middleware.get_base_auth_username(), "admin");
        assert_eq!(cfg.middleware.get_base_auth_password(), "password123");
        assert!(cfg.middleware.is_openapi_json_enable_baseauth());
    }

    #[test]
    fn test_validate_rejects_zero_limits() {
        let mut cfg = valid_app_config();
        cfg.middleware.ip_rate_limit.window_secs = Some(0);
        cfg.middleware.ip_rate_limit.max_requests = Some(0);

        let mut errors = Vec::new();
        cfg.validate(&mut errors);
        assert!(!errors.is_empty());
    }
}
