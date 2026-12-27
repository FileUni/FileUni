use crate::state::ZeroTierProtocolKind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProtocolInventoryItem {
    pub protocol: ZeroTierProtocolKind,
    pub enabled: bool,
    pub host: String,
    pub port: u16,
    pub path_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProtocolInventory {
    pub items: Vec<ProtocolInventoryItem>,
}

impl ProtocolInventory {
    pub async fn collect() -> Self {
        let server = yh_config_infra::core_crate_config::get_core_config();
        let (main_ip, main_port) = if let Some(config) = server {
            let read = config.read().await;
            (read.server.main_ip.to_string(), read.server.main_port)
        } else {
            ("127.0.0.1".to_string(), 8080)
        };

        let webdav = if let Some(manager) = yh_file_manager_serv_webdav::get_webdav_config_manager()
        {
            let config_arc = manager.get_config_arc();
            let read = config_arc.read().await;
            ProtocolInventoryItem {
                protocol: ZeroTierProtocolKind::WebDav,
                enabled: read.file_manager_webdav.is_enabled(),
                host: main_ip.clone(),
                port: main_port,
                path_hint: Some(read.file_manager_webdav.get_path().to_string()),
            }
        } else {
            ProtocolInventoryItem {
                protocol: ZeroTierProtocolKind::WebDav,
                enabled: false,
                host: main_ip.clone(),
                port: main_port,
                path_hint: None,
            }
        };

        let s3 = if let Some(manager) = yh_file_manager_serv_s3::get_s3_config_manager() {
            let read = manager.get_current_config().await;
            ProtocolInventoryItem {
                protocol: ZeroTierProtocolKind::S3,
                enabled: read.file_manager_s3.is_enabled(),
                host: read
                    .file_manager_s3
                    .host
                    .clone()
                    .unwrap_or_else(|| "127.0.0.1".to_string()),
                port: read.file_manager_s3.get_port(),
                path_hint: None,
            }
        } else {
            ProtocolInventoryItem {
                protocol: ZeroTierProtocolKind::S3,
                enabled: false,
                host: "127.0.0.1".to_string(),
                port: 0,
                path_hint: None,
            }
        };

        let sftp = if let Some(manager) = yh_file_manager_serv_sftp::get_sftp_config_manager() {
            let config_arc = manager.get_config_arc();
            let read = config_arc.read().await;
            ProtocolInventoryItem {
                protocol: ZeroTierProtocolKind::Sftp,
                enabled: read.file_manager_sftp.is_enabled(),
                host: read
                    .file_manager_sftp
                    .server
                    .clone()
                    .unwrap_or_else(|| "127.0.0.1".to_string()),
                port: read.file_manager_sftp.get_port(),
                path_hint: None,
            }
        } else {
            ProtocolInventoryItem {
                protocol: ZeroTierProtocolKind::Sftp,
                enabled: false,
                host: "127.0.0.1".to_string(),
                port: 0,
                path_hint: None,
            }
        };

        let ftp = if let Some(manager) = yh_file_manager_serv_ftp::get_ftp_config_manager() {
            let read = manager.get_current_config().await;
            ProtocolInventoryItem {
                protocol: ZeroTierProtocolKind::Ftp,
                enabled: read.file_manager_ftp.is_enabled(),
                host: read
                    .file_manager_ftp
                    .host
                    .clone()
                    .unwrap_or_else(|| "127.0.0.1".to_string()),
                port: read.file_manager_ftp.get_port(),
                path_hint: None,
            }
        } else {
            ProtocolInventoryItem {
                protocol: ZeroTierProtocolKind::Ftp,
                enabled: false,
                host: "127.0.0.1".to_string(),
                port: 0,
                path_hint: None,
            }
        };

        Self {
            items: vec![
                ProtocolInventoryItem {
                    protocol: ZeroTierProtocolKind::Web,
                    enabled: true,
                    host: main_ip.clone(),
                    port: main_port,
                    path_hint: Some("/".to_string()),
                },
                ProtocolInventoryItem {
                    protocol: ZeroTierProtocolKind::Api,
                    enabled: true,
                    host: main_ip,
                    port: main_port,
                    path_hint: Some("/api/v1".to_string()),
                },
                webdav,
                s3,
                sftp,
                ftp,
            ],
        }
    }
}
