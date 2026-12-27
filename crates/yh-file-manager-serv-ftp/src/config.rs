use serde::{Deserialize, Serialize};
use std::sync::Arc;
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, ConfigDoc)]
pub struct FtpConfig {
    #[config(
        desc_zh = "是否启用FTP文件传输协议服务",
        desc_en = "Whether to enable FTP file transfer protocol service",
        example = "false"
    )]
    pub enabled: Option<bool>,
    #[config(
        desc_zh = "FTP服务监听的IP地址。0.0.0.0 或 :: 或具体 IP",
        desc_en = "IP address the FTP control service listens on. On dual-stack systems you can use 0.0.0.0 or ::; for single-interface deployment you may also set a concrete IPv4 or IPv6 address",
        example = "0.0.0.0"
    )]
    pub host: Option<String>,
    #[config(
        desc_zh = "FTP服务监听的端口号，建议使用1024以上端口，低于1024的端口需要root权限且移动端不支持",
        desc_en = "Port number FTP service listens to, recommend using port above 1024, ports below 1024 require root privileges and are not supported on mobile clients",
        example = "19021"
    )]
    pub port: Option<u16>,
    #[config(
        desc_zh = "被动模式下返回给客户端的IP地址。这里必须填写客户端实际可连接到的服务器IP，不能写127.0.0.1；局域网示例可填192.168.1.100，公网部署应填公网IP",
        desc_en = "IP address returned to the client in passive mode. This must be the actual server IP reachable by the client and must not be 127.0.0.1; for LAN testing use something like 192.168.1.100, and for Internet deployment use the public IP",
        example = "127.0.0.1"
    )]
    pub passive_host: Option<String>,
    #[config(
        desc_zh = "被动模式数据端口在本机绑定的IP地址。0.0.0.0 或 :: 或具体 IP",
        desc_en = "IP address passive data ports bind to locally, falling back to the FTP listen host when omitted. On dual-stack systems you can use 0.0.0.0 or ::; this controls where the server actually listens, not the address returned to clients",
        example = "0.0.0.0"
    )]
    pub passive_bind_host: Option<String>,
    #[config(
        desc_zh = "是否严格要求主动模式 PORT/EPRT 中的IP必须与控制连接来源IP一致。若客户端在NAT、多网卡或特殊网络环境下主动模式连接失败，可设为false以允许客户端上报其他可达IP",
        desc_en = "Whether active mode requires the PORT/EPRT IP to exactly match the control connection peer IP. Set this to false when active mode fails behind NAT, with multiple NICs, or in special network topologies so the client may advertise another reachable IP",
        example = "false"
    )]
    pub strict_active_ip_check: Option<bool>,
    #[config(
        desc_zh = "被动模式数据连接端口范围起始值，建议使用1024以上端口",
        desc_en = "Start value of passive mode data connection port range, recommend using port above 1024",
        example = "19300"
    )]
    pub passive_ports_start: Option<u16>,
    #[config(
        desc_zh = "被动模式数据连接端口范围结束值，建议使用1024以上端口",
        desc_en = "End value of passive mode data connection port range, recommend using port above 1024",
        example = "19400"
    )]
    pub passive_ports_end: Option<u16>,
    #[config(
        desc_zh = "FTP客户端连接时显示的欢迎消息",
        desc_en = "Welcome message displayed when FTP client connects",
        example = "Welcome to FileUni FTP Server"
    )]
    pub greeting: Option<String>,
    #[config(
        desc_zh = "FTP服务允许的最大并发连接数。低性能设备建议5-10，32MB内存设备建议禁用FTP服务",
        desc_en = "Maximum concurrent connections allowed by FTP service. Low-performance devices: recommend 5-10, 32MB RAM: recommend disabling FTP service",
        example = "100"
    )]
    pub max_connections: Option<u32>,
    #[config(
        desc_zh = "FTP连接空闲超时时间（秒），超时后断开连接",
        desc_en = "FTP connection idle timeout (seconds), connection is disconnected after timeout",
        example = "600"
    )]
    pub idle_timeout: Option<u64>,
    #[config(
        desc_zh = "FTP文件传输操作超时时间（秒），超时后中止传输",
        desc_en = "FTP file transfer operation timeout (seconds), transfer is aborted after timeout",
        example = "86400"
    )]
    pub transfer_timeout_secs: Option<u64>,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, ConfigDoc)]
