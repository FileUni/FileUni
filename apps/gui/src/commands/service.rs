use crate::state::AppState;
use fileuni_lib::{
    ManagedServiceCommandOptions, ServiceAction, ServiceInstallLevel,
    execute_managed_service_command, start_server_with_timeout,
};
use tauri::State;

#[derive(serde::Serialize)]
pub struct ServiceStatusResponse {
    pub status: String,
    pub is_running: bool,
}

#[tauri::command]
pub async fn get_service_status(
    state: State<'_, AppState>,
) -> Result<ServiceStatusResponse, String> {
    let handle = state.server_handle.lock().await;
    let is_running = match handle.as_ref() {
        Some(h) => h.is_running().await,
        None => false,
    };
    let status = if is_running { "Running" } else { "Stopped" };

    Ok(ServiceStatusResponse {
        status: status.to_string(),
        is_running,
    })
}

#[tauri::command]
pub async fn start_service(state: State<'_, AppState>) -> Result<String, String> {
    let mut handle_guard = state.server_handle.lock().await;
    let mut server_guard = state.server.lock().await;
    if handle_guard.is_some() {
        return Err("Service is already running".to_string());
    }
    let context = state.selected_service_runtime_context().await?;
    let (server, handle) =
        start_server_with_timeout(&context.config_path, tokio::time::Duration::from_secs(30))
            .await?;
    *server_guard = Some(server);
    *handle_guard = Some(handle);
    Ok("Service started successfully".to_string())
}

#[tauri::command]
pub async fn stop_service(state: State<'_, AppState>) -> Result<String, String> {
    let mut handle_guard = state.server_handle.lock().await;
    let mut server_guard = state.server.lock().await;
    if let Some(handle) = handle_guard.take() {
        handle.stop().await;
    }
    *server_guard = None;
    Ok("Service stopped successfully".to_string())
}

#[tauri::command]
pub async fn install_service(
    level: String,
    autostart: bool,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let service_level = ServiceInstallLevel::parse(&level).map_err(|e| e.to_string())?;
    let runtime_dir = state.selected_runtime_dir().await?;
    execute_managed_service_command(ManagedServiceCommandOptions {
        action: ServiceAction::Install,
        runtime_dir: Some(runtime_dir.as_str()),
        service_label: None,
        service_user: None,
        service_level,
        service_autostart: autostart,
        service_working_dir: None,
    })
    .await
}

#[tauri::command]
pub async fn uninstall_service(state: State<'_, AppState>) -> Result<String, String> {
    let _ = state.selected_runtime_dir().await?;
    execute_managed_service_command(ManagedServiceCommandOptions {
        action: ServiceAction::Uninstall,
        runtime_dir: None,
        service_label: None,
        service_user: None,
        service_level: ServiceInstallLevel::System,
        service_autostart: true,
        service_working_dir: None,
    })
    .await
}
