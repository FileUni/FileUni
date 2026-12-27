#[path = "dev_server/host_bridge.rs"]
mod host_bridge;

use axum::{
    Router,
    extract::{Path, Query, State, ws::{Message, WebSocket, WebSocketUpgrade}},
    http::HeaderMap,
    response::IntoResponse,
    routing::{delete, get, post},
};
use fileuni_chat::{
    chat_config::load_plugin_config,
    nextcloud::{build_cloud_capabilities, build_nextcloud_chat_capabilities},
    protocol::{
        ChatPluginBootstrap, WireMessage, WireTextPayload, build_chat_protocol_capabilities,
        build_mqtt_handshake, build_webrtc_signal, build_ws_handshake, resolve_transport_policy,
    },
    runtime_model::{
        ChatMessageModel, ChatRuntimeBackend, InviteModel, InviteState, MessageStatus,
        ParticipantModel, RoomModel, build_demo_invites, build_demo_message_flow,
        build_demo_participants, build_demo_room_models, resolve_runtime_selection,
    },
};
use futures_util::{SinkExt, StreamExt};
use host_bridge::{ForwardedUser, forwarded_user_from_headers, send_chat_notification};
use rumqttc::{AsyncClient, Event, Incoming, MqttOptions, QoS, Transport};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, net::SocketAddr, sync::Arc};
use tokio::sync::{RwLock, broadcast};

const DEFAULT_ADMIN_USER_ID: &str = "42e06fc9-2de8-52cd-a62e-a12eeb852a50";
const DEFAULT_ADMIN_DISPLAY_NAME: &str = "Administrator";

