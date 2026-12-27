use serde::{Deserialize, Serialize};
use std::sync::Arc;
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc, Clone)]
pub struct SftpConfig {
    #[config(
        desc_zh = "是否启用SFTP安全文件传输协议服务",
        desc_en = "Whether to enable SFTP secure file transfer protocol service",
        example = "false"
    )]
    pub enabled: Option<bool>,
    #[config(
        desc_zh = "SFTP服务监听的IP地址。0.0.0.0 或 :: 或具体 IP",
        desc_en = "IP address SFTP service listens to. On dual-stack systems you can use 0.0.0.0 or ::; for single-interface deployment you may also set a concrete IPv4 or IPv6 address",
        example = "0.0.0.0"
    )]
    pub server: Option<String>,
    #[config(
        desc_zh = "SFTP服务监听的端口号，建议使用1024以上端口，低于1024的端口需要root权限且移动端不支持",
        desc_en = "Port number SFTP service listens to, recommend using port above 1024, ports below 1024 require root privileges and are not supported on mobile clients",
        example = "19022"
    )]
    pub port: Option<u16>,
    #[config(
        desc_zh = "SFTP服务器主机私钥，用于服务端身份验证（多行PEM格式，可使用 ssh-keygen -t ed25519 生成）",
        desc_en = "SFTP server host private key for server-side identity verification (multiline PEM format, generate with ssh-keygen -t ed25519)",
        example = "-----BEGIN OPENSSH PRIVATE KEY-----
b3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQAAAAAAAAABAAAAMwAAAAtzc2gtZW
QyNTUxOQAAACChNEgRM882AJQo/HlmdrY/oHXJTCLWIVbvEcsAPDhnZQAAAJDWBZPt1gWT
7QAAAAtzc2gtZWQyNTUxOQAAACChNEgRM882AJQo/HlmdrY/oHXJTCLWIVbvEcsAPDhnZQ
AAAECPSECdnoVK4oDBLn0sJp8J/A7xu1WxJjEj9yh0WKIAE6E0SBEzzzYAlCj8eWZ2tj+g
dclMItYhVu8RywA8OGdlAAAAC3lAdGhpbmtib29rAQI=
-----END OPENSSH PRIVATE KEY-----"
    )]
    pub host_key: Option<String>,
    #[config(
        desc_zh = "主机私钥类型，可选项: rsa(RSA密钥)|ed25519(Ed25519密钥，推荐，更安全更小)|ecdsa，默认ed25519",
        desc_en = "Host private key type, options: rsa(RSA key)|ed25519(Ed25519 key, recommended, more secure and smaller)|ecdsa, default ed25519",
        example = "ed25519"
    )]
    pub host_key_type: Option<String>,
    #[config(
        desc_zh = "最大认证尝试次数，范围: 1-10，默认3，超过后将断开连接",
        desc_en = "Maximum authentication attempts, range: 1-10, default 3, connection will be disconnected after exceeding",
        example = "3"
    )]
    pub max_auth_attempts: Option<usize>,
    #[config(
        desc_zh = "SFTP会话超时时间（秒），超时后断开连接",
        desc_en = "SFTP session timeout (seconds), connection is disconnected after timeout",
        example = "3600"
    )]
    pub session_timeout: Option<u64>,
    #[config(
        desc_zh = "SFTP服务允许的最大并发连接数。低性能设备建议5-10，32MB内存设备建议禁用SFTP服务",
        desc_en = "Maximum concurrent connections allowed by SFTP service. Low-performance devices: recommend 5-10, 32MB RAM: recommend disabling SFTP service",
        example = "100"
    )]
    pub max_connections: Option<u32>,
    #[config(
        desc_zh = "SFTP服务工作线程数，范围: 1-32。低性能设备建议设为1-2，32MB内存设备建议禁用SFTP服务",
        desc_en = "Number of SFTP service worker threads, range: 1-32. Low-performance devices: recommend 1-2, 32MB RAM: recommend disabling SFTP service",
        example = "4"
    )]
    pub worker_threads: Option<usize>,
}

impl SftpConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_bool!(self.enabled, s, "enabled", errors);
        yh_config_infra::config_collect_gt_zero!(self.port, s, "port", errors);
        yh_config_infra::config_collect_not_empty!(self.server, s, "server", errors);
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
        yh_config_infra::config_collect_gt_zero!(
            self.max_auth_attempts,
            s,
            "max_auth_attempts",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(self.worker_threads, s, "worker_threads", errors);
        yh_config_infra::config_collect_not_empty!(self.host_key, s, "host_key", errors);
        yh_config_infra::config_collect_not_empty!(self.host_key_type, s, "host_key_type", errors);
    }

    pub fn is_enabled(&self) -> bool {
        yh_config_infra::config_require_clone!(self.enabled, "file_manager_sftp", "enabled")
    }
    pub fn get_server(&self) -> &str {
        yh_config_infra::config_require_str!(self.server, "file_manager_sftp", "server")
    }
    pub fn get_port(&self) -> u16 {
        yh_config_infra::config_require_clone!(self.port, "file_manager_sftp", "port")
    }
    pub fn get_host_key(&self) -> &str {
        yh_config_infra::config_require_str!(self.host_key, "file_manager_sftp", "host_key")
    }
    pub fn get_host_key_type(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.host_key_type,
            "file_manager_sftp",
            "host_key_type"
        )
    }
    pub fn get_max_auth_attempts(&self) -> usize {
        yh_config_infra::config_require_clone!(
            self.max_auth_attempts,
            "file_manager_sftp",
            "max_auth_attempts"
        )
    }
    pub fn get_session_timeout(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.session_timeout,
            "file_manager_sftp",
            "session_timeout"
        )
    }
    pub fn get_max_connections(&self) -> u32 {
        yh_config_infra::config_require_clone!(
            self.max_connections,
            "file_manager_sftp",
            "max_connections"
        )
    }
    pub fn get_worker_threads(&self) -> usize {
        yh_config_infra::config_require_clone!(
            self.worker_threads,
            "file_manager_sftp",
            "worker_threads"
        )
    }
}

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc)]
pub struct SftpAppConfig {
    #[config(
        desc_zh = "SFTP 安全文件传输服务配置",
        desc_en = "SFTP secure file transfer service configuration"
    )]
    pub file_manager_sftp: SftpConfig,
}

impl ConfigApp for SftpAppConfig {
    fn get_section_name() -> &'static str {
        "file_manager_sftp"
    }
}

impl SftpAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.file_manager_sftp
            .validate(Self::get_section_name(), errors);
    }
}

pub struct SftpConfigManager {
    pub inner: BaseConfigManager<SftpAppConfig>,
}

impl SftpConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(SftpConfigManager { inner })
    }
    pub fn get_config_arc(&self) -> Arc<tokio::sync::RwLock<Arc<SftpAppConfig>>> {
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
    SftpConfigManager,
    SftpAppConfig,
    SFTP_CONFIG_MANAGER,
    init_sftp_config,
    get_sftp_config_manager
);

pub async fn get_sftp_config() -> Option<Arc<tokio::sync::RwLock<Arc<SftpAppConfig>>>> {
    get_sftp_config_manager().map(|m| m.get_config_arc())
}
