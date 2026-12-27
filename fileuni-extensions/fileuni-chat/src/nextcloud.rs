use crate::chat_config::{ChatPersistenceMode, ChatPluginConfig};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NextcloudChatCapabilities {
    pub app: String,
    pub protocol: String,
    pub websocket_supported: bool,
    pub mqtt_supported: bool,
    pub webrtc_supported: bool,
    pub server_stores_history: bool,
    pub message_retention: String,
    pub guest_supported: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NextcloudCloudCapabilities {
    pub version: String,
    pub spreed: NextcloudCloudSpreedCapabilities,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NextcloudCloudSpreedCapabilities {
    pub features: Vec<String>,
    pub config: serde_json::Value,
}

#[allow(dead_code)]
pub fn build_cloud_capabilities(config: &ChatPluginConfig) -> NextcloudCloudCapabilities {
    NextcloudCloudCapabilities {
        version: "1.0".to_string(),
        spreed: NextcloudCloudSpreedCapabilities {
            features: vec![
                "chat-v2".to_string(),
                "conversation-v4".to_string(),
                "chat-read-status".to_string(),
                "chat-read-marker".to_string(),
                "chat-unread".to_string(),
                "chat-reference-id".to_string(),
                "federation-v1".to_string(),
            ],
            config: serde_json::json!({
                "signaling": {
                    "hello-v2-token-key": "placeholder-public-key"
                },
                "chat": {
                    "max-length": 32000,
                    "mode": if matches!(config.persistence_mode, ChatPersistenceMode::ClientOnly) { "client-only" } else { "server-store" }
                }
            }),
        },
    }
}

pub fn build_nextcloud_chat_capabilities(config: &ChatPluginConfig) -> NextcloudChatCapabilities {
    NextcloudChatCapabilities {
        app: "nextcloud-chat-compatible".to_string(),
        protocol: "nextcloud-chat-capabilities-v1".to_string(),
        websocket_supported: config.enable_embedded_websocket,
        mqtt_supported: config.enable_external_mqtt,
        webrtc_supported: config.enable_webrtc,
        server_stores_history: matches!(config.persistence_mode, ChatPersistenceMode::ServerStore),
        message_retention: match config.persistence_mode {
            ChatPersistenceMode::ClientOnly => "client-only".to_string(),
            ChatPersistenceMode::ServerStore => "server-store".to_string(),
        },
        guest_supported: true,
    }
}
