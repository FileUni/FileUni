use serde::{Deserialize, Serialize};
use std::sync::Arc;
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc, Clone)]
pub struct S3Config {
    #[config(
        desc_zh = "是否启用S3对象存储兼容服务",
        desc_en = "Whether to enable S3 object storage compatible service",
        example = "false"
    )]
    pub enabled: Option<bool>,
    #[config(
        desc_zh = "S3服务监听的IP地址。0.0.0.0 或 :: 或具体 IP",
        desc_en = "IP address S3 service listens to. On dual-stack systems you can use 0.0.0.0 or ::; for single-interface deployment you may also set a concrete IPv4 or IPv6 address",
        example = "0.0.0.0"
    )]
    pub host: Option<String>,
    #[config(
        desc_zh = "S3服务监听的端口号",
        desc_en = "Port number S3 service listens to",
        example = "19090"
    )]
    pub port: Option<u16>,
    #[config(
        desc_zh = "S3存储桶名称",
        desc_en = "S3 bucket name",
        example = "fileuni"
    )]
    pub bucket_name: Option<String>,
    #[config(
        desc_zh = "是否使用HTTPS加密传输",
        desc_en = "Whether to use HTTPS encryption",
        example = "false"
    )]
    pub use_https: Option<bool>,
    #[config(
        desc_zh = "S3会话超时时间（秒）",
        desc_en = "S3 session timeout (seconds)",
        example = "3600"
    )]
    pub session_timeout: Option<u64>,
    #[config(
        desc_zh = "S3服务允许的最大并发连接数",
        desc_en = "Maximum concurrent connections allowed by S3 service",
        example = "100"
    )]
    pub max_connections: Option<u32>,
    #[config(
        desc_zh = "是否启用分片上传支持",
        desc_en = "Whether to enable multipart upload support",
        example = "true"
    )]
    pub enable_multipart_upload: Option<bool>,
    #[config(
        desc_zh = "分片上传状态缓存有效期（秒）",
        desc_en = "Multipart upload state cache TTL (seconds)",
        example = "86400"
    )]
    pub multipart_state_ttl_secs: Option<u64>,
    #[config(
        desc_zh = "单次分片上传允许的最大对象大小（字节）",
        desc_en = "Maximum object size allowed for S3 (bytes)",
        example = "5368709120"
    )]
    pub max_object_size: Option<u64>,
    #[config(
        desc_zh = "默认存储类型: STANDARD|REDUCED_REDUNDANCY",
        desc_en = "Default storage class",
        example = "STANDARD"
    )]
    pub default_storage_class: Option<String>,
}

impl S3Config {
    pub fn is_enabled(&self) -> bool {
        yh_config_infra::config_require_clone!(self.enabled, "file_manager_s3", "enabled")
    }
    pub fn get_host(&self) -> &str {
        yh_config_infra::config_require_str!(self.host, "file_manager_s3", "host")
    }
    pub fn get_port(&self) -> u16 {
        yh_config_infra::config_require_clone!(self.port, "file_manager_s3", "port")
    }
    pub fn get_bucket_name(&self) -> &str {
        yh_config_infra::config_require_str!(self.bucket_name, "file_manager_s3", "bucket_name")
    }
    pub fn is_use_https(&self) -> bool {
        yh_config_infra::config_require_clone!(self.use_https, "file_manager_s3", "use_https")
    }
    pub fn get_session_timeout(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.session_timeout,
            "file_manager_s3",
            "session_timeout"
        )
    }
    pub fn get_max_connections(&self) -> u32 {
        yh_config_infra::config_require_clone!(
            self.max_connections,
            "file_manager_s3",
            "max_connections"
        )
    }
    pub fn is_enable_multipart_upload(&self) -> bool {
        yh_config_infra::config_require_clone!(
            self.enable_multipart_upload,
            "file_manager_s3",
            "enable_multipart_upload"
        )
    }
    pub fn get_multipart_state_ttl_secs(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.multipart_state_ttl_secs,
            "file_manager_s3",
            "multipart_state_ttl_secs"
        )
    }
    pub fn get_max_object_size(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.max_object_size,
            "file_manager_s3",
            "max_object_size"
        )
    }
    pub fn get_default_storage_class(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.default_storage_class,
            "file_manager_s3",
            "default_storage_class"
        )
    }
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_bool!(self.enabled, s, "enabled", errors);
        yh_config_infra::config_collect_not_empty!(self.host, s, "host", errors);
        yh_config_infra::config_collect_not_empty!(self.bucket_name, s, "bucket_name", errors);
        yh_config_infra::config_collect_gt_zero!(self.port, s, "port", errors);
        yh_config_infra::config_collect_gt_zero!(
            self.session_timeout,
            s,
            "session_timeout",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.max_connections,
            s,
            "max_connections",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.enable_multipart_upload,
            s,
            "enable_multipart_upload",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.multipart_state_ttl_secs,
            s,
            "multipart_state_ttl_secs",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.max_object_size,
            s,
            "max_object_size",
            errors
        );
        yh_config_infra::config_collect_not_empty!(
            self.default_storage_class,
            s,
            "default_storage_class",
            errors
        );
    }
}

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc, Clone)]
pub struct S3AppConfig {
    #[config(
        desc_zh = "S3兼容对象存储服务配置",
        desc_en = "S3 compatible object storage service configuration"
    )]
    pub file_manager_s3: S3Config,
}

impl ConfigApp for S3AppConfig {
    fn get_section_name() -> &'static str {
        "file_manager_s3"
    }
}

impl S3AppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.file_manager_s3
            .validate(Self::get_section_name(), errors);
    }
}

pub struct S3ConfigManager {
    pub inner: BaseConfigManager<S3AppConfig>,
}

impl S3ConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(S3ConfigManager { inner })
    }
    pub fn get_config_arc(&self) -> Arc<tokio::sync::RwLock<Arc<S3AppConfig>>> {
        self.inner.get_config_arc()
    }
    pub async fn get_current_config(&self) -> Arc<S3AppConfig> {
        self.inner.get_config_cloned().await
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
    S3ConfigManager,
    S3AppConfig,
    S3_CONFIG_MANAGER,
    init_s3_config,
    get_s3_config_manager
);
pub static S3_CONFIG: once_cell::sync::OnceCell<Arc<tokio::sync::RwLock<Arc<S3AppConfig>>>> =
    once_cell::sync::OnceCell::new();
pub async fn get_s3_config() -> Option<Arc<tokio::sync::RwLock<Arc<S3AppConfig>>>> {
    get_s3_config_manager().map(|m| m.get_config_arc())
}
