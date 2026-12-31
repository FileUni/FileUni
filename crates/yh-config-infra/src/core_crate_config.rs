use crate::ConfigDoc;
use crate::manager::BaseConfigManager;
use crate::traits::ConfigApp;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Serialize, Deserialize, Default, Clone, PartialEq, ConfigDoc, utoipa::ToSchema)]
#[serde(default)]
pub struct BrandingConfig {
    #[config(
        desc_zh = "自定义 Logo 图片地址",
        desc_en = "Custom logo image URL",
        example = "/favicon.svg"
    )]
    pub logo_url: Option<String>,
    #[config(
        desc_zh = "自定义站点/应用名称",
        desc_en = "Custom site/app name",
        example = "FileUni"
    )]
    pub logo_name: Option<String>,
    #[config(
        desc_zh = "自定义页脚文本/HTML",
        desc_en = "Custom footer text/HTML",
        example = "© 2026 FileUni"
    )]
    pub footer_text: Option<String>,
}

fn normalize_optional_string(value: Option<String>) -> Option<String> {
    value.and_then(|item| {
        let trimmed = item.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

fn validate_logo_url(value: &str) -> Result<(), String> {
    let lower = value.to_ascii_lowercase();
    if lower.contains("javascript:") || lower.contains("<script") {
        return Err("Invalid characters in Logo URL.".to_string());
    }
    if value.starts_with("http://")
        || value.starts_with("https://")
        || value.starts_with('/')
        || value.starts_with("./")
        || value.starts_with("../")
        || value.starts_with("data:image/")
    {
        return Ok(());
    }
    Err("Logo URL must use http(s), a relative path, or a data:image URL.".to_string())
}

pub fn sanitize_branding_config(config: BrandingConfig) -> BrandingConfig {
    let footer_text = normalize_optional_string(config.footer_text).map(|text| {

        ammonia::clean(&text)
    });

    BrandingConfig {
        logo_url: normalize_optional_string(config.logo_url),
        logo_name: normalize_optional_string(config.logo_name),
        footer_text,
    }
}

pub fn validate_branding_config(config: &BrandingConfig) -> Result<(), String> {
    let sanitized = sanitize_branding_config(config.clone());
    if let Some(logo_url) = sanitized.logo_url.as_deref() {
        if logo_url.len() > 1024 {
            return Err("Logo URL is too long.".to_string());
        }
        validate_logo_url(logo_url)?;
    }
    if let Some(logo_name) = sanitized.logo_name.as_deref()
        && logo_name.chars().count() > 80
    {
        return Err("Logo name is too long.".to_string());
    }
    if let Some(footer_text) = sanitized.footer_text.as_deref()
        && footer_text.chars().count() > 240
    {
        return Err("Footer text is too long.".to_string());
    }
    Ok(())
}

impl BrandingConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        if let Err(reason) = validate_branding_config(self) {
            errors.push(format!("[branding] {}", reason));
        }
    }
}


#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct ServerConfig {

    #[config(
        desc_zh = "主服务器端口，建议使用1024以上端口，低于1024的端口需要root权限且移动端不支持",
        desc_en = "Main server port, recommend using port above 1024, ports below 1024 require root privileges and are not supported on mobile clients",
        example = "19000"
    )]
    pub main_port: u16,

    #[config(
        desc_zh = "主服务器绑定IP。0.0.0.0 或 :: 或具体 IP",
        desc_en = "Main server bind IP",
        example = "0.0.0.0"
    )]
    pub main_ip: Arc<str>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct MemoryAllocatorConfig {
    #[config(
        desc_zh = "内存分配器策略。可选: auto|system|mimalloc|jemalloc。推荐：Linux 优先 jemalloc，Windows/macOS/FreeBSD 优先 mimalloc。auto 会使用编译期启用的分配器并在不支持时回退到可用分配器",
        desc_en = "Allocator policy. Options: auto|system|mimalloc|jemalloc. Recommendation: use jemalloc on Linux, and mimalloc on Windows/macOS/FreeBSD. auto uses compile-time enabled allocator and falls back to available allocator when unsupported",
        example = "auto"
    )]
    pub policy: Arc<str>,
    #[config(
        desc_zh = "硬件调优档位。可选: auto|low_memory|balanced|throughput。用于按设备能力调整分配器参数",
        desc_en = "Hardware tuning profile. Options: auto|low_memory|balanced|throughput. Used to tune allocator behavior by device class",
        example = "balanced"
    )]
    pub profile: Arc<str>,
    #[config(
        desc_zh = "仅 jemalloc：后台清理线程",
        desc_en = "jemalloc only: background purge thread",
        example = "true"
    )]
    pub background_thread: Option<bool>,
    #[config(
        desc_zh = "仅 jemalloc：dirty 脏页衰减毫秒",
        desc_en = "jemalloc only: dirty page decay milliseconds",
        example = "5000"
    )]
    pub dirty_decay_ms: Option<u32>,
    #[config(
        desc_zh = "仅 jemalloc：muzzy 脏页衰减毫秒",
        desc_en = "jemalloc only: muzzy page decay milliseconds",
        example = "10000"
    )]
    pub muzzy_decay_ms: Option<u32>,
    #[config(
        desc_zh = "仅 jemalloc：最大 arena 数量",
        desc_en = "jemalloc only: max arena count",
        example = "4"
    )]
    pub arena_max: Option<u16>,
    #[config(
        desc_zh = "仅 mimalloc：启用大页",
        desc_en = "mimalloc only: enable large pages",
        example = "false"
    )]
    pub enable_large_os_pages: Option<bool>,
    #[config(
        desc_zh = "仅 mimalloc：激进提交内存",
        desc_en = "mimalloc only: eager commit memory",
        example = "false"
    )]
    pub eager_commit: Option<bool>,
    #[config(
        desc_zh = "仅 mimalloc：释放延迟毫秒",
        desc_en = "mimalloc only: purge delay milliseconds",
        example = "10"
    )]
    pub purge_delay_ms: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct FrontendConfig {
    #[config(
        desc_zh = "前端第三方静态资源的 jsDelivr 基础地址",
        desc_en = "jsDelivr base URL for frontend third-party assets",
        example = "https://cdn.jsdelivr.net"
    )]
    pub jsdelivr_mirror_base: Arc<str>,
    #[config(
        desc_zh = "用户登录成功后默认跳转地址，支持相对地址、完整 http/https 地址，或前端 hash 路由参数",
        desc_en = "Default login redirect target. Supports relative URLs, full http/https URLs, or frontend hash route params",
        example = "mod=file-manager&page=files"
    )]
    pub default_login_route: Arc<str>,
}

