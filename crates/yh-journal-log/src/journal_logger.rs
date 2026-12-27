use crate::JournalType;
use crate::entity;
use chrono::Utc;
use sea_orm::sea_query::Index;
use sea_orm::*;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

pub struct LogEvent {
    pub user_id: Arc<str>,
    pub journal_type: JournalType,
    pub action: Arc<str>,
    pub src: Arc<str>,
    pub dst: Option<Arc<str>>,
    pub success: bool,
    pub error: Option<Arc<str>>,
}


pub struct JournalLogger {
    pub(crate) db: Arc<DatabaseConnection>,
    tx: mpsc::Sender<entity::ActiveModel>,
}

impl JournalLogger {
    #[inline]
    fn build_active_model(
        user_id: &str,
        journal_type: JournalType,
        action: &str,
        src: &str,
        dst: Option<&str>,
        success: bool,
        error: Option<&str>,
    ) -> entity::ActiveModel {
        let status = if success { "SUCCESS" } else { "FAIL" };
        entity::ActiveModel {
            user_id: Set(user_id.to_owned()),
            journal_type: Set(journal_type.as_str().to_owned()),
            action: Set(action.to_owned()),
            src_info: Set(src.to_owned()),
            dst_info: Set(dst.map(str::to_owned)),
            status: Set(String::from(status)),
            error: Set(error.map(str::to_owned)),
            created_at: Set(Utc::now().into()),
            ..Default::default()
        }
    }

    async fn flush_buffer(db: &DatabaseConnection, buffer: &mut Vec<entity::ActiveModel>) {
        if buffer.is_empty() {
            return;
        }
        if let Err(e) = entity::Entity::insert_many(buffer.drain(..)).exec(db).await {
            yh_console_log::yhlog(
                "error",
                &format!("Failed to batch insert journal logs: {}", e),
            );
        }
    }

    pub fn with_perf_config(
        db: Arc<DatabaseConnection>,
        batch_size: usize,
        flush_interval_ms: u64,
    ) -> Self {
        Self::with_perf_config_ext(db, batch_size, flush_interval_ms, 2)
    }

    pub fn with_perf_config_ext(
        db: Arc<DatabaseConnection>,
        batch_size: usize,
        flush_interval_ms: u64,
        queue_capacity_multiplier: usize,
    ) -> Self {
        if batch_size == 0 {
            yh_console_log::yhlog("error", "journal_log.batch_size must be greater than 0");
            std::process::exit(78);
        }
        if flush_interval_ms == 0 {
            yh_console_log::yhlog(
                "error",
                "journal_log.flush_interval_ms must be greater than 0",
            );
            std::process::exit(78);
        }
        if queue_capacity_multiplier == 0 {
            yh_console_log::yhlog(
                "error",
                "journal_log.queue_capacity_multiplier must be greater than 0",
            );
            std::process::exit(78);
        }

        let channel_capacity = batch_size.saturating_mul(queue_capacity_multiplier);
        let (tx, mut rx) = mpsc::channel(channel_capacity);
        let db_bg = Arc::clone(&db);

        tokio::spawn(async move {
            let mut buffer = Vec::with_capacity(batch_size);
            let mut interval = tokio::time::interval(Duration::from_millis(flush_interval_ms));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                tokio::select! {
                    _ = interval.tick() => {
                        Self::flush_buffer(&db_bg, &mut buffer).await;
                    }
                    Some(model) = rx.recv() => {
                        buffer.push(model);
                        if buffer.len() >= batch_size {
                            Self::flush_buffer(&db_bg, &mut buffer).await;
                        }
                    }
                    else => {

                        Self::flush_buffer(&db_bg, &mut buffer).await;
                        break;
                    }
                }
            }
        });

