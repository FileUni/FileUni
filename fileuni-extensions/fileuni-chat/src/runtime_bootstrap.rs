use crate::chat_config::{ChatPluginConfig, load_plugin_config};
use crate::protocol;
use serde::{Deserialize, Serialize};
use std::env;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatPluginBootstrap {
    pub plugin_id: String,
    pub host_api_base_url: String,
    pub host_api_token_present: bool,
    pub config_dir: Option<String>,
    pub config_file: Option<String>,
    pub transport_mode: crate::chat_config::ChatTransportMode,
    pub persistence_mode: crate::chat_config::ChatPersistenceMode,
    pub nextcloud_compat: bool,
    pub supports_webrtc: bool,
    pub supports_mqtt: bool,
    pub wire_protocols: Vec<String>,
}

pub fn build_bootstrap() -> ChatPluginBootstrap {
    let config: ChatPluginConfig = load_plugin_config();
    ChatPluginBootstrap {
        plugin_id: env::var("FILEUNI_PLUGIN_ID").unwrap_or_else(|_| "com.fileuni.chat".to_string()),
        host_api_base_url: env::var("FILEUNI_PLUGIN_HOST_API_BASE_URL")
            .unwrap_or_else(|_| "http://127.0.0.1:19000/api/v1/plugin-host".to_string()),
        host_api_token_present: env::var("FILEUNI_PLUGIN_HOST_API_TOKEN").is_ok(),
        config_dir: env::var("FILEUNI_PLUGIN_CONFIG_DIR").ok(),
        config_file: env::var("FILEUNI_PLUGIN_CONFIG_FILE").ok(),
        transport_mode: config.transport_mode,
        persistence_mode: config.persistence_mode,
        nextcloud_compat: config.nextcloud_compat,
        supports_webrtc: config.enable_webrtc,
        supports_mqtt: config.enable_mqtt_proxy || config.enable_external_mqtt,
        wire_protocols: protocol::wire_protocol_names(),
    }
}
