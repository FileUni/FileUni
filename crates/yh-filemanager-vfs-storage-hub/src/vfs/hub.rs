use crate::config::VfsHubConfigGuard;
use crate::vfs::VfsResult;
use crate::vfs::cache::{ReadCacheManager, WriteCacheManager};
use crate::vfs::pool::VfsPool;
use once_cell::sync::OnceCell;
use opendal::Operator;
use sea_orm::entity::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
static VFS_STORAGE_HUB: OnceCell<Arc<VfsStorageHub>> = OnceCell::new();
pub fn get_vfs_storage_hub() -> Option<&'static Arc<VfsStorageHub>> {
    VFS_STORAGE_HUB.get()
}
pub struct VfsStorageHub {
    config: VfsHubConfigGuard,
    db: Arc<DatabaseConnection>,
    _operators: HashMap<String, Operator>,
    pools: HashMap<String, Arc<VfsPool>>,
    telegram_backends: HashMap<String, Arc<crate::vfs::telegram::TelegramBackend>>,
    pub task_handler: Option<Arc<dyn crate::vfs::task::VfsTaskHandler>>,
    pub wal_manager: Option<Arc<crate::vfs::wal::VfsWalManager>>,
    settings_cache: dashmap::DashMap<String, Arc<crate::business::entities::user_settings::Model>>,
    settings_init_lock: tokio::sync::Mutex<()>,
}
impl VfsStorageHub {
    pub async fn new(config: VfsHubConfigGuard, db: Arc<DatabaseConnection>) -> VfsResult<Self> {
        yh_console_log::yhlog("info", "VFS Storage Hub: Starting initialization...");
        let backends = config.get_storage_backends();
        if backends.is_empty() {
            return Err(crate::vfs::error::VfsError::Internal(
                "No storage backends configured (vfs_storage_hub.storage_backends is empty)".to_string(),
            ));
        }
        let mut operators = HashMap::with_capacity(backends.len());
        let mut telegram_backends: HashMap<String, Arc<crate::vfs::telegram::TelegramBackend>> =
            HashMap::new();
        let read_cache_cfg = config.get_read_cache().clone();
        let write_cache_cfg = config.get_write_cache().clone();
        let mut pools = HashMap::with_capacity(backends.len());
        for backend in backends {
            if backend.enable != Some(true) {
                continue;
            }
            if backend.get_driver() == crate::vfs::telegram::TELEGRAM_DRIVER {
                let telegram_config =
                    crate::vfs::telegram::TelegramConnectorConfig::from_connector(backend)?;
                telegram_backends.insert(
                    backend.get_name().to_string(),
                    Arc::new(crate::vfs::telegram::TelegramBackend::new(telegram_config)),
                );
                continue;
            }
            let op = crate::vfs::connector::build_operator(backend).await?;
            operators.insert(backend.get_name().to_string(), op.clone());
            let read_cache = if read_cache_cfg.is_enabled() {
                Some(
                    ReadCacheManager::new(backend.get_name(), &read_cache_cfg)
                        .await
                        .map_err(|err| {
                            crate::vfs::error::VfsError::Internal(format!(
                                "Init read cache for storage backend '{}' failed: {}",
                                backend.get_name(),
                                err
                            ))
                        })?,
                )
            } else {
                None
            };
            let write_cache = if write_cache_cfg.is_enabled() {
                Some(
                    WriteCacheManager::new(
                        backend.get_name(),
                        Arc::new(op.clone()),
                        Arc::clone(&db),
                        op.info().scheme().to_string(),
                        read_cache.as_ref().map(Arc::clone),
                        &write_cache_cfg,
                    )
                    .await
                    .map_err(|err| {
                        crate::vfs::error::VfsError::Internal(format!(
                            "Init write cache for storage backend '{}' failed: {}",
                            backend.get_name(),
                            err
                        ))
                    })?,
                )
            } else {
                None
            };
            pools.insert(
                backend.get_name().to_string(),
                Arc::new(VfsPool::new(
                    op,
                    None,
                    crate::config::VfsPoolConfig {
                        name: Some(backend.get_name().into()),
                        primary_connector: Some(backend.get_name().into()),
                        backup_connector: None,
                        enable_write_cache: Some(false),
                        enable: Some(true),
                        options: Some(HashMap::new()),
                    },
                    read_cache,
                    write_cache,
                )),
            );
        }
        Ok(Self {
            config,
            db,
            _operators: operators,
            pools,
            telegram_backends,
            task_handler: None,
            wal_manager: None,
            settings_cache: dashmap::DashMap::new(),
            settings_init_lock: tokio::sync::Mutex::new(()),
        })
    }

