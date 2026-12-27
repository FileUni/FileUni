use serde::{Deserialize, Serialize};
use std::{env, fs};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ChatTransportMode {
    Ws,
    Mq,
    #[default]
    WsP2p,
    MqP2p,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ChatPersistenceMode {
    ServerStore,
    #[default]
    ClientOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct MqttConfig {
    pub broker_url: String,
    pub username: String,
    pub password: String,
    pub topic_prefix: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct WebRtcConfig {
    pub stun_servers: Vec<String>,
    pub turn_servers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatPluginConfig {
    pub transport_mode: ChatTransportMode,
    pub persistence_mode: ChatPersistenceMode,
    pub enable_webrtc: bool,
    pub enable_embedded_websocket: bool,
    pub enable_external_mqtt: bool,
    pub nextcloud_compat: bool,
    pub mqtt: MqttConfig,
    pub webrtc: WebRtcConfig,
}

impl Default for ChatPluginConfig {
    fn default() -> Self {
        Self {
            transport_mode: ChatTransportMode::default(),
            persistence_mode: ChatPersistenceMode::default(),
            enable_webrtc: true,
            enable_embedded_websocket: true,
            enable_external_mqtt: false,
            nextcloud_compat: true,
            mqtt: MqttConfig::default(),
            webrtc: WebRtcConfig::default(),
        }
    }
}

pub fn load_plugin_config() -> ChatPluginConfig {
    let Some(path) = env::var("FILEUNI_PLUGIN_CONFIG_FILE").ok() else {
        return ChatPluginConfig::default();
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|content| toml::from_str::<ChatPluginConfig>(&content).ok())
        .unwrap_or_default()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatConfigValidationResult {
    pub valid: bool,
    pub errors: Vec<String>,
}

pub fn validate_plugin_config(config: &ChatPluginConfig) -> ChatConfigValidationResult {
    let mut errors = Vec::new();

    match config.transport_mode {
        ChatTransportMode::Ws => {
            if !config.enable_embedded_websocket {
                errors.push("transport_mode=ws requires enable_embedded_websocket=true".to_string());
            }
        }
        ChatTransportMode::Mq => {
            if !config.enable_external_mqtt {
                errors.push("transport_mode=mq requires enable_external_mqtt=true".to_string());
            }
        }
        ChatTransportMode::WsP2p => {
            if !config.enable_embedded_websocket {
                errors.push("transport_mode=ws+p2p requires enable_embedded_websocket=true".to_string());
            }
            if !config.enable_webrtc {
                errors.push("transport_mode=ws+p2p requires enable_webrtc=true".to_string());
            }
        }
        ChatTransportMode::MqP2p => {
            if !config.enable_external_mqtt {
                errors.push("transport_mode=mq+p2p requires enable_external_mqtt=true".to_string());
            }
            if !config.enable_webrtc {
                errors.push("transport_mode=mq+p2p requires enable_webrtc=true".to_string());
            }
        }
    }

    if config.enable_external_mqtt && config.mqtt.topic_prefix.trim().is_empty() {
        errors.push("mqtt.topic_prefix cannot be empty when MQTT transport is enabled".to_string());
    }

    if config.enable_external_mqtt && config.mqtt.broker_url.trim().is_empty() {
        errors.push("enable_external_mqtt=true requires mqtt.broker_url".to_string());
    }

    if matches!(config.persistence_mode, ChatPersistenceMode::ServerStore) && !config.nextcloud_compat {
        errors.push("server-store mode must keep nextcloud_compat enabled during migration stage".to_string());
    }

    ChatConfigValidationResult {
        valid: errors.is_empty(),
        errors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ws_p2p_requires_ws_and_webrtc() {
        let config = ChatPluginConfig {
            transport_mode: ChatTransportMode::WsP2p,
            enable_embedded_websocket: false,
            enable_webrtc: false,
            ..ChatPluginConfig::default()
        };
        let result = validate_plugin_config(&config);
        assert!(!result.valid);
        assert_eq!(result.errors.len(), 2);
    }

    #[test]
    fn external_mqtt_requires_broker_url() {
        let config = ChatPluginConfig {
            transport_mode: ChatTransportMode::Mq,
            enable_external_mqtt: true,
            mqtt: MqttConfig {
                broker_url: String::new(),
                username: String::new(),
                password: String::new(),
                topic_prefix: "fileuni/chat".to_string(),
            },
            ..ChatPluginConfig::default()
        };
        let result = validate_plugin_config(&config);
        assert!(!result.valid);
        assert!(result.errors.iter().any(|v| v.contains("broker_url")));
    }
}
