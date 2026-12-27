use serde::{Deserialize, Serialize};
use std::sync::Arc;
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc, Clone)]
pub struct WebDavConfig {
    #[config(
        desc_zh = "是否启用WebDAV文件共享协议服务",
        desc_en = "Whether to enable WebDAV file sharing protocol service",
        example = "false"
    )]
    pub enabled: Option<bool>,
    #[config(
        desc_zh = "WebDAV服务挂载的访问路径，请使用简单路径如 /dav，不要使用特殊符号",
        desc_en = "Access path where WebDAV service is mounted; use a simple path such as /dav and avoid special characters",
        example = "/dav"
    )]
    pub path: Option<String>,
}

impl WebDavConfig {
    pub fn is_enabled(&self) -> bool {
        yh_config_infra::config_require_clone!(self.enabled, "file_manager_webdav", "enabled")
    }
    pub fn get_path(&self) -> &str {
        yh_config_infra::config_require_str!(self.path, "file_manager_webdav", "path")
    }
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_bool!(self.enabled, s, "enabled", errors);
        yh_config_infra::config_collect_not_empty!(self.path, s, "path", errors);

        if let Some(raw) = self.path.as_deref() {
            let path = raw.trim();
            if !path.starts_with('/') {
                errors.push(format!("{}.path must start with '/' (got: {:?})", s, raw));
            }
            if path == "/" {
                errors.push(format!(
                    "{}.path cannot be '/' because it conflicts with the WebUI static assets",
                    s
                ));
            }
            const RESERVED_PREFIXES: [&str; 4] = ["/api", "/_astro", "/assets", "/favicon.svg"];
            for reserved in RESERVED_PREFIXES {
                if path == reserved
                    || path.starts_with(&format!("{}/", reserved.trim_end_matches('/')))
                {
                    errors.push(format!(
                        "{}.path conflicts with reserved path prefix {:?}",
                        s, reserved
                    ));
                    break;
                }
            }
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc, Clone)]
pub struct WebDavAppConfig {
    #[config(
        desc_zh = "WebDAV文件共享服务配置",
        desc_en = "WebDAV file sharing service configuration"
    )]
    pub file_manager_webdav: WebDavConfig,
}

impl ConfigApp for WebDavAppConfig {
    fn get_section_name() -> &'static str {
        "file_manager_webdav"
    }
}

impl WebDavAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.file_manager_webdav
            .validate(Self::get_section_name(), errors);
    }
}

pub struct WebDavConfigManager {
    pub inner: BaseConfigManager<WebDavAppConfig>,
}

impl WebDavConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(WebDavConfigManager { inner })
    }
    pub fn get_config_arc(&self) -> Arc<tokio::sync::RwLock<Arc<WebDavAppConfig>>> {
        self.inner.get_config_arc()
    }
    pub async fn get_path(&self) -> String {
        self.inner
            .with_config(|cfg| cfg.file_manager_webdav.get_path().to_string())
            .await
    }
    pub fn get_config_path(&self) -> &str {
        self.inner.get_config_path()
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
    WebDavConfigManager,
    WebDavAppConfig,
    WEBDAV_CONFIG_MANAGER,
    init_webdav_config,
    get_webdav_config_manager
);
pub static WEBDAV_CONFIG: once_cell::sync::OnceCell<
    Arc<tokio::sync::RwLock<Arc<WebDavAppConfig>>>,
> = once_cell::sync::OnceCell::new();
pub async fn get_webdav_config() -> Option<Arc<tokio::sync::RwLock<Arc<WebDavAppConfig>>>> {
    get_webdav_config_manager().map(|m| m.get_config_arc())
}
