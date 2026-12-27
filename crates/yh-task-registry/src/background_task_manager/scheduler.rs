use super::{BackgroundTaskManager, JobInfo};
use crate::config;
use chrono::Utc;
use once_cell::sync::Lazy;
use sea_orm::{sea_query::Expr, *};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use tokio_cron_scheduler::{Job, JobScheduler};
use utoipa::ToSchema;
use yh_console_log::yhlog;
use yh_filemanager_vfs_storage_hub::VfsStorage;
use yh_filemanager_vfs_storage_hub::business::entities::{file_index, user_settings};

static DDNS_SCHEDULE_GUARD: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));
static ACME_SCHEDULE_GUARD: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ScheduledJobStatus {
    #[schema(value_type = String)]
    pub id: Arc<str>,
    #[schema(value_type = String)]
    pub cron: Arc<str>,
    pub next_run: Option<chrono::DateTime<Utc>>,
    pub last_run: Option<chrono::DateTime<Utc>>,
}

impl BackgroundTaskManager {
    fn spawn_bounded_task<F>(task_name: &'static str, timeout: Duration, task: F)
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        tokio::spawn(async move {
            if tokio::time::timeout(timeout, task).await.is_err() {
                yhlog(
                    "error",
                    &format!(
                        "Background task '{}' timed out after {:?}",
                        task_name, timeout
                    ),
                );
            }
        });
    }


    pub fn update_job_run_time(&self, name: &str) {
        if let Some(mut info) = self.scheduled_jobs.get_mut(name) {
            info.last_run = Some(Utc::now());
        }
    }


    pub async fn init_scheduled_jobs(&self) -> anyhow::Result<()> {
        let config = config::get_task_registry_config().await;
        let scheduler = self.scheduler.lock().await;
        self.scheduled_jobs.clear();

        macro_rules! register_job {
            ($name:expr, $cfg:expr, $func:ident) => {
                if $cfg.is_enabled() {
                    let cron = $cfg.get_cron_expression();
                    self.$func(cron, &scheduler).await?;
                    self.scheduled_jobs.insert(
                        Arc::from($name),
                        JobInfo {
                            cron: Arc::from(cron),
                            last_run: None,
                            next_run: None,
                        },
                    );
                }
            };
            ($name:expr, $cfg:expr, $func:ident, $arg:expr) => {
                if $cfg.is_enabled() {
                    let cron = $cfg.get_cron_expression();
                    self.$func(cron, $arg, &scheduler).await?;
                    self.scheduled_jobs.insert(
                        Arc::from($name),
                        JobInfo {
                            cron: Arc::from(cron),
                            last_run: None,
                            next_run: None,
                        },
                    );
                }
            };
        }

        register_job!(
            "cache_ttl_cleanup",
            config.cache_ttl_cleanup,
            add_cache_ttl_cleanup_job
        );
        register_job!("temp_cleanup", config.temp_cleanup, add_temp_cleanup_job);
        register_job!(
            "quota_calibration",
            config.quota_calibration,
            add_quota_calibration_job,
            config.get_quota_calibration_tuning()
        );
        register_job!(
            "file_index_sync",
            config.file_index_sync,
            add_file_index_sync_job,
            config.get_file_index_sync_tuning()
        );
        register_job!(
            "interrupted_task_checker",
            config.interrupted_task_checker,
            add_interrupted_task_checker_job
        );

        if config.audit_log_pruning.is_enabled() {
            let retention = {
                let manager = yh_config_infra::config_require_manager!(
                    yh_journal_log::config::get_journal_log_config_manager(),
                    "journal_log"
                );
                let arc = manager.get_config_arc();
                let read = arc.read().await;
                read.journal_log.get_log_retention_days()
            };
            register_job!(
                "audit_log_pruning",
                config.audit_log_pruning,
                add_audit_log_pruning_job,
                retention
            );
        }

        register_job!(
            "s3_multipart_cleanup",
            config.s3_multipart_cleanup,
            add_s3_multipart_cleanup_job
        );
        register_job!(
            "database_health_check",
            config.database_health_check,
            add_db_health_check_job,
            5
        );
        register_job!("share_cleanup", config.share_cleanup, add_share_cleanup_job);
        register_job!(
            "bloom_filter_warmup",
            config.bloom_filter_warmup,
            add_bloom_filter_warmup_job,
            config.get_bloom_filter_warmup_tuning()
        );
        let domain_module_enabled =
            if let Some(cfg_arc) = yh_externalize_net::config::get_externalize_net_config() {
                let guard = cfg_arc.read().await;
                guard.externalize_net.is_automation_enabled()
            } else {
                false
            };
        if domain_module_enabled {
            register_job!(
                "domain_ddns_sync_check",
                config.domain_ddns_sync_check,
                add_ddns_sync_check_job
            );
            register_job!(
                "domain_acme_renewal_check",
                config.domain_acme_renewal_check,
                add_acme_renewal_check_job
            );


            if config.domain_ddns_sync_check.is_enabled() {
                let db = Arc::clone(&self.db);
                Self::spawn_bounded_task(
                    "ddns_startup_run",
                    Duration::from_secs(24 * 3600),
                    async move {
                        let task_req_id =
                            format!("TASK-DDNS-STARTUP-RUN-{}", chrono::Utc::now().timestamp());
                        let Ok(_guard) = DDNS_SCHEDULE_GUARD.try_lock() else {
                            yhlog(
                                "debug",
                                &format!(
                                    "[{}] DDNS startup run skipped: previous run still in progress",
                                    task_req_id
                                ),
                            );
                            return;
                        };
                        yhlog(
                            "info",
                            &format!(
                                "[{}] Triggering DDNS startup run (auto scheduler enabled)",
                                task_req_id
                            ),
                        );
                        match tokio::time::timeout(
                            std::time::Duration::from_secs(600),
                            yh_externalize_net::ddns_service::run_all_now(&db),
                        )
                        .await
                        {
                            Ok(Ok(results)) => {
                                let success = results
                                    .iter()
                                    .filter(|r| r.status.as_ref() == "success")
                                    .count();
                                let noop = results
                                    .iter()
                                    .filter(|r| r.status.as_ref() == "noop")
                                    .count();
                                let failed = results
                                    .iter()
                                    .filter(|r| r.status.as_ref() == "failed")
                                    .count();
                                yhlog(
                                    "info",
                                    &format!(
                                        "[{}] DDNS startup run completed. total: {}, success: {}, noop: {}, failed: {}",
                                        task_req_id,
                                        results.len(),
                                        success,
                                        noop,
                                        failed
                                    ),
                                );
                            }
                            Ok(Err(err)) => {
                                yhlog(
                                    "error",
                                    &format!("[{}] DDNS startup run failed: {}", task_req_id, err),
                                );
                            }
                            Err(_) => {
                                yhlog(
                                    "error",
                                    &format!("[{}] DDNS startup run timed out", task_req_id),
                                );
                            }
                        }
                    },
                );
            }
        } else {
            yhlog(
                "info",
                "[externalize_net] automation module disabled; skip scheduling ddns/acme jobs",
            );
        }
        register_job!("trash_cleanup", config.trash_cleanup, add_trash_cleanup_job);
        register_job!(
            "notification_cleanup",
            config.notification_cleanup,
            add_notification_cleanup_job
        );

        let task_retention = config.get_task_retention_days();
        register_job!(
            "task_cleanup",
            config.task_cleanup,
            add_task_cleanup_job,
            task_retention
        );

        register_job!("system_backup", config.system_backup, add_system_backup_job);

        let remote_mount_cron = "0 * * * * *";
        self.add_remote_mount_sync_check_job(remote_mount_cron, &scheduler)
            .await?;
        self.scheduled_jobs.insert(
            Arc::from("remote_mount_sync_check"),
            JobInfo {
                cron: Arc::from(remote_mount_cron),
                last_run: None,
                next_run: None,
            },
        );

        let plugin_runtime_task_check_cron = "0 * * * * *";
        self.add_plugin_runtime_task_check_job(plugin_runtime_task_check_cron, &scheduler)
            .await?;
        self.scheduled_jobs.insert(
            Arc::from("plugin_runtime_task_check"),
            JobInfo {
                cron: Arc::from(plugin_runtime_task_check_cron),
                last_run: None,
                next_run: None,
            },
        );

        scheduler.start().await?;
        yhlog("info", "Background task scheduler started");
        Ok(())
    }


