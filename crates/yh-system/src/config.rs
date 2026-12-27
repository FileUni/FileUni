use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct SystemConfig {
    #[config(
        desc_zh = "系统临时目录",
        desc_en = "System temporary directory",
        example = "{RUNTIMEDIR}/tmp"
    )]
    pub temp_dir: Option<Arc<str>>,
}

impl SystemConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_not_empty!(self.temp_dir, s, "temp_dir", errors);
    }

    pub fn get_temp_dir(&self) -> &str {
        yh_config_infra::config_require_str!(self.temp_dir, "system", "temp_dir")
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct SystemAppConfig {
    #[config(desc_zh = "系统级配置", desc_en = "System-level configuration")]
    pub system: SystemConfig,
}

impl ConfigApp for SystemAppConfig {
    fn get_section_name() -> &'static str {
        "system"
    }
}

impl SystemAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.system.validate(Self::get_section_name(), errors);
    }
}

pub struct SystemConfigManager {
    pub inner: BaseConfigManager<SystemAppConfig>,
}

impl SystemConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(Self { inner })
    }

    pub fn get_config_arc(&self) -> Arc<RwLock<Arc<SystemAppConfig>>> {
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

impl_config_manager_boilerplate!(
    SystemConfigManager,
    SystemAppConfig,
    SYSTEM_CONFIG_MANAGER,
    init_system_config,
    get_system_config_manager
);

pub fn get_system_config() -> Option<Arc<RwLock<Arc<SystemAppConfig>>>> {
    get_config_arc()
}
