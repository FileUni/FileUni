pub mod adhoc;
pub mod batch_ops;
pub mod scheduler;
pub mod types;
use async_trait::async_trait;
use dashmap::DashMap;
use once_cell::sync::OnceCell;
use sea_orm::sea_query::Index;
use sea_orm::*;
use std::sync::Arc;
use tokio::sync::{Mutex, broadcast};
use tokio_cron_scheduler::JobScheduler;
use tokio_util::sync::CancellationToken;
pub use types::{BatchFailedItem, BatchOperationStatistics, TaskUpdateEvent};
use uuid::Uuid;
use yh_filemanager_vfs_storage_hub::vfs::task::VfsTaskHandler;

pub static BACKGROUND_TASK_MANAGER: OnceCell<Arc<BackgroundTaskManager>> = OnceCell::new();

pub fn set_global_task_manager(manager: Arc<BackgroundTaskManager>) {
    let _ = BACKGROUND_TASK_MANAGER.set(manager);
}

pub fn get_global_task_manager() -> Option<Arc<BackgroundTaskManager>> {
    BACKGROUND_TASK_MANAGER.get().cloned()
}

#[derive(Debug, Clone)]
pub struct JobInfo {
    pub cron: Arc<str>,
    pub last_run: Option<chrono::DateTime<chrono::Utc>>,
    pub next_run: Option<chrono::DateTime<chrono::Utc>>,
}

pub struct BackgroundTaskManager {
    pub(crate) db: Arc<DatabaseConnection>,
    pub scheduler: Arc<Mutex<JobScheduler>>,

    pub active_tokens: Arc<DashMap<Uuid, CancellationToken>>,

    pub scheduled_jobs: Arc<DashMap<Arc<str>, JobInfo>>,

    pub(crate) task_event_tx: broadcast::Sender<TaskUpdateEvent>,
}
impl BackgroundTaskManager {

    pub async fn new(db: Arc<DatabaseConnection>) -> anyhow::Result<Self> {
        let scheduler = Arc::new(Mutex::new(JobScheduler::new().await?));
        let active_tokens = Arc::new(DashMap::new());
        let scheduled_jobs = Arc::new(DashMap::new());
        let (task_event_tx, _task_event_rx) = broadcast::channel(1024);
        Ok(Self {
            db,
            scheduler,
            active_tokens,
            scheduled_jobs,
            task_event_tx,
        })
    }

    pub fn subscribe_task_events(&self) -> broadcast::Receiver<TaskUpdateEvent> {
        self.task_event_tx.subscribe()
    }

    pub(crate) fn emit_task_event(&self, event: TaskUpdateEvent) {
        let _ = self.task_event_tx.send(event);
    }

    pub fn get_db(&self) -> &DatabaseConnection {
        self.db.as_ref()
    }

    pub fn get_db_backend(&self) -> DbBackend {
        self.db.get_database_backend()
    }

