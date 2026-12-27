use crate::state::AppState;
use chrono::Utc;
use fileuni_lib::{
    DEFAULT_WEB_UI_URL, LatestReleaseInfo, LogEntry, LogLevel, OSInfo, ReleaseArtifactKind,
    TEMP_ACCESS_WEB_UI_URL, TempAccessStatus, check_latest_release as shared_check_latest_release,
    create_temp_access_url as build_temp_access_url, get_os_info as shared_get_os_info,
    get_temp_access_status as shared_get_temp_access_status,
};
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
pub fn get_app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}


#[tauri::command]
pub fn get_android_version_code(app: AppHandle) -> Option<u32> {
    app.config().bundle.android.version_code
}

#[tauri::command]
pub fn get_os_info() -> OSInfo {
    shared_get_os_info()
}

#[tauri::command]
pub async fn open_web_ui(app: AppHandle) -> Result<(), String> {
    app.opener()
        .open_url(DEFAULT_WEB_UI_URL, None::<String>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn open_external_url(app: AppHandle, url: String) -> Result<(), String> {
    app.opener()
        .open_url(url, None::<String>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn check_latest_release(app: AppHandle) -> Result<LatestReleaseInfo, String> {
    shared_check_latest_release(
        &app.package_info().version.to_string(),
        ReleaseArtifactKind::Gui,
    )
    .await
}


#[tauri::command]
pub async fn get_temp_access_status(
    state: State<'_, AppState>,
) -> Result<TempAccessStatus, String> {
    let enabled = *state.temp_access_enabled.lock().await;
    Ok(shared_get_temp_access_status(enabled))
}

#[tauri::command]
pub async fn enable_temp_access(state: State<'_, AppState>) -> Result<String, String> {
    let mut enabled = state.temp_access_enabled.lock().await;
    *enabled = true;
    yh_console_log::yhlog(
        "warn",
        "Temporary access ENABLED - Config editor is now accessible to all devices",
    );
    Ok(format!(
        "Temporary access enabled. Config editor is now accessible at {}",
        TEMP_ACCESS_WEB_UI_URL
    ))
}

#[tauri::command]
pub async fn disable_temp_access(state: State<'_, AppState>) -> Result<String, String> {
    let mut enabled = state.temp_access_enabled.lock().await;
    *enabled = false;
    yh_console_log::yhlog(
        "info",
        "Temporary access DISABLED - Config editor is no longer accessible",
    );
    Ok("Temporary access disabled".to_string())
}

#[tauri::command]
pub async fn create_temp_access_url(state: State<'_, AppState>) -> Result<String, String> {
    let enabled = *state.temp_access_enabled.lock().await;
    build_temp_access_url(enabled)
}

#[tauri::command]
pub async fn subscribe_logs(app: AppHandle) -> Result<(), String> {
    yh_console_log::init_log_broadcast(1000).await;
    let mut receiver = yh_console_log::subscribe_logs()
        .await
        .ok_or("Failed to subscribe to logs")?;

    tokio::spawn(async move {
        let flush_window = Duration::from_millis(200);
        let max_batch_size = 64usize;
        let mut pending: Vec<LogEntry> = Vec::with_capacity(max_batch_size);

        let flush_pending = |pending: &mut Vec<LogEntry>| {
            if pending.is_empty() {
                return;
            }
            let batch = std::mem::take(pending);
            let _ = app.emit("log-update", batch);
        };

        loop {
            match tokio::time::timeout(flush_window, receiver.recv()).await {
                Ok(Ok((level, message))) => {
                    pending.push(LogEntry {
                        id: uuid::Uuid::now_v7().to_string(),
                        timestamp: Utc::now(),
                        level: match &*level {
                            "error" => LogLevel::Error,
                            "warn" => LogLevel::Warn,
                            "debug" => LogLevel::Debug,
                            "trace" => LogLevel::Trace,
                            _ => LogLevel::Info,
                        },
                        message: message.to_string(),
                        source: Some("backend".to_string()),
                    });

                    if pending.len() >= max_batch_size {
                        flush_pending(&mut pending);
                    }
                }
                Ok(Err(_)) => {
                    flush_pending(&mut pending);
                    break;
                }
                Err(_) => flush_pending(&mut pending),
            }
        }
    });
    Ok(())
}