    pub async fn get_index_service(
        &self,
    ) -> VfsResult<Arc<crate::business::services::FileIndexService>> {
        Ok(Arc::new(crate::business::services::FileIndexService::new(
            Arc::clone(&self.db),
        )))
    }
    pub fn set_task_handler(&mut self, handler: Arc<dyn crate::vfs::task::VfsTaskHandler>) {
        self.task_handler = Some(handler);
    }
    pub fn set_wal_manager(&mut self, manager: Arc<crate::vfs::wal::VfsWalManager>) {
        self.wal_manager = Some(manager);
    }
    pub fn get_db(&self) -> Arc<DatabaseConnection> {
        Arc::clone(&self.db)
    }
    pub fn set_global_instance(hub: Arc<Self>) {
        let _ = VFS_STORAGE_HUB.set(hub);
    }
    pub fn get_pool(&self, backend_name: &str) -> Option<Arc<VfsPool>> {
        self.pools.get(backend_name).map(Arc::clone)
    }
    pub fn telegram_backend(&self, backend_name: &str) -> Option<Arc<crate::vfs::telegram::TelegramBackend>> {
        self.telegram_backends.get(backend_name).map(Arc::clone)
    }
    pub fn telegram_backends(&self) -> Vec<(String, Arc<crate::vfs::telegram::TelegramBackend>)> {
        let mut backends: Vec<_> = self
            .telegram_backends
            .iter()
            .map(|(name, backend)| (name.clone(), Arc::clone(backend)))
            .collect();
        backends.sort_by(|a, b| a.0.cmp(&b.0));
        backends
    }
    pub fn config(&self) -> &VfsHubConfigGuard {
        &self.config
    }

    pub async fn ensure_user_settings(
        self: &Arc<Self>,
        db: &sea_orm::DatabaseConnection,
        user_id: &str,
        role_id: &str,
    ) -> VfsResult<Arc<crate::business::entities::user_settings::Model>> {
        if let Some(s) = self.settings_cache.get(user_id) {
            return Ok(Arc::clone(s.value()));
        }
        let _init_guard = self.settings_init_lock.lock().await;
        if let Some(s) = self.settings_cache.get(user_id) {
            return Ok(Arc::clone(s.value()));
        }
        use crate::business::entities::user_settings;
        use crate::business::services::user_settings::UserSettingsService;
        let existing = user_settings::Entity::find_by_id(user_id).one(db).await?;
        let is_new_user = existing.is_none();
        let settings = if let Some(s) = existing {
            s
        } else {
            UserSettingsService::upsert_user_settings(db, user_id, 0)
                .await
                .map_err(|e| {
                    crate::vfs::error::VfsError::Internal(format!(
                        "Failed to create default user settings: {}",
                        e
                    ))
                })?
        };
        if is_new_user {
            self.ensure_default_mount(db, user_id, role_id).await?;
        }
        let settings = Arc::new(settings);
        self.settings_cache
            .insert(user_id.to_string(), Arc::clone(&settings));
        Ok(settings)
    }
    async fn ensure_default_mount(
        &self,
        db: &sea_orm::DatabaseConnection,
        user_id: &str,
        role_id: &str,
    ) -> VfsResult<()> {
        use crate::business::services::{NewRemoteMount, RemoteMountService};
        let existing = RemoteMountService::list_user_mounts(db, user_id)
            .await
            .map_err(|e| crate::vfs::error::VfsError::Internal(e.to_string()))?;
        if !existing.is_empty() {
            return Ok(());
        }
        let Some(group) = self.config.group_storage_backend(role_id) else {
            return Ok(());
        };
        let Some(backend_name) = group
            .backend_names
            .as_ref()
            .and_then(|names| names.first())
            .map(|name| name.to_string())
        else {
            return Ok(());
        };
        let Some(backend) = self.config.storage_backend_by_name(&backend_name) else {
            return Ok(());
        };
        if backend.enable != Some(true) {
            return Ok(());
        }
        RemoteMountService::create_mount(
            db,
            NewRemoteMount {
                id: uuid::Uuid::now_v7().to_string(),
                user_id: user_id.to_string(),
                name: "disk".to_string(),
                kind: "backend".to_string(),
                backend_name: Some(backend_name),
                local_path: None,
                mount_dir: "/disk".to_string(),
                quota_bytes: group.default_quota_bytes.unwrap_or(0),
                enable: true,
            },
        )
        .await
        .map_err(|e| crate::vfs::error::VfsError::Internal(e.to_string()))?;
        Ok(())
    }
    pub fn invalidate_user_settings_cache(&self, user_id: &str) {
        self.settings_cache.remove(user_id);
    }