    pub async fn init_tables(&self) -> Result<(), DbErr> {
        let backend = self.db.get_database_backend();
        let schema = Schema::new(backend);

        let stmt_task = schema
            .create_table_from_entity(crate::entity::Entity)
            .if_not_exists()
            .to_owned();
        self.db.execute(backend.build(&stmt_task)).await?;

        let idx_task_user = Index::create()
            .name("idx_task_registry_user")
            .table(crate::entity::Entity)
            .col(crate::entity::Column::UserId)
            .if_not_exists()
            .to_owned();
        let idx_task_status = Index::create()
            .name("idx_task_registry_status")
            .table(crate::entity::Entity)
            .col(crate::entity::Column::Status)
            .if_not_exists()
            .to_owned();
        let idx_task_type = Index::create()
            .name("idx_task_registry_type")
            .table(crate::entity::Entity)
            .col(crate::entity::Column::TaskType)
            .if_not_exists()
            .to_owned();
        let idx_task_created = Index::create()
            .name("idx_task_registry_created")
            .table(crate::entity::Entity)
            .col(crate::entity::Column::CreatedAt)
            .if_not_exists()
            .to_owned();
        let idx_task_updated = Index::create()
            .name("idx_task_registry_updated")
            .table(crate::entity::Entity)
            .col(crate::entity::Column::UpdatedAt)
            .if_not_exists()
            .to_owned();

        self.db.execute(backend.build(&idx_task_user)).await?;
        self.db.execute(backend.build(&idx_task_status)).await?;
        self.db.execute(backend.build(&idx_task_type)).await?;
        self.db.execute(backend.build(&idx_task_created)).await?;
        self.db.execute(backend.build(&idx_task_updated)).await?;


        let stmt_log = schema
            .create_table_from_entity(crate::batch_log_entity::Entity)
            .if_not_exists()
            .to_owned();
        self.db.execute(backend.build(&stmt_log)).await?;
        let idx_log_task = Index::create()
            .name("idx_batch_log_task")
            .table(crate::batch_log_entity::Entity)
            .col(crate::batch_log_entity::Column::TaskId)
            .if_not_exists()
            .to_owned();
        let idx_log_user = Index::create()
            .name("idx_batch_log_user")
            .table(crate::batch_log_entity::Entity)
            .col(crate::batch_log_entity::Column::UserId)
            .if_not_exists()
            .to_owned();
        let idx_log_status = Index::create()
            .name("idx_batch_log_status")
            .table(crate::batch_log_entity::Entity)
            .col(crate::batch_log_entity::Column::Status)
            .if_not_exists()
            .to_owned();

        self.db.execute(backend.build(&idx_log_task)).await?;
        self.db.execute(backend.build(&idx_log_user)).await?;
        self.db.execute(backend.build(&idx_log_status)).await?;
        Ok(())
    }

    pub async fn shutdown(&self) -> anyhow::Result<()> {
        yh_console_log::yhlog("info", "Shutting down task scheduler...");
        let mut scheduler = self.scheduler.lock().await;
        scheduler.shutdown().await?;
        Ok(())
    }
}
#[async_trait]
impl VfsTaskHandler for BackgroundTaskManager {
    async fn create_task(
        &self,
        user_id: &str,
        task_type: &str,
        payload: serde_json::Value,
    ) -> Result<Uuid, String> {
        self.create_task(user_id, task_type, payload)
            .await
            .map_err(|e| e.to_string())
    }
    async fn update_progress(
        &self,
        id: Uuid,
        progress: i32,
        status: Option<&str>,
    ) -> Result<(), String> {
        self.update_progress(id, progress, status)
            .await
            .map_err(|e| e.to_string())
    }
    async fn update_task(
        &self,
        id: Uuid,
        progress: i32,
        status: Option<&str>,
        message: Option<&str>,
    ) -> Result<(), String> {
        self.update_task_full(id, progress, status, message)
            .await
            .map_err(|e| e.to_string())
    }
    async fn fail_task(&self, id: Uuid, error: &str) -> Result<(), String> {
        self.fail_task(id, error).await.map_err(|e| e.to_string())
    }
    async fn success_task(&self, id: Uuid) -> Result<(), String> {
        self.success_task(id).await.map_err(|e| e.to_string())
    }
    fn is_cancelled(&self, id: Uuid) -> bool {
        matches!(self.active_tokens.get(&id), Some(token) if token.is_cancelled())
    }
    fn cleanup_task(&self, id: Uuid) {
        self.cleanup_task_token(id);
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    async fn log_batch_operation(
        &self,
        log: yh_filemanager_vfs_storage_hub::vfs::task::BatchOperationLog<'_>,
    ) -> Result<(), String> {
        use crate::batch_log_entity;
        use chrono::Utc;
        let log_entry = batch_log_entity::ActiveModel {
            id: Set(Uuid::now_v7()),
            task_id: Set(log.task_id),
            user_id: Set(log.user_id.to_string()),
            operation_type: Set(log.operation_type.to_string()),
            file_path: Set(log.file_path.to_string()),
            target_path: Set(log.target_path.map(|s| s.to_string())),
            status: Set(log.status.to_string()),
            error_message: Set(log.error_message.map(|s| s.to_string())),
            file_size: Set(log.file_size),
            execution_time_ms: Set(log.execution_time_ms),
            created_at: Set(Utc::now().into()),
            updated_at: Set(Utc::now().into()),
        };
        log_entry
            .insert(self.db.as_ref())
            .await
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}
