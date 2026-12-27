use crate::server_core::{ServerCore, ServerHandle, ServerStatus};
use crate::{Result, YhCoreError};
use std::sync::Arc;
use sysinfo::System;
use tokio::sync::RwLock;

pub struct ServerRuntime {

    handle: Arc<RwLock<Option<Arc<ServerHandle>>>>,

    config_path: Arc<RwLock<Option<Arc<str>>>>,

    pid_file_path: Arc<RwLock<Option<std::path::PathBuf>>>,
}
impl ServerRuntime {

    pub fn new() -> Self {
        Self {
            handle: Arc::new(RwLock::new(None)),
            config_path: Arc::new(RwLock::new(None)),
            pid_file_path: Arc::new(RwLock::new(None)),
        }
    }

    pub async fn status(&self) -> ServerStatus {
        if let Some(h) = self.handle.read().await.as_ref() {
            h.status().await
        } else {
            ServerStatus::Stopped
        }
    }

    pub async fn check_running(&self) -> bool {

        if let Some(pid_path) = self.pid_file_path.read().await.as_ref()
            && let Ok(content) = tokio::fs::read_to_string(pid_path).await
            && let Ok(pid) = content.trim().parse::<u32>()
        {

            let mut system = System::new_all();
            system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
            if system.process(sysinfo::Pid::from_u32(pid)).is_some() {
                return true;
            }
        }

        if let Some(config_path) = self.config_path.read().await.as_ref() {
            match Self::get_server_config(config_path.as_ref()).await {
                Ok((ip, port)) => {
                    let Ok(addr) = yh_config_infra::utils::socket_addr_from_ip_port(&ip, port)
                    else {
                        return false;
                    };
                    if let Ok(listener) = tokio::net::TcpListener::bind(addr).await {

                        drop(listener);
                        return false;
                    }

                    return true;
                }
                Err(err) => {
                    yh_console_log::yhlog(
                        "warn",
                        &format!(
                            "Unable to read server bind config from '{}': {}",
                            config_path, err
                        ),
                    );
                }
            }
        }
        false
    }

    async fn get_server_config(_config_path: &str) -> Result<(String, u16)> {
        let config_manager = yh_config_aggregator::get_core_config_manager().ok_or_else(|| {
            YhCoreError::Server("Core config manager not initialized".to_string())
        })?;
        crate::init::get_server_config(&config_manager)
            .await
            .map_err(YhCoreError::Server)
    }

    pub async fn start(&self, config_path: &str) -> Result<()> {
        let current_status = self.status().await;
        if current_status != ServerStatus::Stopped {
            return Err(YhCoreError::Server("Server is not stopped".to_string()));
        }

        let config_path_obj = std::path::Path::new(config_path);
        let pid_dir = if let Some(parent) = config_path_obj.parent() {
            parent
        } else {
            std::path::Path::new(".")
        };
        let pid_path = pid_dir.join("fileuni.pid");
        *self.pid_file_path.write().await = Some(pid_path);

        let server_core = ServerCore::new(config_path);
        let handle = server_core.handle();
        *self.config_path.write().await = Some(Arc::clone(&handle.config_path));

        match server_core.start().await {
            Ok(_) => {
                *self.handle.write().await = Some(handle);
                Ok(())
            }
            Err(e) => Err(YhCoreError::Server(e.to_string())),
        }
    }

    pub async fn stop(&self) -> Result<()> {
        let current_status = self.status().await;
        if current_status != ServerStatus::Running && current_status != ServerStatus::Starting {
            return Err(YhCoreError::Server("Server is not running".to_string()));
        }

        if let Some(h) = self.handle.write().await.take() {
            h.stop().await;
        }

        if let Some(pid_path) = self.pid_file_path.read().await.as_ref() {
            let _ = tokio::fs::remove_file(pid_path).await;
        }
        Ok(())
    }
}
impl Default for ServerRuntime {
    fn default() -> Self {
        Self::new()
    }
}
impl std::fmt::Display for ServerStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ServerStatus::Stopped => write!(f, "Stopped"),
            ServerStatus::Starting => write!(f, "Starting"),
            ServerStatus::Running => write!(f, "Running"),
            ServerStatus::Stopping => write!(f, "Stopping"),
        }
    }
}