        Self { db, tx }
    }

    pub async fn log_event(&self, event: LogEvent) {
        let active_model = Self::build_active_model(
            &event.user_id,
            event.journal_type,
            &event.action,
            &event.src,
            event.dst.as_deref(),
            event.success,
            event.error.as_deref(),
        );
        let _ = self.tx.send(active_model).await;
    }

    pub async fn log_event_simple<S1, S2, S3, S4, S5>(
        &self,
        user_id: S1,
        action: S2,
        src: S3,
        dst: Option<S4>,
        success: bool,
        error: Option<S5>,
    ) where
        S1: AsRef<str>,
        S2: AsRef<str>,
        S3: AsRef<str>,
        S4: AsRef<str>,
        S5: AsRef<str>,
    {
        let action_ref = action.as_ref();
        let journal_type = JournalType::from_action_str(action_ref);
        let active_model = Self::build_active_model(
            user_id.as_ref(),
            journal_type,
            action_ref,
            src.as_ref(),
            dst.as_ref().map(AsRef::as_ref),
            success,
            error.as_ref().map(AsRef::as_ref),
        );
        let _ = self.tx.send(active_model).await;
    }


    pub async fn log_start(&self, event: LogEvent) -> Result<i64, DbErr> {
        let active_model = entity::ActiveModel {
            user_id: Set(event.user_id.to_string()),
            journal_type: Set(event.journal_type.as_str().to_owned()),
            action: Set(event.action.to_string()),
            src_info: Set(event.src.to_string()),
            dst_info: Set(event.dst.as_deref().map(str::to_owned)),
            status: Set(String::from("START")),
            created_at: Set(Utc::now().into()),
            ..Default::default()
        };
        active_model.insert(&*self.db).await.map(|res| res.id)
    }

    pub async fn log_start_simple<S1, S2, S3, S4>(
        &self,
        user_id: S1,
        action: S2,
        src: S3,
        dst: Option<S4>,
    ) -> Result<i64, DbErr>
    where
        S1: AsRef<str>,
        S2: AsRef<str>,
        S3: AsRef<str>,
        S4: AsRef<str>,
    {
        let action_ref = action.as_ref();
        let journal_type = JournalType::from_action_str(action_ref);
        let active_model = entity::ActiveModel {
            user_id: Set(user_id.as_ref().to_owned()),
            journal_type: Set(journal_type.as_str().to_owned()),
            action: Set(action_ref.to_owned()),
            src_info: Set(src.as_ref().to_owned()),
            dst_info: Set(dst.as_ref().map(AsRef::as_ref).map(str::to_owned)),
            status: Set(String::from("START")),
            created_at: Set(Utc::now().into()),
            ..Default::default()
        };
        active_model.insert(&*self.db).await.map(|res| res.id)
    }


    pub async fn log_finish(
        &self,
        id: i64,
        success: bool,
        error: Option<String>,
    ) -> Result<(), DbErr> {
        let status = if success { "SUCCESS" } else { "FAIL" };
        let active_model = entity::ActiveModel {
            id: Set(id),
            status: Set(status.to_string()),
            error: Set(error),
            ..Default::default()
        };
        active_model.update(&*self.db).await?;
        Ok(())
    }


    pub async fn init_tables(&self) -> Result<(), DbErr> {
        let backend = self.db.get_database_backend();
        let schema = Schema::new(backend);
        let stmt = schema
            .create_table_from_entity(entity::Entity)
            .if_not_exists()
            .to_owned();
        self.db.execute(backend.build(&stmt)).await?;

        let idx_type_date = Index::create()
            .name("idx_journal_type_date")
            .table(entity::Entity)
            .col(entity::Column::JournalType)
            .col(entity::Column::CreatedAt)
            .if_not_exists()
            .to_owned();
        let idx_user = Index::create()
            .name("idx_journal_user")
            .table(entity::Entity)
            .col(entity::Column::UserId)
            .if_not_exists()
            .to_owned();
        let idx_status = Index::create()
            .name("idx_journal_status")
            .table(entity::Entity)
            .col(entity::Column::Status)
            .if_not_exists()
            .to_owned();
        let idx_action = Index::create()
            .name("idx_journal_action")
            .table(entity::Entity)
            .col(entity::Column::Action)
            .if_not_exists()
            .to_owned();

        self.db.execute(backend.build(&idx_type_date)).await?;
        self.db.execute(backend.build(&idx_user)).await?;
        self.db.execute(backend.build(&idx_status)).await?;
        self.db.execute(backend.build(&idx_action)).await?;
        Ok(())
    }
}


#[async_trait::async_trait]
impl yh_filemanager_vfs_storage_hub::vfs::VfsJournalRecorder for JournalLogger {
    async fn log_event(&self, event: yh_filemanager_vfs_storage_hub::vfs::VfsJournalEvent<'_>) {
        let active_model = Self::build_active_model(
            event.user_id,
            JournalType::File,
            event.action,
            event.src,
            event.dst,
            event.success,
            event.error.as_deref(),
        );
        let _ = self.tx.send(active_model).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::Database;

    #[tokio::test]
    async fn test_journal_logger_basic() -> Result<(), Box<dyn std::error::Error>> {
        let db = Database::connect("sqlite::memory:").await?;
        let logger = JournalLogger::with_perf_config(Arc::new(db), 10, 100);
        logger.init_tables().await?;
        logger
            .log_event_simple(
                "user1",
                "FILE:UPLOAD",
                "test.txt",
                None::<Arc<str>>,
                true,
                None::<Arc<str>>,
            )
            .await;
        Ok(())
    }
}