fn validate_frontend_login_target(route: &str) -> Result<(), &'static str> {
    let trimmed = route.trim();
    if trimmed.is_empty() {
        return Err("route cannot be empty");
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return Ok(());
    }
    if trimmed.starts_with('/') || trimmed.starts_with("./") || trimmed.starts_with("../") {
        return Ok(());
    }

    let params_source = trimmed.strip_prefix('#').unwrap_or(trimmed);
    let params: Vec<(&str, &str)> = params_source
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .collect();
    if params.is_empty() {
        return Err("route must contain query parameters");
    }

    let mod_value = params.iter().find_map(
        |(key, value)| {
            if *key == "mod" { Some(*value) } else { None }
        },
    );
    let page_value = params.iter().find_map(
        |(key, value)| {
            if *key == "page" { Some(*value) } else { None }
        },
    );

    match (mod_value, page_value) {
        (Some("file-manager"), Some("files" | "recent" | "trash" | "favorites" | "shares")) => {
            Ok(())
        }
        (Some("user"), Some("welcome" | "profile" | "security" | "sessions" | "cache")) => Ok(()),
        (
            Some("admin"),
            Some(
                "users" | "user-create" | "user-edit" | "config" | "permissions" | "blacklist"
                | "about" | "AdminAboutPage" | "files" | "fs" | "mounts" | "backup" | "domain-ddns"
                | "domain-ssl" | "web" | "audit" | "tasks",
            ),
        ) => Ok(()),
        (Some("public"), Some("index" | "login" | "register" | "forgot-password" | "accounts")) => {
            Ok(())
        }
        _ => Err("route must contain a supported mod/page pair"),
    }
}

impl FrontendConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        let s = "frontend";
        yh_config_infra::config_val_not_empty!(
            self.jsdelivr_mirror_base,
            s,
            "jsdelivr_mirror_base",
            errors
        );
        yh_config_infra::config_val_not_empty!(
            self.default_login_route,
            s,
            "default_login_route",
            errors
        );
        if let Err(reason) = validate_frontend_login_target(&self.default_login_route) {
            errors.push(format!("[{}] default_login_route invalid: {}", s, reason));
        }
    }

    pub fn get_jsdelivr_mirror_base(&self) -> &str {
        &self.jsdelivr_mirror_base
    }

    pub fn get_default_login_route(&self) -> &str {
        &self.default_login_route
    }
}

#[cfg(test)]
mod tests {
    use super::validate_frontend_login_target;

