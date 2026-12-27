use fileuni_lib::{
    RuntimeAction, RuntimeContext, ServerCore, ServerHandle, preflight_runtime_action,
};
use std::sync::Arc;
use tokio::sync::Mutex;

pub struct AppState {

    pub server: Arc<Mutex<Option<Arc<ServerCore>>>>,

    pub server_handle: Arc<Mutex<Option<Arc<ServerHandle>>>>,

    pub temp_access_enabled: Arc<Mutex<bool>>,
    pub runtime_dir: Arc<Mutex<Option<String>>>,
}
impl AppState {
    pub fn new() -> Self {
        Self {
            server: Arc::new(Mutex::new(None)),
            server_handle: Arc::new(Mutex::new(None)),
            temp_access_enabled: Arc::new(Mutex::new(false)),
            runtime_dir: Arc::new(Mutex::new(None)),
        }
    }

    pub async fn selected_runtime_dir(&self) -> Result<String, String> {
        self.runtime_dir
            .lock()
            .await
            .clone()
            .ok_or_else(|| "Runtime directory is not set. Please select it first.".to_string())
    }

    pub async fn selected_ready_runtime_context(&self) -> Result<RuntimeContext, String> {
        let runtime_dir = self.selected_runtime_dir().await?;
        let preflight =
            preflight_runtime_action(RuntimeAction::ConfigAccess, Some(&runtime_dir)).await?;
        Ok(preflight.context)
    }

    pub async fn selected_service_runtime_context(&self) -> Result<RuntimeContext, String> {
        let runtime_dir = self.selected_runtime_dir().await?;
        let preflight =
            preflight_runtime_action(RuntimeAction::ServiceStart, Some(&runtime_dir)).await?;
        if preflight.requires_initialization {
            return Err(
                "Runtime initialization is incomplete. Start the service once to create the configuration before installing or starting it."
                    .to_string(),
            );
        }
        Ok(preflight.context)
    }
}
