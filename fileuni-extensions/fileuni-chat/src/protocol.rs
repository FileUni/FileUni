use crate::chat_config::{ChatPersistenceMode, ChatPluginConfig, ChatTransportMode};
use serde::{Deserialize, Serialize};

pub const WIRE_PROTOCOL_TEXT: &str = "Text";
pub const WIRE_PROTOCOL_ACK: &str = "Ack";
pub const WIRE_PROTOCOL_SIGNAL: &str = "Signal";
pub const WIRE_PROTOCOL_READ: &str = "Read";
pub const WIRE_PROTOCOL_RECALL: &str = "Recall";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatPluginBootstrap {
    pub plugin_id: String,
    pub host_api_base_url: String,
    pub host_api_token_present: bool,
    pub config_dir: Option<String>,
    pub config_file: Option<String>,
    pub transport_mode: ChatTransportMode,
    pub persistence_mode: ChatPersistenceMode,
    pub nextcloud_compat: bool,
    pub supports_webrtc: bool,
    pub supports_mqtt: bool,
    pub wire_protocols: Vec<String>,
}

impl ChatPluginBootstrap {
    pub fn from_env(config: &ChatPluginConfig) -> Self {
        Self {
            plugin_id: std::env::var("FILEUNI_PLUGIN_ID")
                .unwrap_or_else(|_| "com.fileuni.chat".to_string()),
            host_api_base_url: std::env::var("FILEUNI_PLUGIN_HOST_API_BASE_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:19000/api/v1/plugin-host".to_string()),
            host_api_token_present: std::env::var("FILEUNI_PLUGIN_HOST_API_TOKEN").is_ok(),
            config_dir: std::env::var("FILEUNI_PLUGIN_CONFIG_DIR").ok(),
            config_file: std::env::var("FILEUNI_PLUGIN_CONFIG_FILE").ok(),
            transport_mode: config.transport_mode.clone(),
            persistence_mode: config.persistence_mode.clone(),
            nextcloud_compat: config.nextcloud_compat,
            supports_webrtc: config.enable_webrtc,
            supports_mqtt: config.enable_external_mqtt,
            wire_protocols: wire_protocol_names(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatProtocolCapabilities {
    pub supports_ws: bool,
    pub supports_mqtt_external: bool,
    pub supports_webrtc: bool,
    pub supported_transport_modes: Vec<String>,
    pub persistence_notice: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatTransportPolicy {
    pub transport_mode: ChatTransportMode,
    pub handshake_backend: String,
    pub supports_p2p: bool,
    pub server_stores_history: bool,
    pub client_must_persist_history: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WsHandshakeEnvelope {
    pub protocol: String,
    pub auth_mode: String,
    pub persistence_mode: ChatPersistenceMode,
    pub nextcloud_compat: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MqttHandshakeEnvelope {
    pub topic_prefix: String,
    pub broker_mode: String,
    pub persistence_mode: ChatPersistenceMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WebRtcSignalEnvelope {
    pub protocol: String,
    pub room_id: String,
    pub from: String,
    pub to: String,
    pub signal_type: String,
    pub payload_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatMessageSession {
    pub room_id: String,
    pub room_name: String,
    pub is_group: bool,
    pub last_message_preview: String,
    pub transport_backend: String,
    pub unread_count: usize,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WireTextPayload {
    pub id: String,
    pub from: String,
    pub to: String,
    pub content: String,
    pub is_group: bool,
    pub reply_to: Option<String>,
    pub timestamp: i64,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WireSignalPayload {
    pub from: String,
    pub to: String,
    pub data_json: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WireAckPayload {
    pub id: String,
    pub msg_id: String,
    pub status: String,
    pub from: String,
    pub to: String,
    pub is_group: bool,
    pub timestamp: i64,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WireReadPayload {
    pub msg_ids: Vec<String>,
    pub from: String,
    pub to: String,
    pub is_group: bool,
    pub timestamp: i64,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WireRecallPayload {
    pub id: String,
    pub msg_id: String,
    pub from: String,
    pub to: String,
    pub is_group: bool,
    pub timestamp: i64,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type")]
pub enum WireMessage {
    Text { payload: WireTextPayload },
    Signal { payload: WireSignalPayload },
    Ack { payload: WireAckPayload },
    Read { payload: WireReadPayload },
    Recall { payload: WireRecallPayload },
}

pub fn wire_protocol_names() -> Vec<String> {
    vec![
        WIRE_PROTOCOL_TEXT.to_string(),
        WIRE_PROTOCOL_SIGNAL.to_string(),
        WIRE_PROTOCOL_ACK.to_string(),
        WIRE_PROTOCOL_READ.to_string(),
        WIRE_PROTOCOL_RECALL.to_string(),
    ]
}

pub fn build_chat_protocol_capabilities(config: &ChatPluginConfig) -> ChatProtocolCapabilities {
    ChatProtocolCapabilities {
        supports_ws: config.enable_embedded_websocket,
        supports_mqtt_external: config.enable_external_mqtt,
        supports_webrtc: config.enable_webrtc,
        supported_transport_modes: vec![
            "ws".to_string(),
            "mq".to_string(),
            "ws+p2p".to_string(),
            "mq+p2p".to_string(),
        ],
        persistence_notice: match config.persistence_mode {
            ChatPersistenceMode::ClientOnly => "The server does not store chat history. Clients must persist chat history locally.".to_string(),
            ChatPersistenceMode::ServerStore => "The server is allowed to persist chat history under plugin policy.".to_string(),
        },
    }
}

pub fn resolve_transport_policy(config: &ChatPluginConfig) -> ChatTransportPolicy {
    let (handshake_backend, supports_p2p) = match config.transport_mode {
        ChatTransportMode::Ws => ("ws".to_string(), false),
        ChatTransportMode::Mq => ("mq".to_string(), false),
        ChatTransportMode::WsP2p => ("ws".to_string(), true),
        ChatTransportMode::MqP2p => ("mq".to_string(), true),
    };
    ChatTransportPolicy {
        transport_mode: config.transport_mode.clone(),
        handshake_backend,
        supports_p2p,
        server_stores_history: matches!(config.persistence_mode, ChatPersistenceMode::ServerStore),
        client_must_persist_history: matches!(config.persistence_mode, ChatPersistenceMode::ClientOnly),
    }
}

pub fn build_ws_handshake(config: &ChatPluginConfig) -> WsHandshakeEnvelope {
    WsHandshakeEnvelope {
        protocol: "fileuni-chat-ws-v1".to_string(),
        auth_mode: "host-api-token+user-context".to_string(),
        persistence_mode: config.persistence_mode.clone(),
        nextcloud_compat: config.nextcloud_compat,
    }
}

pub fn build_mqtt_handshake(config: &ChatPluginConfig) -> MqttHandshakeEnvelope {
    MqttHandshakeEnvelope {
        topic_prefix: config.mqtt.topic_prefix.clone(),
        broker_mode: "external-mqtt".to_string(),
        persistence_mode: config.persistence_mode.clone(),
    }
}

pub fn build_webrtc_signal(
    room_id: &str,
    from: &str,
    to: &str,
    signal_type: &str,
    payload_json: &str,
) -> WebRtcSignalEnvelope {
    WebRtcSignalEnvelope {
        protocol: "fileuni-chat-webrtc-signal-v1".to_string(),
        room_id: room_id.to_string(),
        from: from.to_string(),
        to: to.to_string(),
        signal_type: signal_type.to_string(),
        payload_json: payload_json.to_string(),
    }
}

pub fn build_demo_room_snapshot() -> Vec<ChatMessageSession> {
    vec![
        ChatMessageSession {
            room_id: "room-demo-private".to_string(),
            room_name: "Direct chat with user-b".to_string(),
            is_group: false,
            last_message_preview: "hello from websocket handshake".to_string(),
            transport_backend: "ws".to_string(),
            unread_count: 1,
        },
        ChatMessageSession {
            room_id: "room-demo-group".to_string(),
            room_name: "Migration Group".to_string(),
            is_group: true,
            last_message_preview: "webrtc offer shared".to_string(),
            transport_backend: "ws+p2p".to_string(),
            unread_count: 0,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_protocol_names_are_stable() {
        let names = wire_protocol_names();
        assert!(names.contains(&WIRE_PROTOCOL_TEXT.to_string()));
        assert!(names.contains(&WIRE_PROTOCOL_SIGNAL.to_string()));
        assert_eq!(names.len(), 5);
    }

    #[test]
    fn text_wire_message_roundtrip() {
        let msg = WireMessage::Text {
            payload: WireTextPayload {
                id: "m1".to_string(),
                from: "u1".to_string(),
                to: "u2".to_string(),
                content: "hello".to_string(),
                is_group: false,
                reply_to: None,
                timestamp: 1,
            },
        };
        let json = serde_json::to_string(&msg).expect("serialize");
        let decoded: WireMessage = serde_json::from_str(&json).expect("deserialize");
        match decoded {
            WireMessage::Text { payload } => assert_eq!(payload.content, "hello"),
            _ => panic!("expected text message"),
        }
    }

    #[test]
    fn transport_policy_reflects_client_only_storage() {
        let config = ChatPluginConfig {
            transport_mode: ChatTransportMode::MqP2p,
            persistence_mode: ChatPersistenceMode::ClientOnly,
            enable_external_mqtt: true,
            enable_webrtc: true,
            ..ChatPluginConfig::default()
        };
        let policy = resolve_transport_policy(&config);
        assert!(policy.supports_p2p);
        assert!(policy.client_must_persist_history);
        assert_eq!(policy.handshake_backend, "mq");
    }

    #[test]
    fn demo_snapshot_contains_two_rooms() {
        let rooms = build_demo_room_snapshot();
        assert_eq!(rooms.len(), 2);
        assert!(rooms.iter().any(|room| room.is_group));
    }
}
