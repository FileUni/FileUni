use crate::config::SftpConfig;
use crate::error::SftpError;
use crate::server::Server;
use sea_orm::DatabaseConnection;
use std::sync::Arc;
use yh_filemanager_vfs_storage_hub::VfsStorageHub;

pub async fn start_server(
    config: SftpConfig,
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
    config_path: String,
) -> Result<Arc<Server>, SftpError> {
    yh_console_log::yhlog("info", "Starting SFTP server");
    let server = Server::new(
        config,
        db,
        storage_hub,
        journal_logger,
        sentinel,
        config_path,
    );
    let server = Arc::new(server);

    server.start().await?;
    Ok(server)
}
