use crate::chat_config::{ChatPluginConfig, ChatTransportMode};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ChatRuntimeBackend {
    WebSocket,
    MqttExternal,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatRuntimeSelection {
    pub backend: ChatRuntimeBackend,
    pub enable_p2p: bool,
    pub nextcloud_compat: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum MessageStatus {
    Sending,
    Delivered,
    Read,
    Failed,
    Recalled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatMessageModel {
    pub id: String,
    pub from: String,
    pub to: String,
    pub content: String,
    pub is_group: bool,
    pub timestamp: i64,
    pub transport: String,
    pub status: MessageStatus,
    pub edited: bool,
    pub deleted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RoomModel {
    pub id: String,
    pub name: String,
    pub is_group: bool,
    pub unread_count: usize,
    pub last_message: Option<ChatMessageModel>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ParticipantModel {
    pub room_id: String,
    pub actor_type: String,
    pub actor_id: String,
    pub display_name: String,
    pub is_moderator: bool,
    pub in_call: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum InviteState {
    Active,
    Revoked,
    Accepted,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InviteModel {
    pub room_id: String,
    pub invite_id: String,
    pub nickname: String,
    pub code: String,
    pub state: InviteState,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MessageStateTransition {
    pub from: MessageStatus,
    pub to: MessageStatus,
    pub allowed: bool,
}

pub fn resolve_runtime_selection(config: &ChatPluginConfig) -> ChatRuntimeSelection {
    let (backend, enable_p2p) = match config.transport_mode {
        ChatTransportMode::Ws => (ChatRuntimeBackend::WebSocket, false),
        ChatTransportMode::Mq => {
            (ChatRuntimeBackend::MqttExternal, false)
        }
        ChatTransportMode::WsP2p => (ChatRuntimeBackend::WebSocket, true),
        ChatTransportMode::MqP2p => (ChatRuntimeBackend::MqttExternal, true),
    };
    ChatRuntimeSelection {
        backend,
        enable_p2p,
        nextcloud_compat: config.nextcloud_compat,
    }
}

pub fn can_transition_status(from: &MessageStatus, to: &MessageStatus) -> bool {
    matches!(
        (from, to),
        (MessageStatus::Sending, MessageStatus::Delivered)
            | (MessageStatus::Sending, MessageStatus::Failed)
            | (MessageStatus::Delivered, MessageStatus::Read)
            | (MessageStatus::Delivered, MessageStatus::Recalled)
            | (MessageStatus::Read, MessageStatus::Recalled)
    ) || from == to
}

pub fn build_demo_message_flow() -> Vec<MessageStateTransition> {
    let states = [
        (MessageStatus::Sending, MessageStatus::Delivered),
        (MessageStatus::Delivered, MessageStatus::Read),
        (MessageStatus::Read, MessageStatus::Recalled),
        (MessageStatus::Sending, MessageStatus::Read),
    ];
    states
        .into_iter()
        .map(|(from, to)| MessageStateTransition {
            allowed: can_transition_status(&from, &to),
            from,
            to,
        })
        .collect()
}

pub fn build_demo_room_models() -> Vec<RoomModel> {
    vec![
        RoomModel {
            id: "dm-admin-user".to_string(),
            name: "Direct chat".to_string(),
            is_group: false,
            unread_count: 1,
            last_message: Some(ChatMessageModel {
                id: "m1".to_string(),
                from: "Administrator".to_string(),
                to: "dm-admin-user".to_string(),
                content: "hello from ws transport".to_string(),
                is_group: false,
                timestamp: 1,
                transport: "ws".to_string(),
                status: MessageStatus::Delivered,
                edited: false,
                deleted: false,
            }),
        },
        RoomModel {
            id: "group-migration".to_string(),
            name: "Migration Group".to_string(),
            is_group: true,
            unread_count: 0,
            last_message: Some(ChatMessageModel {
                id: "m2".to_string(),
                from: "user-a".to_string(),
                to: "group-migration".to_string(),
                content: "p2p offer sent".to_string(),
                is_group: true,
                timestamp: 2,
                transport: "ws+p2p".to_string(),
                status: MessageStatus::Read,
                edited: false,
                deleted: false,
            }),
        },
    ]
}

#[allow(dead_code)]
pub fn build_demo_participants() -> Vec<ParticipantModel> {
    vec![
        ParticipantModel {
            room_id: "dm-admin-user".to_string(),
            actor_type: "users".to_string(),
            actor_id: "42e06fc9-2de8-52cd-a62e-a12eeb852a50".to_string(),
            display_name: "Administrator".to_string(),
            is_moderator: true,
            in_call: true,
        },
        ParticipantModel {
            room_id: "group-migration".to_string(),
            actor_type: "users".to_string(),
            actor_id: "user-a".to_string(),
            display_name: "Alice".to_string(),
            is_moderator: false,
            in_call: false,
        },
    ]
}

#[allow(dead_code)]
pub fn build_demo_invites() -> Vec<InviteModel> {
    vec![InviteModel {
        room_id: "group-migration".to_string(),
        invite_id: "guest-1".to_string(),
        nickname: "Guest One".to_string(),
        code: "invite-demo".to_string(),
        state: InviteState::Active,
    }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_config::ChatPluginConfig;

    #[test]
    fn runtime_selection_prefers_external_mqtt_when_enabled() {
        let config = ChatPluginConfig {
            transport_mode: ChatTransportMode::MqP2p,
            enable_external_mqtt: true,
            ..ChatPluginConfig::default()
        };
        let selection = resolve_runtime_selection(&config);
        assert_eq!(selection.backend, ChatRuntimeBackend::MqttExternal);
        assert!(selection.enable_p2p);
    }

    #[test]
    fn message_state_machine_rejects_sending_to_read_directly() {
        assert!(!can_transition_status(&MessageStatus::Sending, &MessageStatus::Read));
    }

    #[test]
    fn room_models_have_last_messages() {
        let rooms = build_demo_room_models();
        assert!(rooms.iter().all(|room| room.last_message.is_some()));
    }
}
