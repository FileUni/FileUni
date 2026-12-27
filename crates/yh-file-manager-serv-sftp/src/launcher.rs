use crate::{SftpError, start_server};
use sea_orm::DatabaseConnection;
use std::sync::Arc;
use yh_filemanager_vfs_storage_hub::VfsStorageHub;

pub async fn launch_sftp_service(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
    config_path: String,
) -> Result<Option<tokio::task::JoinHandle<()>>, SftpError> {
    let config_manager = crate::config::get_sftp_config_manager()
        .ok_or_else(|| SftpError::Internal("SFTP config manager not initialized".to_string()))?;
    if let Err(e) = config_manager.validate().await {
        yh_console_log::yhlog(
            "error",
            &format!("SFTP configuration validation failed: {}", e),
        );
        return Err(SftpError::InvalidParameter(e));
    }
    let config_arc = config_manager.get_config_arc();
    let sftp_config = {
        let read = config_arc.read().await;
        read.file_manager_sftp.to_owned()
    };
    if !sftp_config.is_enabled() {
        yh_console_log::yhlog("info", "SFTP service is disabled in configuration");
        return Ok(None);
    }
    yh_console_log::yhlog("info", "Starting SFTP server...");
    let handle = tokio::spawn(async move {
        if let Err(e) = start_server(
            sftp_config,
            db,
            storage_hub,
            journal_logger,
            sentinel,
            config_path,
        )
        .await
        {
            yh_console_log::yhlog("error", &format!("SFTP server failed: {}", e));
        }
    });
    Ok(Some(handle))
}
pub async fn launch(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
    config_path: String,
) {
    if let Err(e) =
        launch_sftp_service(db, storage_hub, journal_logger, sentinel, config_path).await
    {
        yh_console_log::yhlog("error", &format!("Failed to launch SFTP service: {}", e));
    }
}
