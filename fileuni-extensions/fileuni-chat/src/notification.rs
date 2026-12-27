use crate::runtime_model::{ChatMessageModel, RoomModel};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatNotificationTargetParams {
    pub room_id: String,
    pub message_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatNotificationTarget {
    pub kind: String,
    pub plugin_id: String,
    pub plugin_route: String,
    pub params: ChatNotificationTargetParams,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatNotificationAction {
    pub r#type: String,
    pub target: ChatNotificationTarget,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatNotificationMetadata {
    pub room_id: String,
    pub message_id: String,
    pub sender_user_id: Option<String>,
    pub sender_display_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatNotificationExtraData {
    pub action: ChatNotificationAction,
    pub chat: ChatNotificationMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatNotificationRequest {
    pub title: String,
    pub content: String,
    pub msg_type: String,
    pub level: String,
    pub recipient_ids: Vec<String>,
    pub extra_data: ChatNotificationExtraData,
}

fn message_preview(content: &str) -> String {
    let trimmed = content.trim();
    if trimmed.chars().count() <= 96 {
        return trimmed.to_string();
    }
    let preview = trimmed.chars().take(93).collect::<String>();
    format!("{}...", preview)
}

pub fn build_chat_notification_request(
    plugin_id: &str,
    room: &RoomModel,
    message: &ChatMessageModel,
    recipients: &[String],
    sender_user_id: Option<&str>,
    sender_display_name: &str,
) -> ChatNotificationRequest {
    let title = if room.is_group {
        format!("New message in {}", room.name)
    } else {
        format!("New message from {}", sender_display_name)
    };
    let content = format!("{}: {}", sender_display_name, message_preview(&message.content));
    ChatNotificationRequest {
        title,
        content,
        msg_type: "message".to_string(),
        level: "info".to_string(),
        recipient_ids: recipients.to_vec(),
        extra_data: ChatNotificationExtraData {
            action: ChatNotificationAction {
                r#type: "navigate".to_string(),
                target: ChatNotificationTarget {
                    kind: "plugin".to_string(),
                    plugin_id: plugin_id.to_string(),
                    plugin_route: "/chat".to_string(),
                    params: ChatNotificationTargetParams {
                        room_id: room.id.clone(),
                        message_id: message.id.clone(),
                    },
                },
            },
            chat: ChatNotificationMetadata {
                room_id: room.id.clone(),
                message_id: message.id.clone(),
                sender_user_id: sender_user_id.map(ToOwned::to_owned),
                sender_display_name: sender_display_name.to_string(),
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime_model::{ChatMessageModel, MessageStatus, RoomModel};

    #[test]
    fn build_request_includes_plugin_navigation_target() {
        let room = RoomModel {
            id: "room-a".to_string(),
            name: "Migration Group".to_string(),
            is_group: true,
            unread_count: 1,
            last_message: None,
        };
        let message = ChatMessageModel {
            id: "msg-a".to_string(),
            from: "Alice".to_string(),
            to: "room-a".to_string(),
            content: "hello".to_string(),
            is_group: true,
            timestamp: 1,
            transport: "ws".to_string(),
            status: MessageStatus::Delivered,
            edited: false,
            deleted: false,
        };
        let payload = build_chat_notification_request(
            "com.fileuni.chat",
            &room,
            &message,
            &["00000000-0000-0000-0000-000000000001".to_string()],
            Some("00000000-0000-0000-0000-000000000002"),
            "Alice",
        );

        assert_eq!(payload.extra_data.action.target.plugin_route, "/chat");
        assert_eq!(payload.extra_data.action.target.params.room_id, "room-a");
        assert_eq!(payload.extra_data.chat.message_id, "msg-a");
    }
}