#[derive(Clone)]
struct AppState {
    rooms: Arc<RwLock<Vec<RoomModel>>>,
    messages: Arc<RwLock<HashMap<String, Vec<ChatMessageModel>>>>,
    participants: Arc<RwLock<HashMap<String, Vec<ParticipantModel>>>>,
    invites: Arc<RwLock<HashMap<String, Vec<InviteModel>>>>,
    signals: Arc<RwLock<HashMap<String, Vec<serde_json::Value>>>>,
    peers: Arc<RwLock<HashMap<String, Vec<WebRtcPeerState>>>>,
    ws_hub: Arc<RwLock<HashMap<String, broadcast::Sender<String>>>>,
    mqtt_client: Option<AsyncClient>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DirectRoomRequest {
    user_id: String,
    display_name: String,
    current_user_id: Option<String>,
    current_display_name: Option<String>,
    current_role_id: Option<i16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SendTextRequest {
    room_id: String,
    from: String,
    to: String,
    content: String,
    is_group: bool,
    current_user_id: Option<String>,
    current_display_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CreateRoomRequest {
    id: String,
    name: String,
    is_group: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct UserSearchQuery {
    keyword: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct UserSearchInfo {
    user_id: String,
    nickname: Option<String>,
    username: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct InviteInfo {
    id: String,
    nickname: String,
    code: String,
    is_revoked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DeleteRoomResponse {
    deleted: bool,
    room_id: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ChatHistoryQuery {
    #[allow(dead_code)]
    #[serde(rename = "lookIntoFuture")]
    look_into_future: Option<u8>,
    limit: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
struct MarkReadRequest {
    #[serde(rename = "lastReadMessage")]
    last_read_message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct MentionSuggestion {
    mention_id: String,
    id: String,
    label: String,
    source: String,
}

#[derive(Debug, Clone, Deserialize)]
struct MqttPublishRequest {
    room_id: String,
    topic_suffix: String,
    payload_json: String,
}

#[derive(Debug, Clone, Serialize)]
struct MqttPublishResponse {
    topic: String,
    delivered: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct UpsertParticipantRequest {
    actor_type: String,
    actor_id: String,
    display_name: String,
    is_moderator: bool,
    in_call: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CreateInviteRequest {
    nickname: String,
    code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct UpdateMessageRequest {
    content: Option<String>,
    status: Option<MessageStatus>,
}

#[derive(Debug, Clone, Serialize)]
struct MqttAdapterDescriptor {
    broker_url: String,
    username: String,
    topic_prefix: String,
    broker_mode: String,
    connected: bool,
}

#[derive(Debug, Clone, Serialize)]
struct WebRtcPeerState {
    room_id: String,
    peer_id: String,
    signal_state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct UpsertPeerRequest {
    peer_id: String,
    signal_state: String,
}

#[derive(Debug, Clone, Deserialize)]
struct WebRtcSignalRequest {
    room_id: String,
    from: String,
    to: String,
    signal_type: String,
    payload_json: String,
}

#[derive(Debug, Clone, Serialize)]
struct NextcloudRoomInfo {
    token: String,
    display_name: String,
    conversation_type: String,
    unread_count: usize,
}

#[derive(Debug, Clone, Serialize)]
struct NextcloudParticipantInfo {
    actor_type: String,
    actor_id: String,
    display_name: String,
    in_call: bool,
}

fn looks_like_uuid(value: &str) -> bool {
    value.len() == 36
        && value
            .chars()
            .enumerate()
            .all(|(idx, ch)| {
                if matches!(idx, 8 | 13 | 18 | 23) {
                    ch == '-'
                } else {
                    ch.is_ascii_hexdigit()
                }
            })
}

fn direct_room_id_for_users(left: &str, right: &str) -> String {
    let mut ids = [left.to_string(), right.to_string()];
    ids.sort();
    format!("dm-{}-{}", ids[0], ids[1])
}

fn display_name_from_user_id(user_id: &str) -> String {
    if user_id == DEFAULT_ADMIN_USER_ID {
        return DEFAULT_ADMIN_DISPLAY_NAME.to_string();
    }
    user_id.to_string()
}

async fn ensure_ws_hub_room(state: &AppState, room_id: &str) {
    if state.ws_hub.read().await.contains_key(room_id) {
        return;
    }
    let (tx, _) = broadcast::channel(64);
    state.ws_hub.write().await.insert(room_id.to_string(), tx);
}

async fn ensure_direct_room(
    state: &AppState,
    current_user: &ForwardedUser,
    other_user_id: &str,
    other_display_name: &str,
) -> RoomModel {
    let room_id = direct_room_id_for_users(&current_user.user_id, other_user_id);
    let mut participant_names = [
        current_user.display_name().to_string(),
        other_display_name.to_string(),
    ];
    participant_names.sort();
    let room_name = format!("{} <-> {}", participant_names[0], participant_names[1]);

    {
        let mut participants = state.participants.write().await;
        participants.insert(
            room_id.clone(),
            vec![
                ParticipantModel {
                    room_id: room_id.clone(),
                    actor_type: "users".to_string(),
                    actor_id: current_user.user_id.clone(),
                    display_name: current_user.display_name().to_string(),
                    is_moderator: current_user.role_id == 0,
                    in_call: false,
                },
                ParticipantModel {
                    room_id: room_id.clone(),
                    actor_type: "users".to_string(),
                    actor_id: other_user_id.to_string(),
                    display_name: other_display_name.to_string(),
                    is_moderator: other_user_id == DEFAULT_ADMIN_USER_ID,
                    in_call: false,
                },
            ],
        );
    }

    let room_snapshot = {
        let mut rooms = state.rooms.write().await;
        if let Some(existing) = rooms.iter_mut().find(|room| room.id == room_id) {
            existing.name = room_name.clone();
            existing.clone()
        } else {
            let room = RoomModel {
                id: room_id.clone(),
                name: room_name,
                is_group: false,
                unread_count: 0,
                last_message: None,
            };
            rooms.push(room.clone());
            room
        }
    };

    state
        .messages
        .write()
        .await
        .entry(room_id.clone())
        .or_insert_with(Vec::new);
    state
        .invites
        .write()
        .await
        .entry(room_id.clone())
        .or_insert_with(Vec::new);
    ensure_ws_hub_room(state, &room_id).await;
    room_snapshot
}

async fn sync_room_display_name(state: &AppState, room_id: &str) {
    let participant_snapshot = state
        .participants
        .read()
        .await
        .get(room_id)
        .cloned()
        .unwrap_or_default();
    let mut rooms = state.rooms.write().await;
    let Some(room) = rooms.iter_mut().find(|room| room.id == room_id) else {
        return;
    };
    if room.is_group {
        return;
    }
    let mut names = participant_snapshot
        .into_iter()
        .filter(|participant| participant.actor_type == "users")
        .filter(|participant| looks_like_uuid(&participant.actor_id))
        .map(|participant| participant.display_name)
        .collect::<Vec<_>>();
    names.sort();
    names.dedup();
    room.name = match names.as_slice() {
        [] => "Direct chat".to_string(),
        [single] => format!("Direct chat with {}", single),
        [first, second, ..] => format!("{} <-> {}", first, second),
    };
}

async fn ensure_request_user_participant(
    state: &AppState,
    room_id: &str,
    headers: &HeaderMap,
) -> Option<ForwardedUser> {
    let user = forwarded_user_from_headers(headers)?;
    let mut participants = state.participants.write().await;
    let list = participants.entry(room_id.to_string()).or_default();
    list.retain(|item| item.actor_type != "users" || looks_like_uuid(&item.actor_id));
    if user.user_id != DEFAULT_ADMIN_USER_ID && list.iter().all(|item| item.actor_id != DEFAULT_ADMIN_USER_ID) {
        list.push(ParticipantModel {
            room_id: room_id.to_string(),
            actor_type: "users".to_string(),
            actor_id: DEFAULT_ADMIN_USER_ID.to_string(),
            display_name: DEFAULT_ADMIN_DISPLAY_NAME.to_string(),
            is_moderator: true,
            in_call: false,
        });
    }
    if list.iter().all(|item| item.actor_id != user.user_id) {
        list.push(ParticipantModel {
            room_id: room_id.to_string(),
            actor_type: "users".to_string(),
            actor_id: user.user_id.clone(),
            display_name: user.display_name().to_string(),
            is_moderator: user.role_id == 0,
            in_call: false,
        });
    }
    drop(participants);
    sync_room_display_name(state, room_id).await;
    Some(user)
}

fn fallback_user_from_payload(
    current_user_id: Option<&str>,
    current_display_name: Option<&str>,
    current_role_id: Option<i16>,
) -> Option<ForwardedUser> {
    let user_id = current_user_id?.trim();
    if user_id.is_empty() {
        return None;
    }
    Some(ForwardedUser {
        user_id: user_id.to_string(),
        username: current_display_name
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned),
        role_id: current_role_id.unwrap_or(100),
    })
}

async fn resolve_message_target(state: &AppState, room_id: &str, sender_user: Option<&ForwardedUser>) -> String {
    let sender_user_id = sender_user.map(|user| user.user_id.as_str());
    let participants = state
        .participants
        .read()
        .await
        .get(room_id)
        .cloned()
        .unwrap_or_default();
    participants
        .into_iter()
        .find(|participant| {
            participant.actor_type == "users"
                && looks_like_uuid(&participant.actor_id)
                && Some(participant.actor_id.as_str()) != sender_user_id
        })
        .map(|participant| participant.actor_id)
        .unwrap_or_else(|| room_id.to_string())
}

async fn resolve_notification_recipients(
    state: &AppState,
    room_id: &str,
    sender_user: Option<&ForwardedUser>,
    fallback_to: &str,
) -> Vec<String> {
    let sender_user_id = sender_user.map(|user| user.user_id.as_str());
    let mut recipients = state
        .participants
        .read()
        .await
        .get(room_id)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|participant| participant.actor_type == "users")
        .map(|participant| participant.actor_id)
        .filter(|actor_id| looks_like_uuid(actor_id))
        .filter(|actor_id| Some(actor_id.as_str()) != sender_user_id)
        .collect::<Vec<_>>();

    if recipients.is_empty()
        && looks_like_uuid(fallback_to)
        && Some(fallback_to) != sender_user_id
    {
        recipients.push(fallback_to.to_string());
    }

    recipients.sort();
    recipients.dedup();
    recipients
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rooms = Arc::new(RwLock::new(build_demo_room_models()));
    let mut messages = HashMap::new();
    let mut participants = HashMap::new();
    let mut invites = HashMap::new();
    let mut peers = HashMap::new();
    for room in build_demo_room_models() {
        let mut room_messages = Vec::new();
        if let Some(last) = room.last_message.clone() {
            room_messages.push(last);
        }
        messages.insert(room.id, room_messages);
    }
    for participant in build_demo_participants() {
        participants
            .entry(participant.room_id.clone())
            .or_insert_with(Vec::new)
            .push(participant);
    }
    for invite in build_demo_invites() {
        invites
            .entry(invite.room_id.clone())
            .or_insert_with(Vec::new)
            .push(invite);
    }
    peers.insert(
        "group-migration".to_string(),
        vec![WebRtcPeerState {
            room_id: "group-migration".to_string(),
            peer_id: "peer-a".to_string(),
            signal_state: "stable".to_string(),
        }],
    );
    let mut hubs = HashMap::new();
    for room in build_demo_room_models() {
        let (tx, _) = broadcast::channel(64);
        hubs.insert(room.id, tx);
    }
    let ws_hub = Arc::new(RwLock::new(hubs));
    let config = load_plugin_config();
    let mqtt_client = if config.enable_external_mqtt && !config.mqtt.broker_url.trim().is_empty() {
        match build_mqtt_client(&config, Arc::clone(&ws_hub)).await {
            Ok(client) => Some(client),
            Err(error) => {
                eprintln!("mqtt client disabled: {}", error);
                None
            }
        }
    } else {
        None
    };
    let state = AppState {
        rooms,
        messages: Arc::new(RwLock::new(messages)),
        participants: Arc::new(RwLock::new(participants)),
        invites: Arc::new(RwLock::new(invites)),
        signals: Arc::new(RwLock::new(HashMap::new())),
        peers: Arc::new(RwLock::new(peers)),
        ws_hub,
        mqtt_client,
    };
    let port = std::env::var("PORT").ok().and_then(|v| v.parse::<u16>().ok()).unwrap_or(39130);
    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/api/bootstrap", get(api_bootstrap))
        .route("/api/capabilities", get(api_capabilities))
        .route("/api/transport-policy", get(api_transport_policy))
        .route("/api/ws-handshake", get(api_ws_handshake))
        .route("/api/mqtt-handshake", get(api_mqtt_handshake))
        .route("/api/mqtt/adapter", get(api_mqtt_adapter))
        .route("/api/nextcloud-capabilities", get(api_nextcloud_capabilities))
        .route("/api/mqtt/publish", post(api_mqtt_publish))
        .route("/api/webrtc/signal", post(api_webrtc_signal))
        .route("/api/webrtc/signals/{room_id}", get(api_webrtc_signal_list))
        .route("/api/webrtc/peers/{room_id}", get(api_webrtc_peer_list).post(api_webrtc_peer_upsert))
        .route("/api/webrtc/peers/{room_id}/{peer_id}", delete(api_webrtc_peer_remove))
        .route("/api/rooms", get(api_rooms))
        .route("/api/rooms", post(api_create_room))
        .route("/api/rooms/direct", post(api_open_direct_room))
        .route("/api/rooms/{id}", delete(api_delete_room))
        .route("/api/rooms/{id}/history", get(api_room_history))
        .route("/api/rooms/{id}/participants", get(api_room_participants).post(api_upsert_participant))
        .route("/api/rooms/{id}/invites", get(api_room_invites).post(api_create_invite))
        .route("/api/rooms/{id}/invites/{invite_id}/accept", post(api_accept_invite))
        .route("/api/rooms/{id}/invites/{invite_id}/revoke", post(api_revoke_invite))
        .route("/api/users/search", get(api_user_search))
        .route("/api/invites", get(api_invites))
        .route("/api/message-flow", get(api_message_flow))
        .route("/api/messages/send", post(api_send_message))
        .route("/api/messages/{room_id}/{message_id}", post(api_update_message).delete(api_delete_message))
        .route("/api/messages/{room_id}/{message_id}/recall", post(api_recall_message))
        .route("/api/messages/{room_id}/{message_id}/read", post(api_read_message))
        .route("/ocs/v2.php/apps/spreed/api/v1/chat/{token}", get(api_nc_chat_history).post(api_nc_chat_send))
        .route("/ocs/v2.php/apps/spreed/api/v1/chat/{token}/{message_id}/context", get(api_nc_chat_context))
        .route("/ocs/v2.php/apps/spreed/api/v1/chat/{token}/mentions", get(api_nc_mentions))
        .route("/ocs/v2.php/apps/spreed/api/v1/chat/{token}/read", post(api_nc_mark_read).delete(api_nc_mark_unread))
        .route("/ocs/v2.php/apps/spreed/api/v4/room", get(api_nc_rooms))
        .route("/ocs/v2.php/apps/spreed/api/v4/room/{token}/participants", get(api_nc_participants))
        .route("/ocs/v2.php/cloud/capabilities", get(api_nc_cloud_capabilities))
        .route("/ws/{room_id}", get(ws_handler))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port))).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

async fn api_bootstrap() -> impl IntoResponse {
    let config = load_plugin_config();
    axum::Json(ChatPluginBootstrap::from_env(&config))
}

async fn api_capabilities() -> impl IntoResponse {
    let config = load_plugin_config();
    axum::Json(build_chat_protocol_capabilities(&config))
}

async fn api_transport_policy() -> impl IntoResponse {
    let config = load_plugin_config();
    axum::Json(resolve_transport_policy(&config))
}

async fn api_ws_handshake() -> impl IntoResponse {
    let config = load_plugin_config();
    axum::Json(build_ws_handshake(&config))
}

async fn api_mqtt_handshake() -> impl IntoResponse {
    let config = load_plugin_config();
    axum::Json(build_mqtt_handshake(&config))
}

async fn api_mqtt_adapter(State(state): State<AppState>) -> impl IntoResponse {
    let config = load_plugin_config();
    axum::Json(MqttAdapterDescriptor {
        broker_url: config.mqtt.broker_url,
        username: config.mqtt.username,
        topic_prefix: config.mqtt.topic_prefix,
        broker_mode: "external-mqtt".to_string(),
        connected: state.mqtt_client.is_some(),
    })
}

async fn api_nextcloud_capabilities() -> impl IntoResponse {
    let config = load_plugin_config();
    axum::Json(build_nextcloud_chat_capabilities(&config))
}

async fn api_nc_cloud_capabilities() -> impl IntoResponse {
    let config = load_plugin_config();
    axum::Json(serde_json::json!({
        "ocs": {
            "meta": { "status": "ok", "statuscode": 200 },
            "data": { "capabilities": build_cloud_capabilities(&config) }
        }
    }))
}

async fn api_mqtt_publish(
    State(state): State<AppState>,
    axum::Json(payload): axum::Json<MqttPublishRequest>,
) -> impl IntoResponse {
    let config = load_plugin_config();
    let handshake = build_mqtt_handshake(&config);
    let topic = format!("{}/{}", handshake.topic_prefix.trim_end_matches('/'), payload.topic_suffix.trim_start_matches('/'));
    if let Some(client) = state.mqtt_client.clone() {
        let _ = client.publish(&topic, QoS::AtLeastOnce, false, payload.payload_json.clone()).await;
    }
    if let Some(sender) = state.ws_hub.read().await.get(&payload.room_id).cloned() {
        let _ = sender.send(payload.payload_json.clone());
    }
    axum::Json(MqttPublishResponse { topic, delivered: true })
}

async fn api_webrtc_signal(
    State(state): State<AppState>,
    axum::Json(payload): axum::Json<WebRtcSignalRequest>,
) -> impl IntoResponse {
    let signal = build_webrtc_signal(
        &payload.room_id,
        &payload.from,
        &payload.to,
        &payload.signal_type,
        &payload.payload_json,
    );
    let signal_json = serde_json::to_value(&signal).unwrap_or_default();
    state
        .signals
        .write()
        .await
        .entry(payload.room_id.clone())
        .or_default()
        .push(signal_json.clone());
    if let Some(sender) = state.ws_hub.read().await.get(&payload.room_id).cloned() {
        let _ = sender.send(serde_json::to_string(&signal).unwrap_or_else(|_| "{}".to_string()));
    }
    axum::Json(signal_json)
}

async fn api_webrtc_signal_list(
    State(state): State<AppState>,
    Path(room_id): Path<String>,
) -> impl IntoResponse {
    let signals = state.signals.read().await.get(&room_id).cloned().unwrap_or_default();
    axum::Json(signals)
}

async fn api_webrtc_peer_list(
    State(state): State<AppState>,
    Path(room_id): Path<String>,
) -> impl IntoResponse {
    let peers = state.peers.read().await.get(&room_id).cloned().unwrap_or_default();
    axum::Json(peers)
}

async fn api_webrtc_peer_upsert(
    State(state): State<AppState>,
    Path(room_id): Path<String>,
    axum::Json(payload): axum::Json<UpsertPeerRequest>,
) -> impl IntoResponse {
    let mut peers = state.peers.write().await;
    let list = peers.entry(room_id.clone()).or_default();
    if let Some(existing) = list.iter_mut().find(|peer| peer.peer_id == payload.peer_id) {
        existing.signal_state = payload.signal_state;
    } else {
        list.push(WebRtcPeerState {
            room_id,
            peer_id: payload.peer_id,
            signal_state: payload.signal_state,
        });
    }
    axum::Json(list.clone())
}

async fn api_webrtc_peer_remove(
    State(state): State<AppState>,
    Path((room_id, peer_id)): Path<(String, String)>,
) -> impl IntoResponse {
    let mut peers = state.peers.write().await;
    let list = peers.entry(room_id).or_default();
    list.retain(|peer| peer.peer_id != peer_id);
    axum::Json(list.clone())
}

async fn api_user_search(Query(query): Query<UserSearchQuery>) -> impl IntoResponse {
    let keyword = query.keyword.to_lowercase();
    let users = vec![
        UserSearchInfo { user_id: "admin".to_string(), nickname: Some("Admin".to_string()), username: "admin".to_string() },
        UserSearchInfo { user_id: "user-a".to_string(), nickname: Some("Alice".to_string()), username: "alice".to_string() },
        UserSearchInfo { user_id: "user-b".to_string(), nickname: Some("Bob".to_string()), username: "bob".to_string() },
    ]
    .into_iter()
    .filter(|user| {
        user.user_id.contains(&keyword)
            || user.username.contains(&keyword)
            || user.nickname.as_deref().unwrap_or("").to_lowercase().contains(&keyword)
    })
    .collect::<Vec<_>>();
    axum::Json(users)
}

async fn api_invites() -> impl IntoResponse {
    axum::Json(vec![InviteInfo {
        id: "guest-1".to_string(),
        nickname: "Guest One".to_string(),
        code: "invite-demo".to_string(),
        is_revoked: false,
    }])
}

async fn api_rooms(State(state): State<AppState>) -> impl IntoResponse {
    let rooms = state.rooms.read().await.clone();
    axum::Json(rooms)
}

async fn api_open_direct_room(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(payload): axum::Json<DirectRoomRequest>,
) -> impl IntoResponse {
    let Some(current_user) = forwarded_user_from_headers(&headers).or_else(|| {
        fallback_user_from_payload(
            payload.current_user_id.as_deref(),
            payload.current_display_name.as_deref(),
            payload.current_role_id,
        )
    }) else {
        return axum::Json(serde_json::json!({ "error": "missing user context" }));
    };
    let target_display_name = if payload.display_name.trim().is_empty() {
        display_name_from_user_id(&payload.user_id)
    } else {
        payload.display_name.trim().to_string()
    };
    let room = ensure_direct_room(&state, &current_user, &payload.user_id, &target_display_name).await;
    axum::Json(serde_json::json!(room))
}

async fn api_room_participants(
    Path(id): Path<String>,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let _ = ensure_request_user_participant(&state, &id, &headers).await;
    let participants = state
        .participants
        .read()
        .await
        .get(&id)
        .cloned()
        .unwrap_or_default();
    axum::Json(participants)
}

async fn api_room_history(
    Path(id): Path<String>,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let _ = ensure_request_user_participant(&state, &id, &headers).await;
    let history = state.messages.read().await.get(&id).cloned().unwrap_or_default();
    axum::Json(history)
}

async fn api_upsert_participant(
    Path(id): Path<String>,
    State(state): State<AppState>,
    axum::Json(payload): axum::Json<UpsertParticipantRequest>,
) -> impl IntoResponse {
    let mut participants = state.participants.write().await;
    let list = participants.entry(id.clone()).or_default();
    if let Some(existing) = list.iter_mut().find(|item| item.actor_id == payload.actor_id) {
        existing.display_name = payload.display_name;
        existing.is_moderator = payload.is_moderator;
        existing.in_call = payload.in_call;
    } else {
        list.push(ParticipantModel {
            room_id: id,
            actor_type: payload.actor_type,
            actor_id: payload.actor_id,
            display_name: payload.display_name,
            is_moderator: payload.is_moderator,
            in_call: payload.in_call,
        });
    }
    axum::Json(list.clone())
}

async fn api_room_invites(
    Path(id): Path<String>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    let invites = state.invites.read().await.get(&id).cloned().unwrap_or_default();
    axum::Json(invites)
}

async fn api_create_invite(
    Path(id): Path<String>,
    State(state): State<AppState>,
    axum::Json(payload): axum::Json<CreateInviteRequest>,
) -> impl IntoResponse {
    let mut invites = state.invites.write().await;
    let list = invites.entry(id.clone()).or_default();
    let invite = InviteModel {
        room_id: id,
        invite_id: format!("invite-{}", chrono_like()),
        nickname: payload.nickname,
        code: payload.code,
        state: InviteState::Active,
    };
    list.push(invite.clone());
    axum::Json(invite)
}

async fn api_accept_invite(
    Path((room_id, invite_id)): Path<(String, String)>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    let mut invites = state.invites.write().await;
    if let Some(invite) = invites
        .entry(room_id)
        .or_default()
        .iter_mut()
        .find(|item| item.invite_id == invite_id)
    {
        invite.state = InviteState::Accepted;
        return axum::Json(serde_json::json!(invite));
    }
    axum::Json(serde_json::json!({ "error": "invite not found" }))
}

async fn api_revoke_invite(
    Path((room_id, invite_id)): Path<(String, String)>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    let mut invites = state.invites.write().await;
    if let Some(invite) = invites
        .entry(room_id)
        .or_default()
        .iter_mut()
        .find(|item| item.invite_id == invite_id)
    {
        invite.state = InviteState::Revoked;
        return axum::Json(serde_json::json!(invite));
    }
    axum::Json(serde_json::json!({ "error": "invite not found" }))
}

async fn api_nc_rooms(State(state): State<AppState>) -> impl IntoResponse {
    let rooms = state.rooms.read().await;
    let mapped = rooms
        .iter()
        .map(|room| NextcloudRoomInfo {
            token: room.id.clone(),
            display_name: room.name.clone(),
            conversation_type: if room.is_group { "group".to_string() } else { "one-to-one".to_string() },
            unread_count: room.unread_count,
        })
        .collect::<Vec<_>>();
    axum::Json(serde_json::json!({ "ocs": { "meta": { "status": "ok", "statuscode": 200 }, "data": mapped } }))
}

async fn api_nc_participants(
    Path(token): Path<String>,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let _ = ensure_request_user_participant(&state, &token, &headers).await;
    let participants = state
        .participants
        .read()
        .await
        .get(&token)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|row| NextcloudParticipantInfo {
            actor_type: row.actor_type,
            actor_id: row.actor_id,
            display_name: row.display_name,
            in_call: row.in_call,
        })
        .collect::<Vec<_>>();
    axum::Json(serde_json::json!({ "ocs": { "meta": { "status": "ok", "statuscode": 200 }, "data": participants } }))
}

async fn api_create_room(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(payload): axum::Json<CreateRoomRequest>,
) -> impl IntoResponse {
    let room_id = payload.id.clone();
    let mut rooms = state.rooms.write().await;
    if rooms.iter().all(|room| room.id != payload.id) {
        rooms.push(RoomModel {
            id: payload.id.clone(),
            name: payload.name,
            is_group: payload.is_group,
            unread_count: 0,
            last_message: None,
        });
        let (tx, _) = broadcast::channel(64);
        state.ws_hub.write().await.insert(payload.id.clone(), tx);
        state.messages.write().await.insert(payload.id.clone(), Vec::new());
    }
    let response = rooms.clone();
    drop(rooms);
    let _ = ensure_request_user_participant(&state, &room_id, &headers).await;
    axum::Json(response)
}

async fn api_delete_room(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let mut rooms = state.rooms.write().await;
    rooms.retain(|room| room.id != id);
    state.ws_hub.write().await.remove(&id);
    state.messages.write().await.remove(&id);
    axum::Json(DeleteRoomResponse { deleted: true, room_id: id })
}

async fn api_message_flow() -> impl IntoResponse {
    axum::Json(build_demo_message_flow())
}

async fn api_send_message(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(payload): axum::Json<SendTextRequest>,
) -> impl IntoResponse {
    let config = load_plugin_config();
    let transport = resolve_runtime_selection(&config);
    let room_id = payload.room_id.clone();
    let request_user = ensure_request_user_participant(&state, &room_id, &headers)
        .await
        .or_else(|| {
            fallback_user_from_payload(
                payload.current_user_id.as_deref(),
                payload.current_display_name.as_deref(),
                None,
            )
        });
    let sender_display_name = request_user
        .as_ref()
        .map(|user| user.display_name().to_string())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| {
            let fallback = payload
                .current_display_name
                .as_deref()
                .unwrap_or(&payload.from)
                .trim();
            if fallback.is_empty() {
                "guest".to_string()
            } else {
                fallback.to_string()
            }
        });
    let resolved_target = if payload.is_group {
        room_id.clone()
    } else {
        resolve_message_target(&state, &room_id, request_user.as_ref()).await
    };
    let fallback_recipient = resolved_target.clone();
    let message_id = format!("msg-{}", chrono_like());
    let message_timestamp = chrono_like() as i64;
    let message = WireMessage::Text {
        payload: WireTextPayload {
            id: message_id.clone(),
            from: sender_display_name.clone(),
            to: resolved_target,
            content: payload.content,
            is_group: payload.is_group,
            reply_to: None,
            timestamp: message_timestamp,
        },
    };
    let json = serde_json::to_string(&message).unwrap_or_else(|_| "{}".to_string());
    if matches!(transport.backend, ChatRuntimeBackend::WebSocket)
        && let Some(sender) = state.ws_hub.read().await.get(&room_id).cloned()
    {
        let _ = sender.send(json.clone());
    }
    let transport_label = match payload.is_group {
        true if transport.enable_p2p => format!("{}+p2p", match transport.backend { ChatRuntimeBackend::WebSocket => "ws", ChatRuntimeBackend::MqttExternal => "mq" }),
        true | false => match transport.backend {
            ChatRuntimeBackend::WebSocket => "ws".to_string(),
            ChatRuntimeBackend::MqttExternal => "mqtt-external".to_string(),
        },
    };
    let notification_recipients =
        resolve_notification_recipients(&state, &room_id, request_user.as_ref(), &fallback_recipient)
            .await;
    let mut rooms = state.rooms.write().await;
    let mut messages = state.messages.write().await;
    let mut room_snapshot = None;
    let mut stored_snapshot = None;
    if let Some(room) = rooms.iter_mut().find(|room| room.id == room_id) {
        let stored = ChatMessageModel {
            id: message_id,
            from: match &message { WireMessage::Text { payload } => payload.from.clone(), _ => String::new() },
            to: match &message { WireMessage::Text { payload } => payload.to.clone(), _ => String::new() },
            content: match &message { WireMessage::Text { payload } => payload.content.clone(), _ => String::new() },
            is_group: payload.is_group,
            timestamp: message_timestamp,
            transport: transport_label.clone(),
            status: MessageStatus::Delivered,
            edited: false,
            deleted: false,
        };
        room.last_message = Some(stored.clone());
        room.unread_count = room.unread_count.saturating_add(1);
        messages.entry(room.id.clone()).or_default().push(stored);
        room_snapshot = Some(room.clone());
        stored_snapshot = room.last_message.clone();
    }
    drop(messages);
    drop(rooms);

    if let (Some(room), Some(message)) = (room_snapshot.as_ref(), stored_snapshot.as_ref())
        && !notification_recipients.is_empty()
        && let Err(error) = send_chat_notification(
            room,
            message,
            &notification_recipients,
            request_user.as_ref(),
        )
        .await
    {
        eprintln!("chat notification skipped: {}", error);
    }
    axum::Json(serde_json::json!({
        "status": MessageStatus::Delivered,
        "transport": transport_label,
        "wire": serde_json::from_str::<serde_json::Value>(&json).unwrap_or_default(),
    }))
}

async fn api_update_message(
    Path((room_id, message_id)): Path<(String, String)>,
    State(state): State<AppState>,
    axum::Json(payload): axum::Json<UpdateMessageRequest>,
) -> impl IntoResponse {
    let mut messages = state.messages.write().await;
    if let Some(message) = messages
        .entry(room_id)
        .or_default()
        .iter_mut()
        .find(|item| item.id == message_id)
    {
        if let Some(content) = payload.content {
            message.content = content;
            message.edited = true;
        }
        if let Some(status) = payload.status {
            message.status = status;
        }
        return axum::Json(serde_json::json!(message));
    }
    axum::Json(serde_json::json!({ "error": "message not found" }))
}

async fn api_delete_message(
    Path((room_id, message_id)): Path<(String, String)>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    let mut messages = state.messages.write().await;
    if let Some(message) = messages
        .entry(room_id)
        .or_default()
        .iter_mut()
        .find(|item| item.id == message_id)
    {
        message.deleted = true;
        message.content = "Message deleted".to_string();
        return axum::Json(serde_json::json!(message));
    }
    axum::Json(serde_json::json!({ "error": "message not found" }))
}

async fn api_recall_message(
    Path((room_id, message_id)): Path<(String, String)>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    let mut messages = state.messages.write().await;
    if let Some(message) = messages
        .entry(room_id)
        .or_default()
        .iter_mut()
        .find(|item| item.id == message_id)
    {
        message.status = MessageStatus::Recalled;
        return axum::Json(serde_json::json!(message));
    }
    axum::Json(serde_json::json!({ "error": "message not found" }))
}

async fn api_read_message(
    Path((room_id, message_id)): Path<(String, String)>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    let mut messages = state.messages.write().await;
    if let Some(message) = messages
        .entry(room_id.clone())
        .or_default()
        .iter_mut()
        .find(|item| item.id == message_id)
    {
        message.status = MessageStatus::Read;
        let mut rooms = state.rooms.write().await;
        if let Some(room) = rooms.iter_mut().find(|item| item.id == room_id) {
            room.unread_count = room.unread_count.saturating_sub(1);
        }
        return axum::Json(serde_json::json!(message));
    }
    axum::Json(serde_json::json!({ "error": "message not found" }))
}

async fn ws_handler(
    Path(room_id): Path<String>,
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_ws(socket, state, room_id))
}

async fn handle_ws(socket: WebSocket, state: AppState, room_id: String) {
    let (mut sender, mut receiver) = socket.split();
    let mut rx = if let Some(hub) = state.ws_hub.read().await.get(&room_id).cloned() {
        hub.subscribe()
    } else {
        let (tx, rx_seed) = broadcast::channel(64);
        state.ws_hub.write().await.insert(room_id.clone(), tx);
        rx_seed
    };

    let send_task = tokio::spawn(async move {
        while let Ok(message) = rx.recv().await {
            if sender.send(Message::Text(message.into())).await.is_err() {
                break;
            }
        }
    });

    let recv_task = tokio::spawn(async move {
        while let Some(Ok(message)) = receiver.next().await {
            match message {
                Message::Text(text) => {
                    if let Some(sender) = state.ws_hub.read().await.get(&room_id).cloned() {
                        let _ = sender.send(text.to_string());
                    }
                }
                | Message::Binary(_)
                | Message::Ping(_)
                | Message::Pong(_) => {}
                Message::Close(_) => break,
            }
        }
    });

    let _ = tokio::join!(send_task, recv_task);
}

async fn api_nc_chat_history(
    Path(token): Path<String>,
    State(state): State<AppState>,
    Query(query): Query<ChatHistoryQuery>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let _ = ensure_request_user_participant(&state, &token, &headers).await;
    let messages = state.messages.read().await;
    let mut list = messages.get(&token).cloned().unwrap_or_default();
    let limit = query.limit.unwrap_or(100);
    if list.len() > limit {
        list = list[list.len().saturating_sub(limit)..].to_vec();
    }
    let data = serde_json::json!(list);
    axum::Json(serde_json::json!({ "ocs": { "meta": { "status": "ok", "statuscode": 200 }, "data": data } }))
}

async fn api_nc_chat_context(
    Path((token, message_id)): Path<(String, String)>,
    State(state): State<AppState>,
    Query(query): Query<ChatHistoryQuery>,
) -> impl IntoResponse {
    let messages = state.messages.read().await;
    let mut list = messages.get(&token).cloned().unwrap_or_default();
    if let Some(index) = list.iter().position(|msg| msg.id == message_id) {
        let limit = query.limit.unwrap_or(50);
        let start = index.saturating_sub(limit);
        let end = (index + limit + 1).min(list.len());
        list = list[start..end].to_vec();
    }
    axum::Json(serde_json::json!({ "ocs": { "meta": { "status": "ok", "statuscode": 200 }, "data": list } }))
}

async fn api_nc_chat_send(
    Path(token): Path<String>,
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(payload): axum::Json<serde_json::Value>,
) -> impl IntoResponse {
    let message = payload.get("message").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let actor = payload.get("actorDisplayName").and_then(|v| v.as_str()).unwrap_or("guest").to_string();
    let wire = SendTextRequest {
        room_id: token,
        from: actor,
        to: "room".to_string(),
        content: message,
        is_group: true,
        current_user_id: None,
        current_display_name: None,
    };
    api_send_message(State(state), headers, axum::Json(wire)).await
}

async fn api_nc_mentions(Query(query): Query<UserSearchQuery>) -> impl IntoResponse {
    let keyword = query.keyword.to_lowercase();
    let suggestions = vec![
        MentionSuggestion { mention_id: "admin".to_string(), id: "admin".to_string(), label: "Administrator".to_string(), source: "users".to_string() },
        MentionSuggestion { mention_id: "user-a".to_string(), id: "user-a".to_string(), label: "Alice".to_string(), source: "users".to_string() },
        MentionSuggestion { mention_id: "user-b".to_string(), id: "user-b".to_string(), label: "Bob".to_string(), source: "users".to_string() },
    ]
    .into_iter()
    .filter(|item| item.label.to_lowercase().contains(&keyword) || item.id.contains(&keyword))
    .collect::<Vec<_>>();
    axum::Json(serde_json::json!({ "ocs": { "meta": { "status": "ok", "statuscode": 200 }, "data": suggestions } }))
}

async fn api_nc_mark_read(
    Path(token): Path<String>,
    State(state): State<AppState>,
    axum::Json(payload): axum::Json<MarkReadRequest>,
) -> impl IntoResponse {
    let mut rooms = state.rooms.write().await;
    if let Some(room) = rooms.iter_mut().find(|room| room.id == token) {
        room.unread_count = 0;
        return axum::Json(serde_json::json!({
            "ocs": { "meta": { "status": "ok", "statuscode": 200 }, "data": { "lastReadMessage": payload.last_read_message } }
        }));
    }
    axum::Json(serde_json::json!({ "ocs": { "meta": { "status": "failure", "statuscode": 404 }, "data": {} } }))
}

async fn api_nc_mark_unread(
    Path(token): Path<String>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    let mut rooms = state.rooms.write().await;
    if let Some(room) = rooms.iter_mut().find(|room| room.id == token) {
        room.unread_count = 1;
        return axum::Json(serde_json::json!({ "ocs": { "meta": { "status": "ok", "statuscode": 200 }, "data": {} } }));
    }
    axum::Json(serde_json::json!({ "ocs": { "meta": { "status": "failure", "statuscode": 404 }, "data": {} } }))
}

fn chrono_like() -> u128 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

async fn build_mqtt_client(
    config: &fileuni_chat::chat_config::ChatPluginConfig,
    ws_hub: Arc<RwLock<HashMap<String, broadcast::Sender<String>>>>,
) -> Result<AsyncClient, String> {
    let broker = config.mqtt.broker_url.trim();
    let (scheme, broker) = if let Some(rest) = broker.strip_prefix("mqtt://") {
        ("mqtt", rest)
    } else if let Some(rest) = broker.strip_prefix("tcp://") {
        ("mqtt", rest)
    } else if let Some(rest) = broker.strip_prefix("mqtts://") {
        ("mqtts", rest)
    } else if let Some(rest) = broker.strip_prefix("ssl://") {
        ("mqtts", rest)
    } else {
        ("mqtt", broker)
    };
    let mut parts = broker.split(':');
    let host = parts.next().unwrap_or("127.0.0.1");
    let port = parts
        .next()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(if scheme == "mqtts" { 8883 } else { 1883 });
    let mut options = MqttOptions::new("fileuni-chat-dev-server", host, port);
    if scheme == "mqtts" {
        options.set_transport(Transport::tls_with_default_config());
    }
    if !config.mqtt.username.is_empty() {
        options.set_credentials(config.mqtt.username.clone(), config.mqtt.password.clone());
    }
    let (client, mut eventloop) = AsyncClient::new(options, 10);
    client
        .subscribe(format!("{}/#", config.mqtt.topic_prefix.trim_end_matches('/')), QoS::AtLeastOnce)
        .await
        .map_err(|e| format!("failed to subscribe mqtt topic prefix: {}", e))?;
    let topic_prefix = config.mqtt.topic_prefix.trim_end_matches('/').to_string();
    tokio::spawn(async move {
        loop {
            match eventloop.poll().await {
                Ok(Event::Incoming(Incoming::Publish(packet))) => {
                    if let Some(room_suffix) = packet.topic.strip_prefix(&(topic_prefix.clone() + "/room/")) {
                        let room_id = room_suffix.split('/').next().unwrap_or("");
                        if let Some(sender) = ws_hub.read().await.get(room_id).cloned() {
                            let payload = String::from_utf8_lossy(&packet.payload).to_string();
                            let _ = sender.send(payload);
                        }
                    }
                }
                Ok(_) => {}
                Err(error) => {
                    eprintln!("mqtt event loop stopped: {}", error);
                    break;
                }
            }
        }
    });
    Ok(client)
}