pub struct FtpAppConfig {
    #[config(
        desc_zh = "FTP文件传输服务配置",
        desc_en = "FTP file transfer service configuration"
    )]
    pub file_manager_ftp: FtpConfig,
}
impl ConfigApp for FtpAppConfig {
    fn get_section_name() -> &'static str {
        "file_manager_ftp"
    }
}
impl FtpAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.file_manager_ftp
            .validate(Self::get_section_name(), errors);
    }
}

impl FtpConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_bool!(self.enabled, s, "enabled", errors);
        yh_config_infra::config_collect_gt_zero!(self.port, s, "port", errors);
        yh_config_infra::config_collect_not_empty!(self.host, s, "host", errors);
        yh_config_infra::config_collect_not_empty!(self.passive_host, s, "passive_host", errors);
        yh_config_infra::config_collect_gt_zero!(
            self.passive_ports_start,
            s,
            "passive_ports_start",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.passive_ports_end,
            s,
            "passive_ports_end",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(self.idle_timeout, s, "idle_timeout", errors);
        yh_config_infra::config_collect_gt_zero!(
            self.transfer_timeout_secs,
            s,
            "transfer_timeout_secs",
            errors
        );
        yh_config_infra::config_collect_not_empty!(self.greeting, s, "greeting", errors);
        yh_config_infra::config_collect_gt_zero!(
            self.max_connections,
            s,
            "max_connections",
            errors
        );

        if let (Some(start), Some(end)) = (self.passive_ports_start, self.passive_ports_end)
            && start >= end
        {
            errors.push(format!(
                "[{}] passive_ports_start ({}) must be less than passive_ports_end ({})",
                s, start, end
            ));
        }

        if let Some(ref host) = self.host
            && host.parse::<std::net::IpAddr>().is_err()
        {
            errors.push(format!("[{}] host '{}' is not a valid IP address", s, host));
        }

        if let Some(ref passive_host) = self.passive_host
            && passive_host.parse::<std::net::IpAddr>().is_err()
        {
            errors.push(format!(
                "[{}] passive_host '{}' is not a valid IP address",
                s, passive_host
            ));
        }

        if let Some(ref passive_bind_host) = self.passive_bind_host
            && passive_bind_host.parse::<std::net::IpAddr>().is_err()
        {
            errors.push(format!(
                "[{}] passive_bind_host '{}' is not a valid IP address",
                s, passive_bind_host
            ));
        }
    }
    pub fn is_enabled(&self) -> bool {
        yh_config_infra::config_require_clone!(self.enabled, "file_manager_ftp", "enabled")
    }
    pub fn get_host(&self) -> &str {
        yh_config_infra::config_require_str!(self.host, "file_manager_ftp", "host")
    }
    pub fn get_port(&self) -> u16 {
        yh_config_infra::config_require_clone!(self.port, "file_manager_ftp", "port")
    }
    pub fn get_passive_host(&self) -> &str {
        yh_config_infra::config_require_str!(self.passive_host, "file_manager_ftp", "passive_host")
    }
    pub fn get_passive_bind_host(&self) -> Option<&str> {
        self.passive_bind_host.as_deref()
    }
    pub fn get_strict_active_ip_check(&self) -> bool {
        self.strict_active_ip_check.unwrap_or(true)
    }
    pub fn get_passive_ports_start(&self) -> u16 {
        yh_config_infra::config_require_clone!(
            self.passive_ports_start,
            "file_manager_ftp",
            "passive_ports_start"
        )
    }
    pub fn get_passive_ports_end(&self) -> u16 {
        yh_config_infra::config_require_clone!(
            self.passive_ports_end,
            "file_manager_ftp",
            "passive_ports_end"
        )
    }
    pub fn get_greeting(&self) -> &str {
        yh_config_infra::config_require_str!(self.greeting, "file_manager_ftp", "greeting")
    }
    pub fn get_max_connections(&self) -> u32 {
        yh_config_infra::config_require_clone!(
            self.max_connections,
            "file_manager_ftp",
            "max_connections"
        )
    }
    pub fn get_idle_timeout(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.idle_timeout,
            "file_manager_ftp",
            "idle_timeout"
        )
    }
    pub fn get_transfer_timeout_secs(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.transfer_timeout_secs,
            "file_manager_ftp",
            "transfer_timeout_secs"
        )
    }
}
pub struct FtpConfigManager {
    pub inner: BaseConfigManager<FtpAppConfig>,
}
impl FtpConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(FtpConfigManager { inner })
    }
    pub fn get_config_arc(&self) -> Arc<tokio::sync::RwLock<Arc<FtpAppConfig>>> {
        self.inner.get_config_arc()
    }
    pub async fn get_current_config(&self) -> Arc<FtpAppConfig> {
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
    FtpConfigManager,
    FtpAppConfig,
    FTP_CONFIG_MANAGER,
    init_ftp_config,
    get_ftp_config_manager
);
pub static FTP_CONFIG: once_cell::sync::OnceCell<Arc<tokio::sync::RwLock<Arc<FtpAppConfig>>>> =
    once_cell::sync::OnceCell::new();

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_ftp_app_config() -> FtpAppConfig {
        FtpAppConfig {
            file_manager_ftp: FtpConfig {
                enabled: Some(true),
                host: Some("127.0.0.1".to_string()),
                port: Some(19021),
                passive_host: Some("127.0.0.1".to_string()),
                passive_bind_host: Some("127.0.0.1".to_string()),
                strict_active_ip_check: Some(false),
                passive_ports_start: Some(20000),
                passive_ports_end: Some(20100),
                greeting: Some("Welcome".to_string()),
                max_connections: Some(20),
                idle_timeout: Some(600),
                transfer_timeout_secs: Some(3600),
            },
        }
    }

    #[test]
    fn validate_accepts_valid_ftp_config() {
        let cfg = valid_ftp_app_config();
        let mut errors = Vec::new();
        cfg.validate(&mut errors);
        assert!(errors.is_empty());
    }

    #[test]
    fn validate_rejects_invalid_passive_port_range() {
        let mut cfg = valid_ftp_app_config();
        cfg.file_manager_ftp.passive_ports_start = Some(21000);
        cfg.file_manager_ftp.passive_ports_end = Some(20000);

        let mut errors = Vec::new();
        cfg.validate(&mut errors);

        assert!(!errors.is_empty());
        assert!(errors.join("|").contains("passive_ports_start"));
    }

    #[test]
    fn validate_rejects_invalid_host_ip() {
        let mut cfg = valid_ftp_app_config();
        cfg.file_manager_ftp.host = Some("not-an-ip".to_string());

        let mut errors = Vec::new();
        cfg.validate(&mut errors);

        assert!(!errors.is_empty());
        assert!(errors.join("|").contains("host 'not-an-ip'"));
    }

    #[test]
    fn validate_rejects_invalid_passive_host_ip() {
        let mut cfg = valid_ftp_app_config();
        cfg.file_manager_ftp.passive_host = Some("invalid-host".to_string());

        let mut errors = Vec::new();
        cfg.validate(&mut errors);

        assert!(!errors.is_empty());
        assert!(errors.join("|").contains("passive_host 'invalid-host'"));
    }

    #[test]
    fn validate_rejects_invalid_passive_bind_host_ip() {
        let mut cfg = valid_ftp_app_config();
        cfg.file_manager_ftp.passive_bind_host = Some("invalid-bind-host".to_string());

        let mut errors = Vec::new();
        cfg.validate(&mut errors);

        assert!(!errors.is_empty());
        assert!(
            errors
                .join("|")
                .contains("passive_bind_host 'invalid-bind-host'")
        );
    }

    #[test]
    fn validate_rejects_zero_port() {
        let mut cfg = valid_ftp_app_config();
        cfg.file_manager_ftp.port = Some(0);

        let mut errors = Vec::new();
        cfg.validate(&mut errors);

        assert!(!errors.is_empty());
        assert!(errors.join("|").contains("port"));
    }

    #[test]
    fn validate_rejects_zero_idle_timeout() {
        let mut cfg = valid_ftp_app_config();
        cfg.file_manager_ftp.idle_timeout = Some(0);

        let mut errors = Vec::new();
        cfg.validate(&mut errors);

        assert!(!errors.is_empty());
        assert!(errors.join("|").contains("idle_timeout"));
    }

    #[test]
    fn validate_rejects_empty_greeting() {
        let mut cfg = valid_ftp_app_config();
        cfg.file_manager_ftp.greeting = Some("".to_string());

        let mut errors = Vec::new();
        cfg.validate(&mut errors);

        assert!(!errors.is_empty());
        assert!(errors.join("|").contains("greeting"));
    }

    #[test]
    fn validate_rejects_zero_max_connections() {
        let mut cfg = valid_ftp_app_config();
        cfg.file_manager_ftp.max_connections = Some(0);

        let mut errors = Vec::new();
        cfg.validate(&mut errors);

        assert!(!errors.is_empty());
        assert!(errors.join("|").contains("max_connections"));
    }

    #[test]
    fn test_ftp_config_getter_methods() {
        let cfg = valid_ftp_app_config();

        assert!(cfg.file_manager_ftp.is_enabled());
        assert_eq!(cfg.file_manager_ftp.get_host(), "127.0.0.1");
        assert_eq!(cfg.file_manager_ftp.get_port(), 19021);
        assert_eq!(cfg.file_manager_ftp.get_passive_host(), "127.0.0.1");
        assert_eq!(
            cfg.file_manager_ftp.get_passive_bind_host(),
            Some("127.0.0.1")
        );
        assert!(!cfg.file_manager_ftp.get_strict_active_ip_check());
        assert_eq!(cfg.file_manager_ftp.get_passive_ports_start(), 20000);
        assert_eq!(cfg.file_manager_ftp.get_passive_ports_end(), 20100);
        assert_eq!(cfg.file_manager_ftp.get_greeting(), "Welcome");
        assert_eq!(cfg.file_manager_ftp.get_max_connections(), 20);
        assert_eq!(cfg.file_manager_ftp.get_idle_timeout(), 600);
        assert_eq!(cfg.file_manager_ftp.get_transfer_timeout_secs(), 3600);
    }

    #[test]
    fn test_ftp_config_ipv6_host() {
        let mut cfg = valid_ftp_app_config();
        cfg.file_manager_ftp.host = Some("::1".to_string());
        cfg.file_manager_ftp.passive_host = Some("::1".to_string());
        cfg.file_manager_ftp.passive_bind_host = Some("::1".to_string());

        let mut errors = Vec::new();
        cfg.validate(&mut errors);

        assert!(errors.is_empty(), "IPv6 addresses should be valid");
    }

    #[test]
    fn test_ftp_config_zero_zero_passive_ports() {
        let mut cfg = valid_ftp_app_config();
        cfg.file_manager_ftp.passive_ports_start = Some(0);
        cfg.file_manager_ftp.passive_ports_end = Some(0);

        let mut errors = Vec::new();
        cfg.validate(&mut errors);

        assert!(!errors.is_empty());

        assert!(errors.join("|").contains("passive_ports"));
    }

    #[test]
    fn test_ftp_config_same_passive_ports() {
        let mut cfg = valid_ftp_app_config();
        cfg.file_manager_ftp.passive_ports_start = Some(20000);
        cfg.file_manager_ftp.passive_ports_end = Some(20000);

        let mut errors = Vec::new();
        cfg.validate(&mut errors);

        assert!(!errors.is_empty());
        assert!(errors.join("|").contains("passive_ports_start"));
    }

    #[test]
    fn test_ftp_config_missing_enabled() {
        let mut cfg = valid_ftp_app_config();
        cfg.file_manager_ftp.enabled = None;

        let mut errors = Vec::new();
        cfg.validate(&mut errors);

        assert!(!errors.is_empty());
        assert!(errors.join("|").contains("enabled"));
    }

    #[test]
    fn test_ftp_config_default() {
        let cfg = FtpConfig::default();
        assert!(cfg.enabled.is_none());
        assert!(cfg.host.is_none());
        assert!(cfg.port.is_none());
    }
}
