use matrix_sdk::{Client as SdkClient, config::SyncSettings};
use tauri::{AppHandle, Emitter};
use tokio::sync::{Mutex, RwLock, watch};
use tokio::time::{interval, Duration};
use std::sync::Arc;
use std::collections::HashMap;

pub type LastMessages = Arc<RwLock<HashMap<String, (String, i64)>>>;

#[derive(Debug, Clone, serde::Serialize)]
pub struct RoomUpdate {
    pub id: String,
    pub last_message: Option<String>,
    pub last_message_timestamp: Option<i64>,
    pub unread_count: u64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct NewMessageEvent {
    pub room_id: String,
    pub event_id: String,
    pub sender: String,
    pub body: String,
    pub timestamp: i64,
    pub msgtype: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct TypingEvent {
    pub room_id: String,
    pub users: Vec<String>,
}

pub struct SyncManager {
    client: SdkClient,
    app_handle: AppHandle,
    stop_tx: watch::Sender<bool>,
    next_batch: Arc<Mutex<Option<String>>>,
    last_messages: LastMessages,
}

fn extract_message(raw: &serde_json::value::RawValue, room_id: &str) -> Option<NewMessageEvent> {
    let parsed: serde_json::Value = serde_json::from_str(raw.get()).ok()?;
    let content = parsed.get("content")?;
    let body = content.get("body")?.as_str()?.to_string();
    let msgtype = content.get("msgtype").and_then(|v| v.as_str()).unwrap_or("m.text").to_string();
    let sender = parsed.get("sender")?.as_str()?.to_string();
    let timestamp = parsed.get("origin_server_ts")?.as_i64().unwrap_or(0);
    let event_id = parsed.get("event_id")?.as_str()?.to_string();
    Some(NewMessageEvent { room_id: room_id.to_string(), event_id, sender, body, timestamp, msgtype })
}

fn extract_typing(raw: &serde_json::value::RawValue) -> Option<Vec<String>> {
    let parsed: serde_json::Value = serde_json::from_str(raw.get()).ok()?;
    let content = parsed.get("content")?;
    let user_ids = content.get("user_ids")?.as_array()?;
    let users: Vec<String> = user_ids.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect();
    Some(users)
}

impl SyncManager {
    pub fn new(client: SdkClient, app_handle: AppHandle, last_messages: LastMessages) -> Self {
        let (stop_tx, _) = watch::channel(false);
        Self {
            client,
            app_handle,
            stop_tx,
            next_batch: Arc::new(Mutex::new(None)),
            last_messages,
        }
    }

    pub fn start(&self) {
        let client = self.client.clone();
        let app_handle = self.app_handle.clone();
        let mut stop_rx = self.stop_tx.subscribe();
        let next_batch = self.next_batch.clone();
        let last_messages = self.last_messages.clone();

        tokio::spawn(async move {
            let mut tick = interval(Duration::from_secs(3));
            let mut backoff = Duration::from_secs(1);
            const MAX_BACKOFF: Duration = Duration::from_secs(60);
            loop {
                tokio::select! {
                    _ = tick.tick() => {}
                    _ = stop_rx.changed() => {
                        let _ = app_handle.emit("matrix-sync-status", "stopped");
                        return;
                    }
                }

                let settings = {
                    let token = next_batch.lock().await.clone();
                    match token {
                        Some(t) => SyncSettings::default().token(t),
                        None => SyncSettings::default(),
                    }
                };

                match client.sync_once(settings).await {
                    Ok(response) => {
                        *next_batch.lock().await = Some(response.next_batch.clone());

                        for (room_id, room) in &response.rooms.join {

                            for event in &room.timeline.events {
                                if let Some(msg) = extract_message(event.event.json(), room_id.as_str()) {
                                    let rid = room_id.as_str().to_string();
                                    let mut map = last_messages.write().await;
                                    if msg.timestamp > map.get(&rid).map(|(_, t)| *t).unwrap_or(0) {
                                        map.insert(rid, (msg.body.clone(), msg.timestamp));
                                    }
                                    let _ = app_handle.emit("matrix-new-message", &msg);
                                }
                            }


                            for event in &room.ephemeral {
                                if let Some(users) = extract_typing(event.json()) {
                                    let ev = TypingEvent {
                                        room_id: room_id.as_str().to_string(),
                                        users,
                                    };
                                    let _ = app_handle.emit("matrix-typing", &ev);
                                }
                            }
                        }

                        let rooms: Vec<RoomUpdate> = client.rooms().into_iter().map(|room| {
                            let room_id = room.room_id().to_string();
                            let unread = room.num_unread_notifications();
                            let (body, ts) = last_messages
                                .try_read()
                                .ok()
                                .and_then(|m| m.get(&room_id).cloned())
                                .unwrap_or_default();
                            RoomUpdate {
                                id: room_id,
                                last_message: if body.is_empty() { None } else { Some(body) },
                                last_message_timestamp: if ts > 0 { Some(ts) } else { None },
                                unread_count: unread,
                            }
                        }).collect();

                        let _ = app_handle.emit("matrix-rooms-updated", &rooms);
                        let _ = app_handle.emit("matrix-sync-status", "synced");
                        backoff = Duration::from_secs(1);
                        tick = interval(Duration::from_secs(3));
                    }
                    Err(e) => {
                        let _ = app_handle.emit("matrix-error", e.to_string());
                        tick = interval(backoff);
                        backoff = (backoff * 2).min(MAX_BACKOFF);
                        continue;
                    }
                }
            }
        });
    }

    pub fn stop(&self) {
        let _ = self.stop_tx.send(true);
    }
}
