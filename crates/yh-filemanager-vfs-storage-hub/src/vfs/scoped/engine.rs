use crate::business::services::FileIndexService;
use crate::utils::VfsCache;
use crate::utils::temp_file::{VfsTempFileManager, get_global_temp_manager_sync};
use crate::vfs::VfsResult;
use crate::vfs::error::VfsError;
use crate::vfs::pool::VfsPool;
use crate::vfs::wal::VfsWalManager;
use sea_orm::DatabaseConnection;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use tokio::sync::OnceCell;


pub struct ScopedVfsStorageEngine {
    pub(crate) user_id: Arc<str>,
    pub(crate) mount_id: Arc<str>,
    pub(crate) mount_dir: Arc<str>,
    pub(crate) physical_prefix: Arc<str>,
    pub(crate) quota_bytes: i64,
    pub(crate) recycle_bin_enabled: bool,
    pub(crate) user_path_prefix: Arc<str>,
    pub(crate) pool: Arc<VfsPool>,
    pub(crate) db: Arc<DatabaseConnection>,
    pub(crate) index_service: Arc<FileIndexService>,
    pub(crate) cache: Arc<VfsCache>,
    pub(crate) temp_manager: Arc<VfsTempFileManager>,
    pub(crate) recycle_bin_initialized: Arc<AtomicBool>,
    pub(crate) journal_recorder: Option<Arc<dyn crate::vfs::VfsJournalRecorder>>,
    pub(crate) task_handler: Option<Arc<dyn crate::vfs::task::VfsTaskHandler>>,
    pub(crate) wal_manager: Option<Arc<VfsWalManager>>,
    pub(crate) protected_plan_cache:
        Arc<OnceCell<Option<crate::vfs::protected::ProtectedPathPlan>>>,
}
impl ScopedVfsStorageEngine {

    pub fn new(
        db: Arc<DatabaseConnection>,
        user_id: String,
        pool: Arc<VfsPool>,
        journal_recorder: Option<Arc<dyn crate::vfs::VfsJournalRecorder>>,
        task_handler: Option<Arc<dyn crate::vfs::task::VfsTaskHandler>>,
        wal_manager: Option<Arc<VfsWalManager>>,
    ) -> VfsResult<Self> {
        Self::new_for_mount(db, user_id, pool, journal_recorder, task_handler, wal_manager, String::new(), "/".to_string(), String::new(), 0, true)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_for_mount(
        db: Arc<DatabaseConnection>,
        user_id: String,
        pool: Arc<VfsPool>,
        journal_recorder: Option<Arc<dyn crate::vfs::VfsJournalRecorder>>,
        task_handler: Option<Arc<dyn crate::vfs::task::VfsTaskHandler>>,
        wal_manager: Option<Arc<VfsWalManager>>,
        mount_id: String,
        mount_dir: String,
        physical_prefix: String,
        quota_bytes: i64,
        recycle_bin_enabled: bool,
    ) -> VfsResult<Self> {
        let user_id_arc: Arc<str> = user_id.into();
        let physical_prefix_arc: Arc<str> = physical_prefix.trim_matches('/').to_string().into();
        let user_path_prefix: Arc<str> = if physical_prefix_arc.is_empty() {
            "".into()
        } else {
            format!("{}/", physical_prefix_arc).into()
        };
        let index_service = Arc::new(FileIndexService::new(Arc::clone(&db)));
        let cache = Arc::new(VfsCache::new(user_id_arc.as_ref(), true));
        let temp_manager = get_global_temp_manager_sync().ok_or_else(|| {
            VfsError::Internal(
                "Temp manager is not initialized. Check [vfs_storage_hub.temp_file] config"
                    .to_string(),
            )
        })?;
        Ok(Self {
            db,
            user_id: user_id_arc,
            mount_id: mount_id.into(),
            mount_dir: mount_dir.trim_end_matches('/').to_string().into(),
            physical_prefix: physical_prefix_arc,
            quota_bytes,
            recycle_bin_enabled,
            user_path_prefix,
            pool,
            index_service,
            cache,
            temp_manager,
            recycle_bin_initialized: Arc::new(AtomicBool::new(false)),
            journal_recorder,
            task_handler,
            wal_manager,
            protected_plan_cache: Arc::new(OnceCell::new()),
        })
    }

    pub fn clone_for_async(&self) -> Self {
        Self {
            user_id: Arc::clone(&self.user_id),
            mount_id: Arc::clone(&self.mount_id),
            mount_dir: Arc::clone(&self.mount_dir),
            physical_prefix: Arc::clone(&self.physical_prefix),
            quota_bytes: self.quota_bytes,
            recycle_bin_enabled: self.recycle_bin_enabled,
            user_path_prefix: Arc::clone(&self.user_path_prefix),
            pool: Arc::clone(&self.pool),
            db: Arc::clone(&self.db),
            index_service: Arc::clone(&self.index_service),
            cache: Arc::clone(&self.cache),
            temp_manager: Arc::clone(&self.temp_manager),
            recycle_bin_initialized: Arc::clone(&self.recycle_bin_initialized),
            journal_recorder: self.journal_recorder.as_ref().map(Arc::clone),
            task_handler: self.task_handler.as_ref().map(Arc::clone),
            wal_manager: self.wal_manager.as_ref().map(Arc::clone),
            protected_plan_cache: Arc::clone(&self.protected_plan_cache),
        }
    }
}
