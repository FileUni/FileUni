use path_clean::clean;
use sea_orm::DatabaseConnection;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use yh_filemanager_vfs_storage_hub::VfsStorage;
use yh_filemanager_vfs_storage_hub::VfsStorageHub;
#[derive(Debug, Clone, PartialEq)]
pub enum AuthState {
    WaitingForUser,
    WaitingForPass(String),
    Authenticated { user_id: String, role_id: String },
}
use std::sync::atomic::{AtomicBool, Ordering};
pub struct FtpSession {

    pub peer_addr: SocketAddr,

    pub auth_state: AuthState,

    pub current_dir: String,

    pub data_listener: Option<TcpListener>,

    pub active_addr: Option<SocketAddr>,

    pub storage_hub: Arc<VfsStorageHub>,

    pub db: Arc<DatabaseConnection>,

    pub journal_logger: Arc<yh_journal_log::JournalLogger>,

    pub rename_from: Option<String>,

    pub restart_pos: u64,

    pub abort_transfer: Arc<AtomicBool>,

    pub data_connection_used: bool,
}
impl FtpSession {
    pub fn new(
        peer_addr: SocketAddr,
        db: Arc<DatabaseConnection>,
        storage_hub: Arc<VfsStorageHub>,
        journal_logger: Arc<yh_journal_log::JournalLogger>,
    ) -> Self {
        Self {
            peer_addr,
            auth_state: AuthState::WaitingForUser,
            current_dir: "/".to_string(),
            data_listener: None,
            active_addr: None,
            storage_hub,
            db,
            journal_logger,
            rename_from: None,
            restart_pos: 0,
            abort_transfer: Arc::new(AtomicBool::new(false)),
            data_connection_used: false,
        }
    }
    pub fn set_abort(&self, value: bool) {
        self.abort_transfer.store(value, Ordering::SeqCst);
    }
    pub fn is_aborted(&self) -> bool {
        self.abort_transfer.load(Ordering::SeqCst)
    }
    pub fn reset_abort(&self) {
        self.abort_transfer.store(false, Ordering::SeqCst);
    }
    pub fn is_authenticated(&self) -> bool {
        matches!(self.auth_state, AuthState::Authenticated { .. })
    }
    pub fn absolute_path(&self, path: &str) -> String {
        let joined = if path.starts_with('/') {
            path.to_string()
        } else {
            let base = self.current_dir.trim_end_matches('/');
            format!("{}/{}", base, path)
        };
        let cleaned = clean(&joined).to_string_lossy().into_owned();

        if !cleaned.starts_with('/') {
            format!("/{}", cleaned)
        } else {
            cleaned
        }
    }
    pub async fn build_storage(
        &self,
        user_id: &str,
        role_id: &str,
    ) -> anyhow::Result<Arc<dyn VfsStorage>> {
        let journal_recorder = Arc::clone(&self.journal_logger)
            as Arc<dyn yh_filemanager_vfs_storage_hub::vfs::VfsJournalRecorder>;
        self.storage_hub
            .create_user_storage(
                Arc::clone(&self.db),
                user_id,
                role_id,
                Some(journal_recorder),
            )
            .await
            .map_err(|e| anyhow::anyhow!(e.to_string()))
    }
}
