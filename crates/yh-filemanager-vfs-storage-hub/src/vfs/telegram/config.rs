use crate::config::VfsConnectorConfig;
use crate::vfs::{VfsError, VfsResult};
use std::collections::HashMap;
use std::path::PathBuf;

pub const TELEGRAM_DRIVER: &str = "telegram";
pub const DEFAULT_PART_SIZE_BYTES: u64 = 1_950_000_000;
pub const MAX_PART_SIZE_BYTES: u64 = 1_950_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TelegramProxyMode {
    Web,
    Socks5,
    Direct,
}

impl TelegramProxyMode {
    pub fn parse(value: &str) -> VfsResult<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "web" => Ok(Self::Web),
            "socks5" => Ok(Self::Socks5),
            "direct" => Ok(Self::Direct),
            other => Err(VfsError::Internal(format!(
                "telegram proxy_mode must be web, socks5 or direct, got '{other}'"
            ))),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Socks5 => "socks5",
            Self::Direct => "direct",
        }
    }
}

#[derive(Debug, Clone)]
pub struct TelegramConnectorConfig {
    pub connector_name: String,
    pub api_id: i32,
    pub api_hash: String,
    pub proxy_mode: TelegramProxyMode,
    pub web_proxy_url: Option<String>,
    pub web_proxy_secret: Option<String>,
    pub socks5_url: Option<String>,
    pub session_file: PathBuf,
    pub temp_dir: PathBuf,
    pub part_size_bytes: u64,
}

fn option<'a>(options: &'a HashMap<String, String>, key: &str) -> Option<&'a str> {
    options
        .get(key)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
}

fn require_option(options: &HashMap<String, String>, key: &str) -> VfsResult<String> {
    option(options, key).map(str::to_string).ok_or_else(|| {
        VfsError::Internal(format!(
            "telegram connector option '{key}' is required in the config file"
        ))
    })
}

impl TelegramConnectorConfig {
    pub fn from_connector(config: &VfsConnectorConfig) -> VfsResult<Self> {
        let options = config.options.clone().unwrap_or_default();
        let root = config
            .root
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty() && *value != "/")
            .unwrap_or("{RUNTIMEDIR}/telegram");
        let runtime_dir = yh_config_infra::utils::get_runtime_dir()
            .map(|value| value.to_string())
            .unwrap_or_else(|| ".".to_string());
        let data_dir = PathBuf::from(root.replace("{RUNTIMEDIR}", &runtime_dir));
        let api_id_raw = require_option(&options, "api_id")?;
        let api_id = api_id_raw.parse::<i32>().map_err(|_| {
            VfsError::Internal("telegram connector option 'api_id' must be an integer".to_string())
        })?;
        if api_id <= 0 {
            return Err(VfsError::Internal(
                "telegram connector option 'api_id' must be positive".to_string(),
            ));
        }
        let proxy_mode = TelegramProxyMode::parse(option(&options, "proxy_mode").unwrap_or("web"))?;
        let web_proxy_url = option(&options, "web_proxy_url").map(str::to_string);
        let web_proxy_secret = option(&options, "web_proxy_secret").map(str::to_string);
        let socks5_url = option(&options, "socks5_url").map(str::to_string);
        match proxy_mode {
            TelegramProxyMode::Web => {
                if web_proxy_url.is_none() {
                    return Err(VfsError::Internal(
                        "telegram connector option 'web_proxy_url' is required when proxy_mode is web"
                            .to_string(),
                    ));
                }
                if web_proxy_secret.is_none() {
                    return Err(VfsError::Internal(
                        "telegram connector option 'web_proxy_secret' is required when proxy_mode is web"
                            .to_string(),
                    ));
                }
            }
            TelegramProxyMode::Socks5 => {
                if socks5_url.is_none() {
                    return Err(VfsError::Internal(
                        "telegram connector option 'socks5_url' is required when proxy_mode is socks5"
                            .to_string(),
                    ));
                }
            }
            TelegramProxyMode::Direct => {}
        }
        let part_size_bytes = match option(&options, "part_size_bytes") {
            Some(raw) => raw.parse::<u64>().map_err(|_| {
                VfsError::Internal(
                    "telegram connector option 'part_size_bytes' must be an integer".to_string(),
                )
            })?,
            None => DEFAULT_PART_SIZE_BYTES,
        };
        if part_size_bytes == 0 || part_size_bytes > MAX_PART_SIZE_BYTES {
            return Err(VfsError::Internal(format!(
                "telegram connector option 'part_size_bytes' must be between 1 and {MAX_PART_SIZE_BYTES}"
            )));
        }
        let session_file = option(&options, "session_file")
            .map(|value| PathBuf::from(value.replace("{RUNTIMEDIR}", &runtime_dir)))
            .unwrap_or_else(|| data_dir.join("telegram.session.json"));
        let temp_dir = option(&options, "temp_dir")
            .map(|value| PathBuf::from(value.replace("{RUNTIMEDIR}", &runtime_dir)))
            .unwrap_or_else(|| data_dir.join("tmp"));
        Ok(Self {
            connector_name: config.get_name().to_string(),
            api_id,
            api_hash: require_option(&options, "api_hash")?,
            proxy_mode,
            web_proxy_url,
            web_proxy_secret,
            socks5_url,
            session_file,
            temp_dir,
            part_size_bytes,
        })
    }

    pub fn for_test(connector_name: &str, temp_dir: PathBuf, part_size_bytes: u64) -> Self {
        Self {
            connector_name: connector_name.to_string(),
            api_id: 1,
            api_hash: "test".to_string(),
            proxy_mode: TelegramProxyMode::Direct,
            web_proxy_url: None,
            web_proxy_secret: None,
            socks5_url: None,
            session_file: temp_dir.join("telegram.session.json"),
            temp_dir,
            part_size_bytes,
        }
    }
}
