use once_cell::sync::OnceCell;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
pub use yh_config_infra::{BaseConfigManager, ConfigApp, ConfigDoc};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct ExternalizeNetConfig {
    #[config(
        desc_zh = "是否启用外部网络模块",
        desc_en = "Enable external network module",
        example = "true"
    )]
    pub enabled: Option<bool>,
    #[config(
        desc_zh = "是否启用网站托管子功能",
        desc_en = "Enable hosting subfeature",
        example = "true"
    )]
    pub hosting_enabled: Option<bool>,
    #[config(
        desc_zh = "是否启用域名自动化子功能",
        desc_en = "Enable domain automation subfeature",
        example = "true"
    )]
    pub automation_enabled: Option<bool>,
    #[config(
        desc_zh = "是否启用管理 API",
        desc_en = "Enable admin API",
        example = "true"
    )]
    pub admin_api_enabled: Option<bool>,
    #[config(
        desc_zh = "运行时全量刷新间隔（秒）",
        desc_en = "Runtime full refresh interval in seconds",
        example = "30"
    )]
    pub refresh_interval_sec: Option<u64>,
    #[config(
        desc_zh = "是否允许跳过 TLS 证书校验",
        desc_en = "Allow insecure TLS for outbound requests",
        example = "false"
    )]
    pub allow_insecure_tls: Option<bool>,
    #[config(
        desc_zh = "HTTP 请求超时（秒）",
        desc_en = "HTTP request timeout in seconds",
        example = "15"
    )]
    pub request_timeout_sec: Option<u64>,
    #[config(
        desc_zh = "Webhook 超时（秒）",
        desc_en = "Webhook timeout in seconds",
        example = "10"
    )]
    pub webhook_timeout_sec: Option<u64>,
    #[config(
        desc_zh = "是否允许 command/cmd 探测方式",
        desc_en = "Allow command/cmd detect method",
        example = "false"
    )]
    pub allow_command_method: Option<bool>,
    #[config(
        desc_zh = "command/cmd 允许命令前缀",
        desc_en = "Allowed command prefixes",
        example = "[\"ip -4 addr\",\"ip -6 addr\"]"
    )]
    pub command_allow_prefixes: Option<Vec<String>>,
    #[config(
        desc_zh = "DNS 解析服务器列表",
        desc_en = "DNS resolver servers",
        example = "[\"https://cloudflare-dns.com/dns-query\"]"
    )]
    pub dns_servers: Option<Vec<String>>,
    #[config(
        desc_zh = "ACME 执行超时（秒）",
        desc_en = "ACME run timeout in seconds",
        example = "1800"
    )]
    pub acme_run_timeout_sec: Option<u64>,
    #[config(
        desc_zh = "证书续签提前天数",
        desc_en = "Renew certificate before days",
        example = "30"
    )]
    pub acme_renew_before_days: Option<i64>,
    #[config(
        desc_zh = "DNS 传播等待秒数",
        desc_en = "DNS propagation wait seconds",
        example = "30"
    )]
    pub dns_propagation_wait_sec: Option<u64>,
    #[config(
        desc_zh = "挑战轮询间隔秒数",
        desc_en = "Challenge poll interval seconds",
        example = "2"
    )]
    pub challenge_poll_interval_sec: Option<u64>,
    #[config(
        desc_zh = "挑战最大轮询次数",
        desc_en = "Challenge max poll count",
        example = "60"
    )]
    pub challenge_max_poll_count: Option<u32>,
    #[config(
        desc_zh = "自动续签最大抖动秒数",
        desc_en = "Max random jitter seconds for renewal",
        example = "480"
    )]
    pub renew_jitter_max_sec: Option<u64>,
    #[config(
        desc_zh = "动态续签比例除数",
        desc_en = "Dynamic renewal ratio divisor",
        example = "3"
    )]
    pub renew_dynamic_ratio_divisor: Option<u64>,
    #[config(
        desc_zh = "短有效期阈值天数",
        desc_en = "Short lifetime threshold days",
        example = "10"
    )]
    pub renew_short_lifetime_days: Option<u64>,
    #[config(
        desc_zh = "短有效期动态续签比例除数",
        desc_en = "Short lifetime dynamic renewal divisor",
        example = "2"
    )]
    pub renew_short_lifetime_divisor: Option<u64>,
    #[config(
        desc_zh = "敏感数据加密密钥",
        desc_en = "Encryption key for sensitive data",
        example = "CHANGE_ME_TO_A_SECURE_STRING_32_BYTES"
    )]
    pub encryption_key: Option<String>,
}