    pub async fn username_for_user(
        &self,
        db: &sea_orm::DatabaseConnection,
        user_id: &str,
    ) -> VfsResult<String> {
        use sea_orm::ConnectionTrait;
        use sea_orm::sea_query::{Alias, Expr, Query};
        let backend = db.get_database_backend();
        let mut select = Query::select();
        select
            .column((Alias::new("yh_users"), Alias::new("username")))
            .from(Alias::new("yh_users"))
            .and_where(
                Expr::col((Alias::new("yh_users"), Alias::new("id")))
                    .eq(user_id.parse::<i64>().unwrap_or_default()),
            );
        if let Ok(Some(row)) = db.query_one(backend.build(&select)).await
            && let Ok(username) = row.try_get::<String>("", "username")
            && !username.trim().is_empty()
        {
            return Ok(username);
        }
        Ok(user_id.to_string())
    }

    pub async fn create_mount_engine(
        self: &Arc<Self>,
        db: Arc<sea_orm::DatabaseConnection>,
        user_id: &str,
        mount: &crate::business::entities::remote_mount::Model,
        journal_recorder: Option<Arc<dyn crate::vfs::VfsJournalRecorder>>,
    ) -> VfsResult<Arc<dyn crate::vfs::VfsStorage>> {
        if mount.kind != "local"
            && let Some(backend_name) = mount.backend_name.as_deref()
            && let Some(telegram) = self.telegram_backend(backend_name)
        {
            let storage = telegram.storage_for_user(db, user_id).await?;
            return Ok(Arc::new(storage));
        }
        let engine = self
            .create_scoped_mount_engine(db, user_id, mount, journal_recorder)
            .await?;
        Ok(engine as Arc<dyn crate::vfs::VfsStorage>)
    }

    pub async fn create_scoped_mount_engine(
        self: &Arc<Self>,
        db: Arc<sea_orm::DatabaseConnection>,
        user_id: &str,
        mount: &crate::business::entities::remote_mount::Model,
        journal_recorder: Option<Arc<dyn crate::vfs::VfsJournalRecorder>>,
    ) -> VfsResult<Arc<crate::vfs::scoped::ScopedVfsStorageEngine>> {
        if mount.kind == "local" {
            let local_path = mount.local_path.clone().ok_or_else(|| {
                crate::vfs::error::VfsError::Internal(format!(
                    "Local mount '{}' has no local_path",
                    mount.id
                ))
            })?;
            if !self.config.is_local_path_whitelisted(&local_path) {
                return Err(crate::vfs::error::VfsError::PermissionDenied(format!(
                    "Local mount path '{}' is not in the whitelist",
                    local_path
                )));
            }
            let expanded = crate::config::VfsStorageHubConfig::expand_runtime_dir(&local_path);
            let connector = crate::config::VfsConnectorConfig {
                name: Some(format!("local-mount-{}", mount.id).into()),
                driver: Some("fs".into()),
                root: Some(expanded.into()),
                enable: Some(true),
                enable_recycle_bin: Some(true),
                options: Some(HashMap::new()),
            };
            let operator = crate::vfs::connector::build_operator(&connector).await?;
            let pool = Arc::new(VfsPool::new(
                operator,
                None,
                crate::config::VfsPoolConfig {
                    name: Some(format!("local-mount-{}", mount.id).into()),
                    primary_connector: Some("runtime".into()),
                    backup_connector: None,
                    enable_write_cache: Some(false),
                    enable: Some(true),
                    options: Some(HashMap::new()),
                },
                None,
                None,
            ));
            let recycle = mount
                .backend_name
                .as_deref()
                .and_then(|name| self.config.storage_backend_by_name(name))
                .and_then(|backend| backend.enable_recycle_bin)
                .unwrap_or(true);
            let engine = crate::vfs::scoped::ScopedVfsStorageEngine::new_for_mount(
                db,
                user_id.to_string(),
                pool,
                journal_recorder,
                self.task_handler.as_ref().map(Arc::clone),
                self.wal_manager.as_ref().map(Arc::clone),
                mount.id.clone(),
                mount.mount_dir.clone(),
                String::new(),
                mount.quota_bytes,
                recycle,
            )?;
            return Ok(Arc::new(engine));
        }
        let backend_name = mount.backend_name.clone().ok_or_else(|| {
            crate::vfs::error::VfsError::Internal(format!(
                "Mount '{}' has no storage backend",
                mount.id
            ))
        })?;
        let backend_cfg = self
            .config
            .storage_backend_by_name(&backend_name)
            .ok_or_else(|| {
                crate::vfs::error::VfsError::Internal(format!(
                    "Storage backend '{}' not found for mount '{}'",
                    backend_name, mount.id
                ))
            })?;
        if backend_cfg.enable != Some(true) {
            return Err(crate::vfs::error::VfsError::PermissionDenied(format!(
                "Storage backend '{}' is disabled",
                backend_name
            )));
        }
        let pool = self.get_pool(&backend_name).ok_or_else(|| {
            crate::vfs::error::VfsError::Internal(format!(
                "Storage backend '{}' is not initialized",
                backend_name
            ))
        })?;
        let username = self.username_for_user(db.as_ref(), user_id).await?;
        let engine = crate::vfs::scoped::ScopedVfsStorageEngine::new_for_mount(
            db,
            user_id.to_string(),
            pool,
            journal_recorder,
            self.task_handler.as_ref().map(Arc::clone),
            self.wal_manager.as_ref().map(Arc::clone),
            mount.id.clone(),
            mount.mount_dir.clone(),
            username,
            mount.quota_bytes,
            backend_cfg.enable_recycle_bin.unwrap_or(true),
        )?;
        Ok(Arc::new(engine))
    }

