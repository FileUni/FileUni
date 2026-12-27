use crate::config::SftpConfig;
use crate::error::SftpError;
use crate::sftp_server::SftpServer as SftpServerImpl;
use sea_orm::DatabaseConnection;
use std::sync::Arc;
use yh_filemanager_vfs_storage_hub::VfsStorageHub;

pub struct Server {
    config: SftpConfig,
    inner: SftpServerImpl,
}
impl Server {

    pub fn new(
        config: SftpConfig,
        db: Arc<DatabaseConnection>,
        storage_hub: Arc<VfsStorageHub>,
        journal_logger: Arc<yh_journal_log::JournalLogger>,
        sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
        config_path: String,
    ) -> Self {
        let inner = SftpServerImpl::new(
            config.to_owned(),
            db,
            storage_hub,
            journal_logger,
            sentinel,
            config_path,
        );
        Self { config, inner }
    }

    pub async fn start(&self) -> Result<(), SftpError> {
        let server = self.config.get_server();
        let port = self.config.get_port();
        yh_console_log::yhlog(
            "info",
            &format!("Starting SFTP server on {}:{}", server, port),
        );
        self.inner.start().await
    }
}
