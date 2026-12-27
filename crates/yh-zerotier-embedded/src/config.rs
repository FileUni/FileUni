use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct ZeroTierEmbeddedConfig {
    #[config(
        desc_zh = "是否启用 ZeroTier 嵌入模块",
        desc_en = "Enable embedded ZeroTier module",
        example = "false"
    )]
    pub enabled: Option<bool>,
    #[config(
        desc_zh = "是否启用管理 API",
        desc_en = "Enable admin API",
        example = "true"
    )]
    pub admin_api_enabled: Option<bool>,
    #[config(
        desc_zh = "ZeroTier 网络 ID",
        desc_en = "ZeroTier network ID",
        example = "0000000000000000"
    )]
    pub network_id: Option<String>,
    #[config(
        desc_zh = "启动时自动加入网络",
        desc_en = "Auto join the network on startup",
        example = "false"
    )]
    pub auto_join: Option<bool>,
    #[config(
        desc_zh = "ZeroTier 公钥身份",
        desc_en = "ZeroTier public identity",
        example = "8056c2e21c:0:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
    )]
    pub identity_public: Option<String>,
    #[config(
        desc_zh = "ZeroTier 私钥身份",
        desc_en = "ZeroTier secret identity",
        example = "8056c2e21c:0:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef:abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"
    )]
    pub identity_secret: Option<String>,
}

impl ZeroTierEmbeddedConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_bool!(self.enabled, s, "enabled", errors);
        yh_config_infra::config_collect_bool!(
            self.admin_api_enabled,
            s,
            "admin_api_enabled",
            errors
        );
        yh_config_infra::config_collect_bool!(self.auto_join, s, "auto_join", errors);

        if self.is_enabled()
            && self.is_auto_join()
            && self.network_id.as_deref().unwrap_or("").trim().is_empty()
        {
            errors.push(format!(
                "[{}] network_id is required when auto_join is true",
                s
            ));
        }

        let public = self.identity_public.as_deref().unwrap_or("").trim();
        let secret = self.identity_secret.as_deref().unwrap_or("").trim();
        if (public.is_empty() && !secret.is_empty()) || (!public.is_empty() && secret.is_empty()) {
            errors.push(format!(
                "[{}] identity_public and identity_secret must both be set or both be empty",
                s
            ));
        }
    }

    pub fn is_enabled(&self) -> bool {
        yh_config_infra::config_require_copy!(self.enabled, "zerotier_embedded", "enabled")
    }

    pub fn is_admin_api_enabled(&self) -> bool {
        yh_config_infra::config_require_copy!(
            self.admin_api_enabled,
            "zerotier_embedded",
            "admin_api_enabled"
        )
    }

    pub fn is_auto_join(&self) -> bool {
        yh_config_infra::config_require_copy!(self.auto_join, "zerotier_embedded", "auto_join")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct ZeroTierEmbeddedAppConfig {
    #[config(
        desc_zh = "ZeroTier 嵌入配置",
        desc_en = "Embedded ZeroTier configuration"
    )]
    pub zerotier_embedded: ZeroTierEmbeddedConfig,
}

impl ConfigApp for ZeroTierEmbeddedAppConfig {
    fn get_section_name() -> &'static str {
        "zerotier_embedded"
    }
}

impl ZeroTierEmbeddedAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.zerotier_embedded
            .validate(Self::get_section_name(), errors);
    }
}

pub struct ZeroTierEmbeddedConfigManager {
    pub inner: BaseConfigManager<ZeroTierEmbeddedAppConfig>,
}

impl ZeroTierEmbeddedConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(Self { inner })
    }

    pub fn get_config_arc(&self) -> Arc<RwLock<Arc<ZeroTierEmbeddedAppConfig>>> {
        self.inner.get_config_arc()
    }

    pub fn get_config_path(&self) -> &str {
        self.inner.get_config_path()
    }
}

impl_config_manager_boilerplate!(
    ZeroTierEmbeddedConfigManager,
    ZeroTierEmbeddedAppConfig,
    ZEROTIER_EMBEDDED_CONFIG_MANAGER,
    init_zerotier_embedded_config,
    get_zerotier_embedded_config_manager
);

pub fn get_zerotier_embedded_config() -> Option<Arc<RwLock<Arc<ZeroTierEmbeddedAppConfig>>>> {
    get_config_arc()
}