impl ExternalizeNetConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_bool!(self.enabled, s, "enabled", errors);
        yh_config_infra::config_collect_bool!(self.hosting_enabled, s, "hosting_enabled", errors);
        yh_config_infra::config_collect_bool!(
            self.automation_enabled,
            s,
            "automation_enabled",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.admin_api_enabled,
            s,
            "admin_api_enabled",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.refresh_interval_sec,
            s,
            "refresh_interval_sec",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.allow_insecure_tls,
            s,
            "allow_insecure_tls",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.request_timeout_sec,
            s,
            "request_timeout_sec",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.webhook_timeout_sec,
            s,
            "webhook_timeout_sec",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.allow_command_method,
            s,
            "allow_command_method",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.acme_run_timeout_sec,
            s,
            "acme_run_timeout_sec",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.acme_renew_before_days,
            s,
            "acme_renew_before_days",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.dns_propagation_wait_sec,
            s,
            "dns_propagation_wait_sec",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.challenge_poll_interval_sec,
            s,
            "challenge_poll_interval_sec",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.challenge_max_poll_count,
            s,
            "challenge_max_poll_count",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.renew_jitter_max_sec,
            s,
            "renew_jitter_max_sec",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.renew_dynamic_ratio_divisor,
            s,
            "renew_dynamic_ratio_divisor",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.renew_short_lifetime_days,
            s,
            "renew_short_lifetime_days",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.renew_short_lifetime_divisor,
            s,
            "renew_short_lifetime_divisor",
            errors
        );
        yh_config_infra::config_collect_secret_key!(
            self.encryption_key,
            s,
            "encryption_key",
            16,
            errors
        );

        if self.command_allow_prefixes.is_none() {
            errors.push(format!("{}.{} is missing", s, "command_allow_prefixes"));
        }
        if let Some(items) = self.command_allow_prefixes.as_ref() {
            if items.is_empty() {
                errors.push(format!(
                    "{}.{} must not be empty",
                    s, "command_allow_prefixes"
                ));
            }
            if items.iter().any(|item| item.trim().is_empty()) {
                errors.push(format!(
                    "{}.{} contains empty item",
                    s, "command_allow_prefixes"
                ));
            }
        }

        if self.dns_servers.is_none() {
            errors.push(format!("{}.{} is missing", s, "dns_servers"));
        }
        if let Some(items) = self.dns_servers.as_ref() {
            if items.is_empty() {
                errors.push(format!("{}.{} must not be empty", s, "dns_servers"));
            }
            if items.iter().any(|item| item.trim().is_empty()) {
                errors.push(format!("{}.{} contains empty item", s, "dns_servers"));
            }
        }
    }

    pub fn is_enabled(&self) -> bool {
        yh_config_infra::config_require_copy!(self.enabled, "externalize_net", "enabled")
    }

    pub fn is_hosting_enabled(&self) -> bool {
        self.is_enabled()
            && yh_config_infra::config_require_copy!(
                self.hosting_enabled,
                "externalize_net",
                "hosting_enabled"
            )
    }

    pub fn is_automation_enabled(&self) -> bool {
        self.is_enabled()
            && yh_config_infra::config_require_copy!(
                self.automation_enabled,
                "externalize_net",
                "automation_enabled"
            )
    }

    pub fn is_admin_api_enabled(&self) -> bool {
        yh_config_infra::config_require_copy!(
            self.admin_api_enabled,
            "externalize_net",
            "admin_api_enabled"
        )
    }

    pub fn get_refresh_interval_sec(&self) -> u64 {
        yh_config_infra::config_require_copy!(
            self.refresh_interval_sec,
            "externalize_net",
            "refresh_interval_sec"
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct ExternalizeNetAppConfig {
    #[config(desc_zh = "外部网络配置", desc_en = "External network configuration")]
    pub externalize_net: ExternalizeNetConfig,
}

impl ConfigApp for ExternalizeNetAppConfig {
    fn get_section_name() -> &'static str {
        "externalize_net"
    }
}

impl ExternalizeNetAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.externalize_net
            .validate(Self::get_section_name(), errors);
    }
}

pub struct ExternalizeNetConfigManager {
    pub inner: BaseConfigManager<ExternalizeNetAppConfig>,
}

impl ExternalizeNetConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(Self { inner })
    }

    pub fn get_config_arc(&self) -> Arc<RwLock<Arc<ExternalizeNetAppConfig>>> {
        self.inner.get_config_arc()
    }

    pub async fn validate(&self) -> Result<(), String> {
        self.inner
            .with_config(|cfg| {
                let mut errors = Vec::new();
                cfg.validate(&mut errors);
                if errors.is_empty() {
                    Ok(())
                } else {
                    Err(errors.join(", "))
                }
            })
            .await
    }
}

pub static EXTERNALIZE_NET_CONFIG_MANAGER: OnceCell<Arc<ExternalizeNetConfigManager>> =
    OnceCell::new();

pub async fn init_externalize_net_config(
    config_path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    if EXTERNALIZE_NET_CONFIG_MANAGER.get().is_none() {
        let manager = ExternalizeNetConfigManager::new(config_path).await?;
        if EXTERNALIZE_NET_CONFIG_MANAGER
            .set(Arc::new(manager))
            .is_err()
        {
            yh_console_log::yhlog(
                "warn",
                "externalize_net config manager already initialized (concurrent init)",
            );
        }
    }
    Ok(())
}

pub fn get_externalize_net_config_manager() -> Option<Arc<ExternalizeNetConfigManager>> {
    EXTERNALIZE_NET_CONFIG_MANAGER.get().cloned()
}

pub fn get_externalize_net_config() -> Option<Arc<RwLock<Arc<ExternalizeNetAppConfig>>>> {
    EXTERNALIZE_NET_CONFIG_MANAGER
        .get()
        .map(|m| m.get_config_arc())
}
