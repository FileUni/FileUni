use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use yh_filemanager_vfs_storage_hub::vfs::VfsStorage;

pub struct SftpChannelHandler {
    pub storage_engine: Arc<dyn VfsStorage>,
    pub handles: Arc<Mutex<HashMap<u32, Handle>>>,
    pub symlinks: Arc<Mutex<HashMap<String, String>>>,
    pub next_handle: std::sync::atomic::AtomicU32,
}

pub enum Handle {
    File {
        path: String,
        offset: u64,
    },
    Dir {
        path: String,
        entries: Vec<russh_sftp::protocol::File>,
    },
}
impl SftpChannelHandler {
    pub fn new(storage_engine: Arc<dyn VfsStorage>) -> Self {
        Self {
            storage_engine,
            handles: Arc::new(Mutex::new(HashMap::new())),
            symlinks: Arc::new(Mutex::new(HashMap::new())),
            next_handle: std::sync::atomic::AtomicU32::new(1),
        }
    }
}
