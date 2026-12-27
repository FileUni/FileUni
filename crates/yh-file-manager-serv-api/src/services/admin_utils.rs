use crate::services::types::FileManagerService;
use std::sync::Arc;
use std::time::Duration;
use yh_console_log::yhlog;
use yh_filemanager_vfs_storage_hub::business::services::{
    UserSettingsService, UserSettingsUpdatePatch,
};
use yh_task_registry::BackgroundTaskManager;

const ADMIN_TASK_TIMEOUT: Duration = Duration::from_secs(12 * 3600);

impl FileManagerService {
    fn spawn_admin_task<F>(task_name: &'static str, timeout: Duration, task: F)
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        tokio::spawn(async move {
            if tokio::time::timeout(timeout, task).await.is_err() {
                yhlog(
                    "error",
                    &format!("Admin task '{}' timed out after {:?}", task_name, timeout),
                );
            }
        });
    }

    pub fn is_admin(role_id: i16) -> bool {
        role_id == 0
    }
    pub fn is_super_admin(role_id: i16) -> bool {
        role_id == 0
    }

    pub async fn recalibrate_quotas(
        &self,
        user_ids: Option<Vec<String>>,
        task_manager: Arc<BackgroundTaskManager>,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let db = self.db.to_owned();
        let target_user_ids = if let Some(ids) = user_ids {
            ids
        } else {
            UserSettingsService::list_all_settings(&db)
                .await?
                .into_iter()
                .map(|u| u.user_id)
                .collect()
        };
        let total_users = target_user_ids.len();
        let task_id = task_manager
            .create_task(
                "admin",
                "admin_quota_recalibrate",
                serde_json::json!({ "total_users": total_users }),
            )
            .await?;
        let service_bg = Arc::new(self.clone_service());
        let task_manager_bg = task_manager;
        Self::spawn_admin_task("quota_recalibrate", ADMIN_TASK_TIMEOUT, async move {
            let mut failed = 0usize;
            for (idx, user_id) in target_user_ids.into_iter().enumerate() {
                let progress = (((idx + 1) as f64 / total_users.max(1) as f64) * 100.0) as i32;

                let storage = match service_bg.get_storage_by_id(&user_id, "0").await {
                    Ok(v) => v,
                    Err(e) => {
                        failed += 1;
                        yhlog(
                            "warn",
                            &format!(
                                "[task_id={task_id}] Quota recalibrate: get_storage_by_id failed for user_id={user_id}: {e}"
                            ),
                        );
                        continue;
                    }
                };

                let total_used = match storage.get_recursive_size("/").await {
                    Ok(v) => v,
                    Err(e) => {
                        failed += 1;
                        yhlog(
                            "warn",
                            &format!(
                                "[task_id={task_id}] Quota recalibrate: get_recursive_size failed for user_id={user_id}: {e}"
                            ),
                        );
                        continue;
                    }
                };

                let user_settings = match UserSettingsService::get_user_settings(
                    &service_bg.db,
                    &user_id,
                )
                .await
                {
                    Ok(Some(v)) => v,
                    Ok(None) => {
                        failed += 1;
                        yhlog(
                            "warn",
                            &format!(
                                "[task_id={task_id}] Quota recalibrate: missing user_settings row for user_id={user_id}"
                            ),
                        );
                        continue;
                    }
                    Err(e) => {
                        failed += 1;
                        yhlog(
                            "warn",
                            &format!(
                                "[task_id={task_id}] Quota recalibrate: query user_settings failed for user_id={user_id}: {e}"
                            ),
                        );
                        continue;
                    }
                };

                if let Err(e) = UserSettingsService::update_user_settings_patch(
                    &service_bg.db,
                    user_settings.user_id.as_str(),
                    &UserSettingsUpdatePatch {
                        storage_used: Some(total_used),
                        ..Default::default()
                    },
                )
                .await
                {
                    failed += 1;
                    yhlog(
                        "error",
                        &format!(
                            "[task_id={task_id}] Quota recalibrate: update user_settings failed for user_id={user_id}: {e}"
                        ),
                    );
                }

                if let Err(e) = task_manager_bg
                    .update_progress(task_id, progress, Some("running"))
                    .await
                {
                    yhlog(
                        "warn",
                        &format!(
                            "[task_id={task_id}] Quota recalibrate: update_progress failed (progress={progress}): {e}"
                        ),
                    );
                }
            }

            if failed > 0 {
                let msg = format!(
                    "Quota recalibrate completed with {failed} failures out of {total_users}"
                );
                yhlog("error", &format!("[task_id={task_id}] {msg}"));
                let _ = task_manager_bg.fail_task(task_id, &msg).await;
            } else {
                let _ = task_manager_bg.success_task(task_id).await;
            }
        });
        Ok(task_id.to_string())
    }

    fn clone_service(&self) -> FileManagerService {
        FileManagerService {
            db: self.db.to_owned(),
            storage_hub: self.storage_hub.to_owned(),
            journal_logger: self.journal_logger.to_owned(),
            wal_manager: self.wal_manager.to_owned(),
            config_path: Arc::clone(&self.config_path),
            wopi_service: self.wopi_service.to_owned(),
        }
    }
}