    pub async fn get_scheduled_jobs_status(&self) -> anyhow::Result<Vec<ScheduledJobStatus>> {
        let mut results = Vec::new();
        for entry in self.scheduled_jobs.iter() {
            results.push(ScheduledJobStatus {
                id: Arc::clone(entry.key()),
                cron: Arc::clone(&entry.value().cron),
                next_run: entry.value().next_run,
                last_run: entry.value().last_run,
            });
        }
        Ok(results)
    }


    pub async fn reload_scheduled_jobs(&self) -> anyhow::Result<()> {
        yhlog("info", "Reloading scheduled jobs...");
        {
            let mut scheduler = self.scheduler.lock().await;
            if let Err(e) = scheduler.shutdown().await {
                yhlog(
                    "warn",
                    &format!("Scheduler shutdown returned error during reload: {}", e),
                );
            }
            *scheduler = JobScheduler::new().await?;
        }
        self.init_scheduled_jobs().await
    }


    async fn add_cache_ttl_cleanup_job(
        &self,
        cron: &str,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let job = Job::new_async(cron, move |_uuid, _l| {
            Box::pin(async move {
                if let Some(m) = crate::background_task_manager::get_global_task_manager() {
                    m.update_job_run_time("cache_ttl_cleanup");
                }
                let task_req_id = format!("TASK-CACHE-TTL-{}", chrono::Utc::now().timestamp());
                yhlog(
                    "info",
                    &format!("[{}] Starting cache TTL cleanup...", task_req_id),
                );
                if let Ok(manager) =
                    yh_fast_kv_storage_hub::api::cache_manager::CacheManager::get().await
                {
                    let backend = manager.get_backend().await;
                    let (count, bytes) = backend.cleanup_expired().await;
                    yhlog(
                        "info",
                        &format!(
                            "[{}] Cache TTL cleanup triggered. Removed {} entries, freed {} bytes",
                            task_req_id, count, bytes
                        ),
                    );
                }
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }


    async fn add_temp_cleanup_job(
        &self,
        cron: &str,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let job = Job::new_async(cron, move |_uuid, _l| {
            Box::pin(async move {
                if let Some(m) = crate::background_task_manager::get_global_task_manager() {
                    m.update_job_run_time("temp_cleanup");
                }
                let task_req_id = format!("TASK-TEMP-CLEANUP-{}", chrono::Utc::now().timestamp());
                yhlog(
                    "info",
                    &format!(
                        "[{}] Starting scheduled VFS maintenance: Temporary file cleanup...",
                        task_req_id
                    ),
                );
                if let Err(e) = yh_filemanager_vfs_storage_hub::vfs::maintenance::VfsMaintenanceService::cleanup_temp_files().await {
                    yhlog("warn", &format!("[{}] Temporary file cleanup failed: {}", task_req_id, e));
                }
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }


    async fn add_quota_calibration_job(
        &self,
        cron: &str,
        tuning: crate::config::SequentialTaskLoopTuning,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let db = Arc::clone(&self.db);
        let job = Job::new_async(cron, move |_uuid, _l| {
            let tuning = tuning;
            let db = Arc::clone(&db);
            Box::pin(async move {
                if let Some(m) = crate::background_task_manager::get_global_task_manager() {
                    m.update_job_run_time("quota_calibration");
                }
                let task_req_id =
                    format!("TASK-QUOTA-CALIBRATION-{}", chrono::Utc::now().timestamp());
                yhlog(
                    "info",
                    &format!("[{}] Starting quota calibration...", task_req_id),
                );
                if let Ok(users) = user_settings::Entity::find()
                    .limit(tuning.max_users_per_run)
                    .all(&*db)
                    .await
                {
                    let user_ids: Vec<&str> = users.iter().map(|u| u.user_id.as_str()).collect();
                    let size_by_user: std::collections::HashMap<String, i64> =
                        match file_index::Entity::find()
                            .filter(file_index::Column::UserId.is_in(user_ids))
                            .select_only()
                            .column(file_index::Column::UserId)
                            .column_as(file_index::Column::Size.sum(), "total")
                            .group_by(file_index::Column::UserId)
                            .into_tuple::<(String, Option<i64>)>()
                            .all(&*db)
                            .await
                        {
                            Ok(rows) => rows
                                .into_iter()
                                .map(|(uid, total)| (uid, total.unwrap_or_default()))
                                .collect(),
                            Err(e) => {
                                yhlog(
                                    "warn",
                                    &format!(
                                        "[{}] Failed to aggregate quota map: {}",
                                        task_req_id, e
                                    ),
                                );
                                std::collections::HashMap::new()
                            }
                        };

                    for (idx, user) in users.into_iter().enumerate() {
                        let size = match size_by_user.get(&user.user_id) {
                            Some(v) => *v,
                            None => 0,
                        };

                        if size != user.storage_used {
                            let mut active_user: user_settings::ActiveModel = user.into();
                            active_user.storage_used = sea_orm::Set(size);
                            if let Err(e) = active_user.update(&*db).await {
                                yhlog(
                                    "warn",
                                    &format!(
                                        "[{}] Failed to update quota record: {}",
                                        task_req_id, e
                                    ),
                                );
                            }
                        }

                        if (idx + 1) % tuning.yield_every_users as usize == 0 {
                            tokio::task::yield_now().await;
                        }
                        if tuning.sleep_ms_per_user > 0 {
                            tokio::time::sleep(std::time::Duration::from_millis(
                                tuning.sleep_ms_per_user,
                            ))
                            .await;
                        }
                    }
                }
                yhlog("info", "Quota calibration completed");
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }


    async fn add_file_index_sync_job(
        &self,
        cron: &str,
        tuning: crate::config::SequentialTaskLoopTuning,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let db = Arc::clone(&self.db);
        let job = Job::new_async(cron, move |_uuid, _l| {
            let tuning = tuning;
            let db = Arc::clone(&db);
            Box::pin(async move {
                if let Some(m) = crate::background_task_manager::get_global_task_manager() {
                    m.update_job_run_time("file_index_sync");
                }
                let task_req_id = format!("TASK-INDEX-SYNC-{}", chrono::Utc::now().timestamp());
                yhlog(
                    "info",
                    &format!("[{}] Starting file index synchronization...", task_req_id),
                );
                if let Ok(users) = user_settings::Entity::find()
                    .limit(tuning.max_users_per_run)
                    .all(&*db)
                    .await
                    && let Some(hub) =
                        yh_filemanager_vfs_storage_hub::vfs::hub::get_vfs_storage_hub()
                {
                    for (idx, user) in users.into_iter().enumerate() {
                        match hub
                            .create_scoped_engine(Arc::clone(&db), &user.user_id, "100", None)
                            .await
                        {
                            Ok(engine) => {
                                if let Err(e) = engine.sync_index("/").await {
                                    yhlog(
                                        "warn",
                                        &format!(
                                            "[{}] File index sync failed for user {}: {}",
                                            task_req_id, user.user_id, e
                                        ),
                                    );
                                }
                            }
                            Err(e) => {
                                yhlog(
                                    "warn",
                                    &format!(
                                        "[{}] Failed to create scoped VFS engine for user {}: {}",
                                        task_req_id, user.user_id, e
                                    ),
                                );
                            }
                        }
                        if (idx + 1) % tuning.yield_every_users as usize == 0 {
                            tokio::task::yield_now().await;
                        }
                        if tuning.sleep_ms_per_user > 0 {
                            tokio::time::sleep(std::time::Duration::from_millis(
                                tuning.sleep_ms_per_user,
                            ))
                            .await;
                        }
                    }
                }
                yhlog(
                    "info",
                    &format!("[{}] File index synchronization completed", task_req_id),
                );
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }


    async fn add_interrupted_task_checker_job(
        &self,
        cron: &str,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let db = Arc::clone(&self.db);
        let job = Job::new_async(cron, move |_uuid, _l| {
            let db = Arc::clone(&db);
            Box::pin(async move {
                if let Some(m) = crate::background_task_manager::get_global_task_manager() {
                    m.update_job_run_time("interrupted_task_checker");
                }
                let task_req_id =
                    format!("TASK-INTERRUPTED-CHECK-{}", chrono::Utc::now().timestamp());
                yhlog(
                    "info",
                    &format!("[{}] Checking interrupted tasks...", task_req_id),
                );
                if let Ok(tasks) = crate::entity::Entity::find()
                    .filter(crate::entity::Column::Status.eq("interrupted"))
                    .limit(2_000)
                    .all(&*db)
                    .await
                {
                    for task in tasks {
                        match task.task_type.as_str() {
                            "batch_move" | "batch_delete" | "batch_copy" => {
                                let payload: serde_json::Value = match serde_json::from_str(
                                    &task.payload,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => {
                                        yhlog(
                                            "warn",
                                            &format!(
                                                "[{}] Failed to parse interrupted task payload {}: {}",
                                                task_req_id, task.id, e
                                            ),
                                        );
                                        serde_json::Value::Null
                                    }
                                };
                                let path_hint = payload.get("dst_dir").and_then(|v| v.as_str());
                                if let Some(hub) =
                                    yh_filemanager_vfs_storage_hub::vfs::hub::get_vfs_storage_hub()
                                {
                                    yh_filemanager_vfs_storage_hub::vfs::maintenance::VfsMaintenanceService::sync_index_for_interrupted_task(Arc::clone(hub), Arc::clone(&db), &task.user_id, &task.id, path_hint).await;
                                }
                                let mut update_model: crate::entity::ActiveModel = task.into();
                                update_model.status = sea_orm::Set("interrupted_fixed".to_string());
                                update_model.updated_at = sea_orm::Set(Utc::now().into());
                                if let Err(e) = update_model.update(&*db).await {
                                    yhlog(
                                        "warn",
                                        &format!(
                                            "[{}] Failed to update interrupted task status: {}",
                                            task_req_id, e
                                        ),
                                    );
                                }
                            }
                            _ => {}
                        }
                    }
                }
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }


    async fn add_audit_log_pruning_job(
        &self,
        cron: &str,
        retention_days: u32,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let db = Arc::clone(&self.db);
        let job = Job::new_async(cron, move |_uuid, _l| {
            let db = Arc::clone(&db);
            Box::pin(async move {
                if let Some(m) = crate::background_task_manager::get_global_task_manager() {
                    m.update_job_run_time("audit_log_pruning");
                }
                let task_req_id = format!("TASK-AUDIT-PRUNE-{}", chrono::Utc::now().timestamp());
                yhlog(
                    "info",
                    &format!(
                        "[{}] Starting scheduled journal log pruning (Retention: {} days)...",
                        task_req_id, retention_days
                    ),
                );
                use yh_journal_log::entity as journal_entity;
                let cutoff = Utc::now() - chrono::Duration::days(retention_days as i64);
                match journal_entity::Entity::delete_many()
                    .filter(journal_entity::Column::CreatedAt.lt(cutoff))
                    .exec(&*db)
                    .await
                {
                    Ok(res) => {
                        yhlog(
                            "info",
                            &format!(
                                "[{}] Audit log pruning completed. Rows affected: {}",
                                task_req_id, res.rows_affected
                            ),
                        );
                    }
                    Err(e) => {
                        yhlog(
                            "warn",
                            &format!("[{}] Audit log pruning failed: {}", task_req_id, e),
                        );
                    }
                }
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }


    async fn add_s3_multipart_cleanup_job(
        &self,
        cron: &str,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let db = Arc::clone(&self.db);
        let job = Job::new_async(cron, move |_uuid, _l| {
            let db = Arc::clone(&db);
            Box::pin(async move {
                if let Some(m) = crate::background_task_manager::get_global_task_manager() {
                    m.update_job_run_time("s3_multipart_cleanup");
                }
                let task_req_id = format!(
                    "TASK-S3-MULTIPART-CLEANUP-{}",
                    chrono::Utc::now().timestamp()
                );
                yhlog(
                    "info",
                    &format!(
                        "[{}] Starting scheduled VFS maintenance: S3 multipart intelligent cleanup...",
                        task_req_id
                    ),
                );

                let vfs_cfg = yh_filemanager_vfs_storage_hub::get_vfs_hub_config().await;
                let mc = vfs_cfg.get_maintenance();
                if mc.is_s3_multipart_cleanup_enabled() {
                    let grace_period = mc.get_s3_multipart_grace_period_secs();
                    let cleaned = yh_filemanager_vfs_storage_hub::vfs::maintenance::VfsMaintenanceService::cleanup_expired_s3_uploads(grace_period).await;
                    yhlog(
                        "info",
                        &format!(
                            "[{}] Cleanup expired S3 uploads removed {} items",
                            task_req_id, cleaned
                        ),
                    );
                }

                if let Some(hub) = yh_filemanager_vfs_storage_hub::vfs::hub::get_vfs_storage_hub() {
                    let cleaned = yh_filemanager_vfs_storage_hub::vfs::maintenance::VfsMaintenanceService::cleanup_orphaned_s3_uploads(Arc::clone(hub), Arc::clone(&db)).await;
                    yhlog(
                        "info",
                        &format!(
                            "[{}] Cleanup orphaned S3 uploads removed {} items",
                            task_req_id, cleaned
                        ),
                    );
                }
                yhlog(
                    "info",
                    &format!(
                        "[{}] S3 multipart intelligent cleanup completed",
                        task_req_id
                    ),
                );
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }


    async fn add_db_health_check_job(
        &self,
        cron: &str,
        timeout_secs: u64,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let db = Arc::clone(&self.db);
        let job = Job::new_async(cron, move |_uuid, _l| {
            let db = Arc::clone(&db);
            Box::pin(async move {
                if let Some(m) = crate::background_task_manager::get_global_task_manager() {
                    m.update_job_run_time("database_health_check");
                }
                let task_req_id =
                    format!("TASK-DB-HEALTH-CHECK-{}", chrono::Utc::now().timestamp());
                match tokio::time::timeout(std::time::Duration::from_secs(timeout_secs), db.ping())
                    .await
                {
                    Ok(Ok(_)) => yhlog(
                        "debug",
                        &format!("[{}] Database health check: OK", task_req_id),
                    ),
                    _ => yhlog(
                        "error",
                        &format!(
                            "[{}] Database health check failed or timed out",
                            task_req_id
                        ),
                    ),
                }
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }


    async fn add_share_cleanup_job(
        &self,
        cron: &str,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let db = Arc::clone(&self.db);
        let job = Job::new_async(cron, move |_uuid, _l| {
            let db = Arc::clone(&db);
            Box::pin(async move {
                if let Some(m) = crate::background_task_manager::get_global_task_manager() {
                    m.update_job_run_time("share_cleanup");
                }
                let task_req_id = format!("TASK-SHARE-CLEANUP-{}", chrono::Utc::now().timestamp());
                yhlog(
                    "info",
                    &format!(
                        "[{}] Starting scheduled share record soft cleanup...",
                        task_req_id
                    ),
                );
                use yh_filemanager_vfs_storage_hub::business::entities::file_share;
                let now = chrono::Utc::now().naive_utc();

                let res1 = file_share::Entity::update_many()
                    .col_expr(file_share::Column::IsDeleted, Expr::value(true))
                    .filter(file_share::Column::ExpireAt.lt(now))
                    .filter(file_share::Column::IsDeleted.eq(false))
                    .exec(&*db)
                    .await;

                let res2 = file_share::Entity::update_many()
                    .col_expr(file_share::Column::IsDeleted, Expr::value(true))
                    .filter(file_share::Column::MaxDownloads.gt(0))
                    .filter(
                        Expr::col(file_share::Column::ViewCount)
                            .gte(Expr::col(file_share::Column::MaxDownloads)),
                    )
                    .filter(file_share::Column::IsDeleted.eq(false))
                    .exec(&*db)
                    .await;

                let subquery = file_index::Entity::find()
                    .select_only()
                    .column(file_index::Column::Id)
                    .filter(
                        Condition::any()
                            .add(file_index::Column::FileTrashedAt.is_not_null())
                            .add(file_index::Column::Path.like("/.recycle_bin%")),
                    )
                    .into_query();
                let res3 = file_share::Entity::update_many()
                    .col_expr(file_share::Column::IsDeleted, Expr::value(true))
                    .filter(file_share::Column::FileIndexId.in_subquery(subquery))
                    .filter(file_share::Column::IsDeleted.eq(false))
                    .exec(&*db)
                    .await;
                if let Err(e) = &res1 {
                    yhlog(
                        "warn",
                        &format!(
                            "[{}] Share cleanup expired-rows update failed: {}",
                            task_req_id, e
                        ),
                    );
                }
                if let Err(e) = &res2 {
                    yhlog(
                        "warn",
                        &format!(
                            "[{}] Share cleanup max-downloads update failed: {}",
                            task_req_id, e
                        ),
                    );
                }
                if let Err(e) = &res3 {
                    yhlog(
                        "warn",
                        &format!(
                            "[{}] Share cleanup trashed-source update failed: {}",
                            task_req_id, e
                        ),
                    );
                }
                yhlog(
                    "info",
                    &format!(
                        "[{}] Share cleanup completed. Expired: {:?}, OverLimit: {:?}, TrashedSource: {:?}",
                        task_req_id,
                        res1.as_ref().map(|r| r.rows_affected),
                        res2.as_ref().map(|r| r.rows_affected),
                        res3.as_ref().map(|r| r.rows_affected)
                    ),
                );
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }


    async fn add_bloom_filter_warmup_job(
        &self,
        cron: &str,
        tuning: crate::config::BloomFilterWarmupTuning,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let db = Arc::clone(&self.db);
        let job = Job::new_async(cron, move |_uuid, _l| {
            let tuning = tuning;
            let db = Arc::clone(&db);
            Box::pin(async move {
                if let Some(m) = crate::background_task_manager::get_global_task_manager() {
                    m.update_job_run_time("bloom_filter_warmup");
                }
                let task_req_id = format!("TASK-BLOOM-REBUILD-{}", chrono::Utc::now().timestamp());
                yhlog(
                    "info",
                    &format!(
                        "[{}] Starting scheduled Bloom filter rebuild...",
                        task_req_id
                    ),
                );
                const BF_KEY: &str = "yh:security:user_identifiers_bf";
                const BF_ERROR_RATE: f64 = 0.01;

                if let Err(e) = yh_fast_kv_storage_hub::api::helpers::del(BF_KEY).await {
                    yhlog(
                        "warn",
                        &format!(
                            "[{}] Failed to clear previous Bloom key: {}",
                            task_req_id, e
                        ),
                    );
                }

                if let Err(e) = yh_fast_kv_storage_hub::api::helpers::bf_reserve(
                    BF_KEY,
                    BF_ERROR_RATE,
                    tuning.reserve_capacity,
                )
                .await
                {
                    yhlog(
                        "error",
                        &format!("[{}] Failed to reserve Bloom filter: {}", task_req_id, e),
                    );
                }
                use yh_user_center::models::users;

                let page_size = (tuning.yield_every_users as u64 * 20).clamp(100_u64, 5_000_u64);
                let paginator = users::Entity::find()
                    .select_only()
                    .column(users::Column::Username)
                    .column(users::Column::Email)
                    .column(users::Column::EmailVerified)
                    .column(users::Column::Phone)
                    .column(users::Column::PhoneVerified)
                    .filter(users::Column::DeletedAt.is_null())
                    .into_tuple::<(String, Option<String>, bool, Option<String>, bool)>()
                    .paginate(&*db, page_size);

                let mut page = 0_u64;
                let mut count: usize = 0;
                let mut add_error_count: usize = 0;
                loop {
                    if count as u64 >= tuning.max_users_per_run {
                        break;
                    }

                    let rows = match paginator.fetch_page(page).await {
                        Ok(rows) => rows,
                        Err(e) => {
                            yhlog(
                                "error",
                                &format!(
                                    "[{}] DB Query failed during Bloom rebuild page {}: {}",
                                    task_req_id, page, e
                                ),
                            );
                            break;
                        }
                    };

                    if rows.is_empty() {
                        break;
                    }

                    for (username, email, email_verified, phone, phone_verified) in rows {
                        if count as u64 >= tuning.max_users_per_run {
                            break;
                        }

                        if let Err(e) = yh_fast_kv_storage_hub::api::helpers::bf_add(
                            BF_KEY,
                            &format!("u:{}", username),
                        )
                        .await
                        {
                            add_error_count += 1;
                            if add_error_count <= 5 {
                                yhlog(
                                    "warn",
                                    &format!("[{}] Bloom add username failed: {}", task_req_id, e),
                                );
                            }
                        }
                        if email_verified
                            && let Some(e) = email
                            && let Err(err) = yh_fast_kv_storage_hub::api::helpers::bf_add(
                                BF_KEY,
                                &format!("e:{}", e),
                            )
                            .await
                        {
                            add_error_count += 1;
                            if add_error_count <= 5 {
                                yhlog(
                                    "warn",
                                    &format!("[{}] Bloom add email failed: {}", task_req_id, err),
                                );
                            }
                        }
                        if phone_verified
                            && let Some(p) = phone
                            && let Err(err) = yh_fast_kv_storage_hub::api::helpers::bf_add(
                                BF_KEY,
                                &format!("p:{}", p),
                            )
                            .await
                        {
                            add_error_count += 1;
                            if add_error_count <= 5 {
                                yhlog(
                                    "warn",
                                    &format!("[{}] Bloom add phone failed: {}", task_req_id, err),
                                );
                            }
                        }
                        count += 1;
                        if count.is_multiple_of(tuning.yield_every_users as usize) {
                            tokio::task::yield_now().await;
                            if tuning.sleep_ms_per_yield > 0 {
                                tokio::time::sleep(std::time::Duration::from_millis(
                                    tuning.sleep_ms_per_yield,
                                ))
                                .await;
                            }
                        }
                    }

                    page += 1;
                }

                yhlog(
                    "info",
                    &format!(
                        "[{}] Bloom filter rebuild completed. Processed {} users. Add failures: {}",
                        task_req_id, count, add_error_count
                    ),
                );
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }


    async fn add_ddns_sync_check_job(
        &self,
        cron: &str,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let db = Arc::clone(&self.db);
        let job = Job::new_async(cron, move |_uuid, _l| {
            let db = Arc::clone(&db);
            Box::pin(async move {
                if let Some(m) = crate::background_task_manager::get_global_task_manager() {
                    m.update_job_run_time("domain_ddns_sync_check");
                }
                let task_req_id =
                    format!("TASK-DDNS-SYNC-CHECK-{}", chrono::Utc::now().timestamp());
                let Ok(_guard) = DDNS_SCHEDULE_GUARD.try_lock() else {
                    yhlog(
                        "warn",
                        &format!(
                            "[{}] DDNS scheduled sync skipped: previous run still in progress",
                            task_req_id
                        ),
                    );
                    return;
                };
                let Some(cfg_arc) = yh_externalize_net::config::get_externalize_net_config() else {
                    yhlog(
                        "warn",
                        &format!(
                            "[{}] externalize_net config is not initialized, skip scheduled sync",
                            task_req_id
                        ),
                    );
                    return;
                };
                let cfg_guard = cfg_arc.read().await;
                if !cfg_guard.externalize_net.is_automation_enabled() {
                    yhlog(
                        "debug",
                        &format!(
                            "[{}] externalize_net automation module is disabled, skip scheduled sync",
                            task_req_id
                        ),
                    );
                    return;
                }
                match tokio::time::timeout(
                    std::time::Duration::from_secs(24 * 3600),
                    yh_externalize_net::ddns_service::run_all_now(&db),
                )
                .await
                {
                    Ok(Ok(results)) => {
                        let success = results
                            .iter()
                            .filter(|r| r.status.as_ref() == "success")
                            .count();
                        let noop = results
                            .iter()
                            .filter(|r| r.status.as_ref() == "noop")
                            .count();
                        let failed = results
                            .iter()
                            .filter(|r| r.status.as_ref() == "failed")
                            .count();
                        yhlog(
                            "info",
                            &format!(
                                "[{}] DDNS scheduled sync completed. total: {}, success: {}, noop: {}, failed: {}",
                                task_req_id,
                                results.len(),
                                success,
                                noop,
                                failed
                            ),
                        );
                    }
                    Ok(Err(error)) => {
                        yhlog(
                            "error",
                            &format!("[{}] DDNS scheduled sync failed: {}", task_req_id, error),
                        );
                    }
                    Err(_) => {
                        yhlog(
                            "error",
                            &format!("[{}] DDNS scheduled sync timed out after 24h", task_req_id),
                        );
                    }
                }
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }


    async fn add_acme_renewal_check_job(
        &self,
        cron: &str,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let db = Arc::clone(&self.db);
        let job = Job::new_async(cron, move |_uuid, _l| {
            let db = Arc::clone(&db);
            Box::pin(async move {
                if let Some(m) = crate::background_task_manager::get_global_task_manager() {
                    m.update_job_run_time("domain_acme_renewal_check");
                }
                let task_req_id =
                    format!("TASK-ACME-RENEWAL-CHECK-{}", chrono::Utc::now().timestamp());
                let Ok(_guard) = ACME_SCHEDULE_GUARD.try_lock() else {
                    yhlog(
                        "warn",
                        &format!(
                            "[{}] ACME renewal check skipped: previous run still in progress",
                            task_req_id
                        ),
                    );
                    return;
                };
                let Some(cfg_arc) = yh_externalize_net::config::get_externalize_net_config() else {
                    yhlog(
                        "warn",
                        &format!(
                            "[{}] externalize_net config is not initialized, skip scheduled renewal",
                            task_req_id
                        ),
                    );
                    return;
                };
                let cfg_guard = cfg_arc.read().await;
                if !cfg_guard.externalize_net.is_automation_enabled() {
                    yhlog(
                        "debug",
                        &format!(
                            "[{}] externalize_net automation module is disabled, skip scheduled renewal",
                            task_req_id
                        ),
                    );
                    return;
                }
                let renew_before_days = match cfg_guard.externalize_net.acme_renew_before_days {
                    Some(v) if v > 0 => v,
                    Some(_) => {
                        yhlog(
                            "error",
                            &format!(
                                "[{}] externalize_net.acme_renew_before_days must be > 0, skip scheduled renewal",
                                task_req_id
                            ),
                        );
                        return;
                    }
                    None => {
                        yhlog(
                            "error",
                            &format!(
                                "[{}] externalize_net.acme_renew_before_days is missing, skip scheduled renewal",
                                task_req_id
                            ),
                        );
                        return;
                    }
                };
                match tokio::time::timeout(
                    std::time::Duration::from_secs(24 * 3600),
                    yh_externalize_net::acme_service::run_scheduled_renewal_check(
                        &db,
                        renew_before_days,
                    ),
                )
                .await
                {
                    Ok(Ok(results)) => {
                        let success = results
                            .iter()
                            .filter(|r| r.status.as_ref() == "success")
                            .count();
                        yhlog(
                            "info",
                            &format!(
                                "[{}] ACME renewal check completed. renew_before_days: {}, renewed: {}, total_results: {}",
                                task_req_id,
                                renew_before_days,
                                success,
                                results.len()
                            ),
                        );
                    }
                    Ok(Err(error)) => {
                        yhlog(
                            "error",
                            &format!("[{}] ACME renewal check failed: {}", task_req_id, error),
                        );
                    }
                    Err(_) => {
                        yhlog(
                            "error",
                            &format!("[{}] ACME renewal check timed out after 24h", task_req_id),
                        );
                    }
                }
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }


    async fn add_trash_cleanup_job(
        &self,
        cron: &str,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let job = Job::new_async(cron, move |_uuid, _l| {
            Box::pin(async move {
                if let Some(m) = crate::background_task_manager::get_global_task_manager() {
                    m.update_job_run_time("trash_cleanup");
                }
                let task_req_id = format!("TASK-TRASH-CLEANUP-{}", chrono::Utc::now().timestamp());
                yhlog(
                    "info",
                    &format!(
                        "[{}] Starting scheduled VFS maintenance: Trash auto-cleanup...",
                        task_req_id
                    ),
                );
                if let Some(hub) = yh_filemanager_vfs_storage_hub::vfs::hub::get_vfs_storage_hub() {
                    match yh_filemanager_vfs_storage_hub::vfs::maintenance::VfsMaintenanceService::cleanup_expired_trash(Arc::clone(hub)).await {
                        Ok(count) => {
                            if count > 0 {
                                yhlog("info", &format!("[{}] Trash cleanup completed. Cleaned {} items.", task_req_id, count));
                            }
                        }
                        Err(e) => {
                            yhlog("error", &format!("[{}] Trash cleanup failed: {}", task_req_id, e));
                        }
                    }
                }
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }


    async fn add_notification_cleanup_job(
        &self,
        cron: &str,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let db = Arc::clone(&self.db);
        let job = Job::new_async(cron, move |_uuid, _l| {
            let db = Arc::clone(&db);
            Box::pin(async move {
                if let Some(m) = crate::background_task_manager::get_global_task_manager() {
                    m.update_job_run_time("notification_cleanup");
                }
                let task_req_id = format!("TASK-NOTIFY-CLEANUP-{}", chrono::Utc::now().timestamp());
                yhlog(
                    "info",
                    &format!(
                        "[{}] Starting scheduled notification auto-cleanup...",
                        task_req_id
                    ),
                );
                match yh_internal_notify::services::InternalNotifyService::cleanup_expired_notifications(&db).await {
                    Ok(count) => {
                        if count > 0 {
                            yhlog("info", &format!("[{}] Notification cleanup completed. Cleaned {} items.", task_req_id, count));
                        }
                    }
                    Err(e) => {
                        yhlog("error", &format!("[{}] Notification cleanup failed: {}", task_req_id, e));
                    }
                }
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }


    async fn add_task_cleanup_job(
        &self,
        cron: &str,
        retention_days: u32,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let db = Arc::clone(&self.db);
        let job = Job::new_async(cron, move |_uuid, _l| {
            let db = Arc::clone(&db);
            Box::pin(async move {
                if let Some(m) = crate::background_task_manager::get_global_task_manager() {
                    m.update_job_run_time("task_cleanup");
                }
                let task_req_id =
                    format!("TASK-RECORDS-CLEANUP-{}", chrono::Utc::now().timestamp());
                yhlog(
                    "info",
                    &format!(
                        "[{}] Starting scheduled task records and logs cleanup (Retention: {} days)...",
                        task_req_id, retention_days
                    ),
                );
                let cutoff = Utc::now() - chrono::Duration::days(retention_days as i64);

                let res1 = crate::entity::Entity::delete_many()
                    .filter(crate::entity::Column::CreatedAt.lt(cutoff))
                    .exec(&*db)
                    .await;

                let res2 = crate::batch_log_entity::Entity::delete_many()
                    .filter(crate::batch_log_entity::Column::CreatedAt.lt(cutoff))
                    .exec(&*db)
                    .await;
                if let Err(e) = &res1 {
                    yhlog(
                        "warn",
                        &format!("[{}] Task records cleanup failed: {}", task_req_id, e),
                    );
                }
                if let Err(e) = &res2 {
                    yhlog(
                        "warn",
                        &format!(
                            "[{}] Batch operation log cleanup failed: {}",
                            task_req_id, e
                        ),
                    );
                }
                yhlog(
                    "info",
                    &format!(
                        "[{}] Task records cleanup completed. Tasks affected: {:?}, Batch logs affected: {:?}",
                        task_req_id,
                        res1.as_ref().map(|r| r.rows_affected),
                        res2.as_ref().map(|r| r.rows_affected)
                    ),
                );
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }


    async fn add_system_backup_job(
        &self,
        cron: &str,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let db = Arc::clone(&self.db);
        let job = Job::new_async(cron, move |_uuid, _l| {
            let db = Arc::clone(&db);
            Box::pin(async move {
                if let Some(m) = crate::background_task_manager::get_global_task_manager() {
                    m.update_job_run_time("system_backup");
                }
                let task_req_id = format!("TASK-SYSTEM-BACKUP-{}", chrono::Utc::now().timestamp());
                yhlog(
                    "info",
                    &format!("[{}] Starting scheduled system backup...", task_req_id),
                );
                match yh_system_backup::backup::backup_to_local(&db).await {
                    Ok(path) => {
                        yhlog(
                            "info",
                            &format!(
                                "[{}] Scheduled system backup completed successfully. Saved to: {:?}",
                                task_req_id, path
                            ),
                        );
                    }
                    Err(e) => {
                        yhlog(
                            "error",
                            &format!("[{}] Scheduled system backup failed: {}", task_req_id, e),
                        );
                    }
                }
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }

    async fn add_remote_mount_sync_check_job(
        &self,
        cron: &str,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let db = Arc::clone(&self.db);
        let job = Job::new_async(cron, move |_uuid, _l| {
            let db = Arc::clone(&db);
            Box::pin(async move {
                if let Some(manager) = crate::background_task_manager::get_global_task_manager() {
                    manager.update_job_run_time("remote_mount_sync_check");
                }

                let Some(hub) =
                    yh_filemanager_vfs_storage_hub::vfs::hub::get_vfs_storage_hub().cloned()
                else {
                    return;
                };

                let due_mounts = match yh_filemanager_vfs_storage_hub::business::RemoteMountService::list_due_mounts(
                    db.as_ref(),
                    Utc::now(),
                )
                .await
                {
                    Ok(mounts) => mounts,
                    Err(error) => {
                        yhlog(
                            "warn",
                            &format!(
                                "[remote_mount_sync_check] failed to list due mounts: {}",
                                error
                            ),
                        );
                        return;
                    }
                };

                for mount in due_mounts {
                    let existing_tasks = match crate::entity::Entity::find()
                        .filter(crate::entity::Column::TaskType.eq("remote_mount_sync"))
                        .filter(crate::entity::Column::Status.is_in(["pending", "running"]))
                        .all(db.as_ref())
                        .await
                    {
                        Ok(tasks) => tasks,
                        Err(error) => {
                            yhlog(
                                "warn",
                                &format!(
                                    "[remote_mount_sync_check] failed to query active sync tasks: {}",
                                    error
                                ),
                            );
                            return;
                        }
                    };

                    let already_running = existing_tasks.into_iter().any(|task| {
                        serde_json::from_str::<serde_json::Value>(&task.payload)
                            .ok()
                            .and_then(|payload| {
                                payload
                                    .get("mount_id")
                                    .and_then(|value| value.as_str())
                                    .map(ToOwned::to_owned)
                            })
                            .is_some_and(|mount_id| mount_id == mount.model.id)
                    });
                    if already_running {
                        continue;
                    }

                    let user_id = match yh_user_center::utils::parse_user_id(&mount.model.user_id) {
                        Ok(value) => value,
                        Err(error) => {
                            yhlog(
                                "warn",
                                &format!(
                                    "[remote_mount_sync_check] invalid user id '{}' for mount '{}': {}",
                                    mount.model.user_id, mount.model.id, error
                                ),
                            );
                            continue;
                        }
                    };
                    let role_id = match yh_user_center::models::users::Entity::find_by_id(user_id)
                        .select_only()
                        .column(yh_user_center::models::users::Column::RoleId)
                        .into_tuple::<(i16,)>()
                        .one(db.as_ref())
                        .await
                    {
                        Ok(Some((role_id,))) => role_id.to_string(),
                        Ok(None) => continue,
                        Err(error) => {
                            yhlog(
                                "warn",
                                &format!(
                                    "[remote_mount_sync_check] failed to resolve role for mount '{}': {}",
                                    mount.model.id, error
                                ),
                            );
                            continue;
                        }
                    };

                    let Some(task_manager) =
                        crate::background_task_manager::get_global_task_manager()
                    else {
                        continue;
                    };
                    let task_id = match task_manager
                        .create_task(
                            &mount.model.user_id,
                            "remote_mount_sync",
                            serde_json::json!({
                                "mount_id": mount.model.id,
                                "mount_dir": mount.model.mount_dir,
                                "driver": mount.model.driver,
                            }),
                        )
                        .await
                    {
                        Ok(task_id) => task_id,
                        Err(error) => {
                            yhlog(
                                "warn",
                                &format!(
                                    "[remote_mount_sync_check] failed to create task for mount '{}': {}",
                                    mount.model.id, error
                                ),
                            );
                            continue;
                        }
                    };

                    let db_task = Arc::clone(&db);
                    let hub_task = Arc::clone(&hub);
                    let mount_id = mount.model.id.clone();
                    let mount_dir = mount.model.mount_dir.clone();
                    let user_id = mount.model.user_id.clone();
                    let timeout_secs = mount.model.sync_timeout_secs.max(1) as u64;

                    Self::spawn_bounded_task(
                        "remote_mount_sync_check",
                        Duration::from_secs(24 * 3600),
                        async move {
                            let Some(manager) =
                                crate::background_task_manager::get_global_task_manager()
                            else {
                                return;
                            };
                            let _ = manager
                                .update_task_full(
                                    task_id,
                                    5,
                                    Some("running"),
                                    Some("Syncing remote mount"),
                                )
                                .await;
                            let result = tokio::time::timeout(
                                std::time::Duration::from_secs(timeout_secs.saturating_add(30)),
                                yh_filemanager_vfs_storage_hub::sync_remote_mount_once(
                                    Arc::clone(&db_task),
                                    Arc::clone(&hub_task),
                                    &user_id,
                                    &role_id,
                                    &mount_id,
                                ),
                            )
                            .await;
                            match result {
                                Ok(Ok(_)) => {
                                    let _ = manager
                                        .update_task_full(
                                            task_id,
                                            100,
                                            Some("success"),
                                            Some(&format!(
                                                "Remote mount sync completed: {}",
                                                mount_dir
                                            )),
                                        )
                                        .await;
                                    let _ = manager.success_task(task_id).await;
                                }
                                Ok(Err(error)) => {
                                    let _ = manager
                                        .fail_task(
                                            task_id,
                                            &format!("Remote mount sync failed: {}", error),
                                        )
                                        .await;
                                }
                                Err(_) => {
                                    let _ = manager
                                        .fail_task(task_id, "Remote mount sync timed out")
                                        .await;
                                }
                            }
                        },
                    );
                }
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }

    async fn add_plugin_runtime_task_check_job(
        &self,
        cron: &str,
        scheduler: &tokio::sync::MutexGuard<'_, JobScheduler>,
    ) -> anyhow::Result<()> {
        let db = Arc::clone(&self.db);
        let job = Job::new_async(cron, move |_uuid, _l| {
            let db = Arc::clone(&db);
            Box::pin(async move {
                if let Some(manager) = crate::background_task_manager::get_global_task_manager() {
                    manager.update_job_run_time("plugin_runtime_task_check");
                }
                let tasks = yh_extension_manager_v2::entities::plugin_task::Entity::find()
                    .filter(
                        yh_extension_manager_v2::entities::plugin_task::Column::Mode.eq("schedule"),
                    )
                    .all(db.as_ref())
                    .await;
                let Ok(tasks) = tasks else {
                    yhlog("warn", "plugin runtime task governance scan failed");
                    return;
                };
                let runtime_manager =
                    yh_extension_manager_v2::manager::get_plugin_runtime_manager();
                for task in tasks {
                    let task_plugin_id = task.plugin_id.clone();
                    let task_key = task.task_key.clone();
                    let mut active: yh_extension_manager_v2::entities::plugin_task::ActiveModel =
                        task.into();
                    let current_status = active
                        .status
                        .clone()
                        .take()
                        .unwrap_or_else(|| "queued".to_string());
                    let next_status = if current_status == "queued" {
                        if let Some(manager) = runtime_manager.as_ref() {
                            if let Some(handle) = manager.get_runtime_handle(&task_plugin_id) {
                                if let Some(base_url) = handle.route_base_url {
                                    let url = format!(
                                        "{}/internal/tasks/{}",
                                        base_url.trim_end_matches('/'),
                                        task_key
                                    );
                                    match reqwest::Client::new().post(url).send().await {
                                        Ok(response) if response.status().is_success() => {
                                            "idle".to_string()
                                        }
                                        Ok(response) => {
                                            active.last_error = sea_orm::Set(Some(format!(
                                                "task hook returned status {}",
                                                response.status()
                                            )));
                                            "failed".to_string()
                                        }
                                        Err(error) => {
                                            active.last_error = sea_orm::Set(Some(format!(
                                                "task hook request failed: {}",
                                                error
                                            )));
                                            "failed".to_string()
                                        }
                                    }
                                } else {
                                    active.last_error = sea_orm::Set(Some(
                                        "runtime has no base_url for task hook".to_string(),
                                    ));
                                    "failed".to_string()
                                }
                            } else {
                                "queued".to_string()
                            }
                        } else {
                            "queued".to_string()
                        }
                    } else if current_status == "idle" {
                        "queued".to_string()
                    } else {
                        current_status
                    };
                    active.status = sea_orm::Set(next_status);
                    active.updated_at = sea_orm::Set(Utc::now());
                    let _ = active.update(db.as_ref()).await;
                }
            })
        })?;
        scheduler.add(job).await?;
        Ok(())
    }
}