    pub async fn create_engine_for_path(
        self: &Arc<Self>,
        db: Arc<sea_orm::DatabaseConnection>,
        user_id: &str,
        path: &str,
    ) -> VfsResult<Arc<crate::vfs::scoped::ScopedVfsStorageEngine>> {
        let mounts = crate::business::services::RemoteMountService::list_user_mounts(db.as_ref(), user_id)
            .await
            .map_err(|e| crate::vfs::error::VfsError::Internal(e.to_string()))?;
        let mount = mounts
            .into_iter()
            .filter(|item| item.model.enable)
            .find(|item| {
                path == item.model.mount_dir
                    || path.starts_with(&format!("{}/", item.model.mount_dir))
            })
            .ok_or_else(|| {
                crate::vfs::error::VfsError::NotFound(format!(
                    "Path '{}' is not inside a mount",
                    path
                ))
            })?;
        self.create_scoped_mount_engine(db, user_id, &mount.model, None)
            .await
    }

    pub async fn create_user_storage(
        self: &Arc<Self>,
        db: Arc<sea_orm::DatabaseConnection>,
        user_id: &str,
        role_id: &str,
        journal_recorder: Option<Arc<dyn crate::vfs::VfsJournalRecorder>>,
    ) -> VfsResult<Arc<dyn crate::vfs::VfsStorage>> {
        let _ = self.ensure_user_settings(db.as_ref(), user_id, role_id).await?;
        crate::vfs::mounted::build_user_storage_with_mounts(
            db,
            Arc::clone(self),
            user_id,
            role_id,
            journal_recorder,
        )
        .await
    }

    pub async fn cleanup_all_s3_multiparts(&self, max_age_secs: u64) -> usize {
        let mut total_cleaned = 0;
        if let Ok(keys) = yh_fast_kv_storage_hub::api::helpers::scan_keys("s3:multipart:").await {
            for key in keys {
                if let Ok(Some(state_val)) =
                    yh_fast_kv_storage_hub::api::helpers::get_json::<serde_json::Value>(&key).await
                {
                    let created_at_str = state_val.get("created_at").and_then(|v| v.as_str());
                    let is_expired = if let Some(s) = created_at_str {
                        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
                            (chrono::Utc::now() - dt.with_timezone(&chrono::Utc)).num_seconds()
                                > max_age_secs as i64
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    if is_expired {
                        let _ = yh_fast_kv_storage_hub::api::helpers::del(&key).await;
                        total_cleaned += 1;
                    }
                }
            }
        }
        total_cleaned
    }
}