    #[test]
    fn frontend_default_login_route_accepts_supported_internal_route() {
        assert!(validate_frontend_login_target("mod=file-manager&page=files").is_ok());
        assert!(validate_frontend_login_target("#mod=user&page=security").is_ok());
        assert!(validate_frontend_login_target("mod=user&page=security").is_ok());
        assert!(validate_frontend_login_target("/#mod=file-manager&page=files").is_ok());
        assert!(validate_frontend_login_target("https://example.com/welcome").is_ok());
    }

    #[test]
    fn frontend_default_login_route_rejects_external_or_invalid_route() {
        assert!(validate_frontend_login_target("mod=file-manager&page=login").is_err());
        assert!(validate_frontend_login_target("mod=file-manager").is_err());
        assert!(validate_frontend_login_target("hello-world").is_err());
    }
}

impl MemoryAllocatorConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        let s = "memory_allocator";
        yh_config_infra::config_val_not_empty!(self.policy, s, "policy", errors);
        yh_config_infra::config_val_not_empty!(self.profile, s, "profile", errors);

        let normalized = self.policy.trim().to_ascii_lowercase();
        let allowed = ["auto", "system", "mimalloc", "jemalloc"];
        if !allowed.contains(&normalized.as_str()) {
            errors.push(format!(
                "[{}] policy must be one of auto|system|mimalloc|jemalloc",
                s
            ));
        }

        let normalized_profile = self.profile.trim().to_ascii_lowercase();
        let allowed_profile = ["auto", "low_memory", "balanced", "throughput"];
        if !allowed_profile.contains(&normalized_profile.as_str()) {
            errors.push(format!(
                "[{}] profile must be one of auto|low_memory|balanced|throughput",
                s
            ));
        }

        if let Some(arena_max) = self.arena_max
            && arena_max == 0
        {
            errors.push(format!("[{}] arena_max must be greater than 0", s));
        }
    }
}

impl ServerConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        let s = "server";
        yh_config_infra::config_val_gt_zero!(self.main_port, s, "main_port", errors);
        yh_config_infra::config_val_not_empty!(self.main_ip, s, "main_ip", errors);
    }
    pub fn get_main_port(&self) -> u16 {
        self.main_port
    }
    pub fn get_main_ip(&self) -> &str {
        &self.main_ip
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct AppConfig {
    #[config(
        desc_zh = "主服务网络与监听配置",
        desc_en = "Main service network and listener configuration"
    )]
    pub server: ServerConfig,
    #[config(
        desc_zh = "自定义品牌配置",
        desc_en = "Branding customization configuration"
    )]
    pub branding: BrandingConfig,
    #[config(
        desc_zh = "内存分配器策略与跨硬件调优",
        desc_en = "Allocator policy and cross-hardware tuning"
    )]
    pub memory_allocator: MemoryAllocatorConfig,
    #[config(
        desc_zh = "前端基础能力配置",
        desc_en = "Frontend base capability configuration"
    )]
    pub frontend: FrontendConfig,
}

impl ConfigApp for AppConfig {
    fn get_section_name() -> &'static str {
        "server"
    }
}

impl AppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.server.validate(errors);
        self.branding.validate(errors);
        self.memory_allocator.validate(errors);
        self.frontend.validate(errors);
    }
}

pub struct ConfigManager {
    pub inner: BaseConfigManager<AppConfig>,
}

static CORE_CONFIG_MANAGER: once_cell::sync::OnceCell<Arc<ConfigManager>> =
    once_cell::sync::OnceCell::new();
static CORE_CONFIG: once_cell::sync::OnceCell<Arc<tokio::sync::RwLock<Arc<AppConfig>>>> =
    once_cell::sync::OnceCell::new();

impl ConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(ConfigManager { inner })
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
    pub fn get_config_arc(&self) -> Arc<tokio::sync::RwLock<Arc<AppConfig>>> {
        self.inner.get_config_arc()
    }
}


pub async fn init_core_config(config_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    if CORE_CONFIG_MANAGER.get().is_some() {
        return Ok(());
    }
    let manager = Arc::new(ConfigManager::new(config_path).await?);
    let lock = manager.get_config_arc();
    let _ = CORE_CONFIG_MANAGER.set(manager);
    let _ = CORE_CONFIG.set(lock);
    Ok(())
}

pub fn get_core_config_manager() -> Option<Arc<ConfigManager>> {
    CORE_CONFIG_MANAGER.get().cloned()
}

pub fn get_core_config() -> Option<Arc<tokio::sync::RwLock<Arc<AppConfig>>>> {
    CORE_CONFIG.get().cloned()
}
