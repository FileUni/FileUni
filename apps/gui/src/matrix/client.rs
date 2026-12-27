use matrix_sdk::{
    Client as SdkClient, config::SyncSettings,
    ruma::{
        RoomId, OwnedMxcUri,
        events::room::message::{
            RoomMessageEventContent, MessageType,
            ImageMessageEventContent, VideoMessageEventContent,
            AudioMessageEventContent, FileMessageEventContent,
        },
        assign,
    },
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatrixSession {
    pub homeserver_url: String,
    pub access_token: String,
    pub user_id: String,
    pub device_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatrixRoomSummary {
    pub id: String,
    pub name: String,
    pub topic: String,
    pub member_count: u64,
    pub avatar_url: Option<String>,
    pub last_message: Option<String>,
    pub last_message_timestamp: Option<i64>,
    pub unread_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatrixMessageSummary {
    pub event_id: String,
    pub sender: String,
    pub body: String,
    pub timestamp: i64,
    pub msgtype: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetMessagesResult {
    pub messages: Vec<MatrixMessageSummary>,
    pub start: String,
    pub end: Option<String>,
}

fn parse_timeline_event(raw: &serde_json::value::RawValue) -> Option<MatrixMessageSummary> {
    let parsed: serde_json::Value = serde_json::from_str(raw.get()).ok()?;
    let content = parsed.get("content")?;
    let body = content.get("body")?.as_str()?.to_string();
    let msgtype = content.get("msgtype").and_then(|v| v.as_str()).unwrap_or("m.text").to_string();
    let sender = parsed.get("sender")?.as_str()?.to_string();
    let timestamp = parsed.get("origin_server_ts")?.as_i64().unwrap_or(0);
    let event_id = parsed.get("event_id")?.as_str()?.to_string();
    Some(MatrixMessageSummary { event_id, sender, body, timestamp, msgtype })
}

pub struct MatrixClient {
    inner: SdkClient,
    session: MatrixSession,
    last_messages: Arc<RwLock<HashMap<String, (String, i64)>>>,
}

impl MatrixClient {
    pub async fn login(
        homeserver_url: &str,
        username: &str,
        password: &str,
    ) -> Result<Self, String> {
        let inner = SdkClient::builder()
            .homeserver_url(homeserver_url)
            .build()
            .await
            .map_err(|e| format!("Failed to build Matrix client: {e}"))?;

        inner
            .matrix_auth()
            .login_username(username, password)
            .initial_device_display_name("FileUni Matrix")
            .send()
            .await
            .map_err(|e| format!("Matrix login failed: {e}"))?;

        let user_id = inner
            .user_id()
            .ok_or_else(|| "No user ID returned".to_string())?;
        let device_id = inner
            .device_id()
            .ok_or_else(|| "No device ID returned".to_string())?;

        let session = MatrixSession {
            homeserver_url: homeserver_url.to_string(),
            access_token: inner
                .access_token()
                .ok_or_else(|| "No access token returned".to_string())?,
            user_id: user_id.to_string(),
            device_id: device_id.to_string(),
        };

        Ok(Self {
            inner,
            session,
            last_messages: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    pub fn session(&self) -> &MatrixSession {
        &self.session
    }

    pub fn inner_clone(&self) -> SdkClient {
        self.inner.clone()
    }

    #[allow(dead_code)]
    pub fn inner(&self) -> &SdkClient {
        &self.inner
    }

    #[allow(dead_code)]
    pub async fn sync_once(&self) -> Result<matrix_sdk::sync::SyncResponse, String> {
        self.inner
            .sync_once(SyncSettings::default())
            .await
            .map_err(|e| format!("Matrix sync failed: {e}"))
    }

    pub fn last_messages(&self) -> &Arc<RwLock<HashMap<String, (String, i64)>>> {
        &self.last_messages
    }

    pub async fn send_message(&self, room_id: &str, text: &str, reply_to: Option<&str>) -> Result<String, String> {
        let room_id_parsed = RoomId::parse(room_id).map_err(|e| format!("Invalid room ID: {e}"))?;
        let room = self
            .inner
            .get_room(&room_id_parsed)
            .ok_or_else(|| "Room not found or not joined".to_string())?;
        let content = if let Some(reply) = reply_to {
            let json = serde_json::json!({
                "body": text,
                "msgtype": "m.text",
                "m.relates_to": {
                    "m.in_reply_to": {
                        "event_id": reply
                    }
                }
            });
            serde_json::from_value(json).map_err(|e| format!("Failed to build reply content: {e}"))?
        } else {
            RoomMessageEventContent::text_plain(text)
        };
        let response = room
            .send(content)
            .await
            .map_err(|e| format!("Failed to send message: {e}"))?;
        Ok(response.event_id.to_string())
    }

    pub fn get_rooms_summary(&self) -> Vec<MatrixRoomSummary> {
        self.inner
            .rooms()
            .into_iter()
            .map(|room| {
                let room_id = room.room_id();
                let (last_msg, last_ts) = self
                    .last_messages
                    .try_read()
                    .ok()
                    .and_then(|map| map.get(room_id.as_str()).cloned())
                    .unwrap_or_default();
                MatrixRoomSummary {
                    id: room_id.to_string(),
                    name: room.name().unwrap_or_else(|| room_id.to_string()),
                    topic: room.topic().unwrap_or_default(),
                    member_count: room.joined_members_count(),
                    avatar_url: room.avatar_url().map(|u| u.to_string()),
                    last_message: if last_msg.is_empty() { None } else { Some(last_msg) },
                    last_message_timestamp: if last_ts > 0 { Some(last_ts) } else { None },
                    unread_count: room.num_unread_notifications(),
                }
            })
            .collect()
    }

    pub async fn get_room_messages(
        &self,
        room_id: &str,
        limit: u64,
        from: Option<&str>,
    ) -> Result<GetMessagesResult, String> {
        let room_id_parsed = RoomId::parse(room_id).map_err(|e| format!("Invalid room ID: {e}"))?;
        let room = self
            .inner
            .get_room(&room_id_parsed)
            .ok_or_else(|| "Room not found or not joined".to_string())?;

        let mut opts = if let Some(f) = from {
            matrix_sdk::room::MessagesOptions::backward().from(f)
        } else {
            matrix_sdk::room::MessagesOptions::backward()
        };
        opts.limit = matrix_sdk::ruma::UInt::new(limit).unwrap_or(matrix_sdk::ruma::UInt::MAX);
        let response = room.messages(opts).await.map_err(|e| format!("Failed to get messages: {e}"))?;

        let messages = response
            .chunk
            .iter()
            .filter_map(|ev| parse_timeline_event(ev.event.json()))
            .collect();

        Ok(GetMessagesResult {
            messages,
            start: response.start,
            end: response.end,
        })
    }

    pub async fn mark_as_read(&self, room_id: &str, event_id: &str) -> Result<(), String> {
        use matrix_sdk::ruma::api::client::receipt::create_receipt::v3 as create_receipt;

        let room_id_parsed = RoomId::parse(room_id).map_err(|e| format!("Invalid room ID: {e}"))?;
        let event_id_ref = <&matrix_sdk::ruma::EventId>::try_from(event_id)
            .map_err(|e| format!("Invalid event ID: {e}"))?;
        let owned_event_id = event_id_ref.to_owned();

        let request = create_receipt::Request::new(
            room_id_parsed.to_owned(),
            create_receipt::ReceiptType::Read,
            owned_event_id,
        );
        self.inner.send(request, None).await.map_err(|e| format!("Failed to mark as read: {e}"))?;
        Ok(())
    }

    pub async fn set_typing(&self, room_id: &str, typing: bool) -> Result<(), String> {
        let room_id_parsed = RoomId::parse(room_id).map_err(|e| format!("Invalid room ID: {e}"))?;
        let room = self
            .inner
            .get_room(&room_id_parsed)
            .ok_or_else(|| "Room not found or not joined".to_string())?;
        room.typing_notice(typing).await.map_err(|e| format!("Failed to set typing: {e}"))
    }

    pub async fn send_media(
        &self,
        room_id: &str,
        data: Vec<u8>,
        filename: String,
        mime_type: String,
    ) -> Result<String, String> {
        let room_id_parsed = RoomId::parse(room_id).map_err(|e| format!("Invalid room ID: {e}"))?;
        let room = self
            .inner
            .get_room(&room_id_parsed)
            .ok_or_else(|| "Room not found or not joined".to_string())?;

        let mime: mime::Mime = mime_type.parse().map_err(|e| format!("Invalid MIME: {e}"))?;
        let upload_response = room
            .client()
            .media()
            .upload(&mime, data)
            .await
            .map_err(|e| format!("Upload failed: {e}"))?;
        let uri: OwnedMxcUri = upload_response.content_uri;

        let content = assign!(RoomMessageEventContent::text_plain(&filename), {
            msgtype: if mime_type.starts_with("image/") {
                MessageType::Image(ImageMessageEventContent::plain(
                    filename.clone(), uri.clone(),
                ))
            } else if mime_type.starts_with("video/") {
                MessageType::Video(VideoMessageEventContent::plain(
                    filename.clone(), uri.clone(),
                ))
            } else if mime_type.starts_with("audio/") {
                MessageType::Audio(AudioMessageEventContent::plain(
                    filename.clone(), uri.clone(),
                ))
            } else {
                MessageType::File(FileMessageEventContent::plain(
                    filename.clone(), uri.clone(),
                ))
            },
        });

        let response = room
            .send(content)
            .await
            .map_err(|e| format!("Failed to send media: {e}"))?;
        Ok(response.event_id.to_string())
    }

    pub async fn logout(&self) -> Result<(), String> {
        self.inner
            .matrix_auth()
            .logout()
            .await
            .map(|_| ())
            .map_err(|e| format!("Logout failed: {e}"))
    }
}
