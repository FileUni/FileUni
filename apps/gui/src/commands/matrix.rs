use crate::matrix::{MatrixClient, SyncManager, client::{MatrixSession, GetMessagesResult}};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
use tokio::sync::Mutex;

pub struct MatrixState {
    pub client: Arc<Mutex<Option<MatrixClient>>>,
    pub sync_manager: Arc<Mutex<Option<SyncManager>>>,
}

impl MatrixState {
    pub fn new() -> Self {
        Self {
            client: Arc::new(Mutex::new(None)),
            sync_manager: Arc::new(Mutex::new(None)),
        }
    }
}

#[tauri::command]
pub async fn matrix_login(
    homeserver_url: String,
    username: String,
    password: String,
    app_handle: AppHandle,
    state: State<'_, MatrixState>,
) -> Result<MatrixSession, String> {
    let client = MatrixClient::login(&homeserver_url, &username, &password).await?;
    let session = client.session().clone();
    let sdk_client = client.inner_clone();
    let last_messages = client.last_messages().clone();
    let sync_mgr = SyncManager::new(sdk_client, app_handle, last_messages);
    sync_mgr.start();
    *state.client.lock().await = Some(client);
    *state.sync_manager.lock().await = Some(sync_mgr);
    Ok(session)
}

#[tauri::command]
pub async fn matrix_logout(state: State<'_, MatrixState>) -> Result<(), String> {
    if let Some(sync_mgr) = state.sync_manager.lock().await.as_ref() {
        sync_mgr.stop();
    }
    if let Some(client) = state.client.lock().await.as_ref() {
        client.logout().await?;
    }
    *state.client.lock().await = None;
    *state.sync_manager.lock().await = None;
    Ok(())
}

#[tauri::command]
pub async fn matrix_send_message(
    room_id: String,
    text: String,
    reply_to: Option<String>,
    state: State<'_, MatrixState>,
) -> Result<String, String> {
    let guard = state.client.lock().await;
    let client = guard.as_ref().ok_or_else(|| "Not logged in".to_string())?;
    client.send_message(&room_id, &text, reply_to.as_deref()).await
}

#[tauri::command]
pub async fn matrix_get_rooms(
    state: State<'_, MatrixState>,
) -> Result<Vec<crate::matrix::client::MatrixRoomSummary>, String> {
    let guard = state.client.lock().await;
    let client = guard.as_ref().ok_or_else(|| "Not logged in".to_string())?;
    Ok(client.get_rooms_summary())
}

#[tauri::command]
pub async fn matrix_get_session(
    state: State<'_, MatrixState>,
) -> Result<Option<MatrixSession>, String> {
    let guard = state.client.lock().await;
    Ok(guard.as_ref().map(|c| c.session().clone()))
}

#[tauri::command]
pub async fn matrix_send_media(
    room_id: String,
    file_path: Option<String>,
    data: Option<Vec<u8>>,
    filename: String,
    mime_type: String,
    app_handle: tauri::AppHandle,
    state: State<'_, MatrixState>,
) -> Result<String, String> {
    let guard = state.client.lock().await;
    let client = guard.as_ref().ok_or_else(|| "Not logged in".to_string())?;
    let bytes = if let Some(path) = file_path {
        let p = std::path::Path::new(&path);
        if p.exists() {
            tokio::fs::read(p).await.map_err(|e| format!("Failed to read file: {}", e))?
        } else {
            let resource = app_handle.path().resource_dir().map_err(|e| e.to_string())?;
            let resolved = resource.join(&path);
            tokio::fs::read(&resolved).await.map_err(|e| format!("Failed to read file: {}", e))?
        }
    } else if let Some(buf) = data {
        buf
    } else {
        return Err("No file path or data provided".to_string());
    };
    client.send_media(&room_id, bytes, filename, mime_type).await
}

#[tauri::command]
pub async fn matrix_get_messages(
    room_id: String,
    limit: Option<u64>,
    from: Option<String>,
    state: State<'_, MatrixState>,
) -> Result<GetMessagesResult, String> {
    let guard = state.client.lock().await;
    let client = guard.as_ref().ok_or_else(|| "Not logged in".to_string())?;
    client.get_room_messages(&room_id, limit.unwrap_or(50), from.as_deref()).await
}

#[tauri::command]
pub async fn matrix_mark_read(
    room_id: String,
    event_id: String,
    state: State<'_, MatrixState>,
) -> Result<(), String> {
    let guard = state.client.lock().await;
    let client = guard.as_ref().ok_or_else(|| "Not logged in".to_string())?;
    client.mark_as_read(&room_id, &event_id).await
}

#[tauri::command]
pub async fn matrix_stop_sync(state: State<'_, MatrixState>) -> Result<(), String> {
    if let Some(sync_mgr) = state.sync_manager.lock().await.as_ref() {
        sync_mgr.stop();
    }
    Ok(())
}

#[tauri::command]
pub async fn matrix_set_typing(
    room_id: String,
    typing: bool,
    state: State<'_, MatrixState>,
) -> Result<(), String> {
    let guard = state.client.lock().await;
    let client = guard.as_ref().ok_or_else(|| "Not logged in".to_string())?;
    client.set_typing(&room_id, typing).await
}

#[tauri::command]
pub async fn matrix_generate_thumbnail(data: Vec<u8>, max_width: u32, max_height: u32) -> Result<Vec<u8>, String> {
    let img = image::load_from_memory(&data).map_err(|e| format!("Failed to decode image: {e}"))?;
    let thumb = img.thumbnail(max_width, max_height);
    let mut buf = Vec::new();
    thumb.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Jpeg)
        .map_err(|e| format!("Failed to encode thumbnail: {e}"))?;
    Ok(buf)
}
