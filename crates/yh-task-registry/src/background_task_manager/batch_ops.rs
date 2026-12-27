use super::BackgroundTaskManager;
use super::types::{BatchFailedItem, BatchOperationStatistics};
use chrono::Utc;
use sea_orm::{sea_query::Expr, *};
use uuid::Uuid;

impl BackgroundTaskManager {

    pub async fn get_batch_statistics_scoped(
        &self,
        task_id: Uuid,
        user_id: &str,
    ) -> Result<BatchOperationStatistics, String> {

        let task = self
            .get_task(task_id)
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Task not found".to_string())?;
        if task.user_id != user_id {
            return Err("Unauthorized: Task belongs to another user".to_string());
        }
        self.get_batch_statistics(task_id).await
    }


    pub async fn get_batch_logs_scoped(
        &self,
        task_id: Uuid,
        user_id: &str,
    ) -> Result<Vec<crate::batch_log_entity::Model>, String> {

        let task = self
            .get_task(task_id)
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Task not found".to_string())?;
        if task.user_id != user_id {
            return Err("Unauthorized: Task belongs to another user".to_string());
        }
        self.get_batch_logs(task_id).await
    }


    pub async fn get_batch_statistics(
        &self,
        task_id: Uuid,
    ) -> Result<BatchOperationStatistics, String> {
        use crate::batch_log_entity;
        let grouped_status_counts = batch_log_entity::Entity::find()
            .filter(batch_log_entity::Column::TaskId.eq(task_id))
            .select_only()
            .column(batch_log_entity::Column::Status)
            .column_as(
                Expr::col(batch_log_entity::Column::Id).count(),
                "status_count",
            )
            .group_by(batch_log_entity::Column::Status)
            .into_tuple::<(String, i64)>()
            .all(self.db.as_ref())
            .await
            .map_err(|e| e.to_string())?;
        let mut total: usize = 0;
        let mut success: usize = 0;
        let mut failed: usize = 0;
        let mut skipped: usize = 0;
        for (status, count) in grouped_status_counts {
            let count_usize =
                usize::try_from(count).map_err(|e| format!("Invalid grouped count: {}", e))?;
            total += count_usize;
            match status.as_str() {
                "success" => success = count_usize,
                "failed" => failed = count_usize,
                "skipped" => skipped = count_usize,
                _ => {}
            }
        }
        let aggregate = batch_log_entity::Entity::find()
            .filter(batch_log_entity::Column::TaskId.eq(task_id))
            .select_only()
            .column_as(batch_log_entity::Column::FileSize.sum(), "sum_file_size")
            .column_as(
                batch_log_entity::Column::ExecutionTimeMs.sum(),
                "sum_execution_time_ms",
            )
            .into_tuple::<(Option<i64>, Option<i64>)>()
            .one(self.db.as_ref())
            .await
            .map_err(|e| e.to_string())?;
        let (total_size, total_time_ms) = match aggregate {
            Some((size, time)) => (size.unwrap_or_default(), time.unwrap_or_default()),
            None => (0, 0),
        };

        let failed_items_models = batch_log_entity::Entity::find()
            .filter(batch_log_entity::Column::TaskId.eq(task_id))
            .filter(batch_log_entity::Column::Status.eq("failed"))
            .all(self.db.as_ref())
            .await
            .map_err(|e| e.to_string())?;
        let failed_items: Vec<BatchFailedItem> = failed_items_models
            .into_iter()
            .map(|item| BatchFailedItem {
                file_path: item.file_path,
                error_message: item.error_message,
            })
            .collect();
        Ok(BatchOperationStatistics {
            total,
            success,
            failed,
            pending: total.saturating_sub(success + failed + skipped),
            skipped,
            total_size,
            total_time_ms,
            failed_items,
        })
    }


    pub async fn get_batch_logs(
        &self,
        task_id: Uuid,
    ) -> Result<Vec<crate::batch_log_entity::Model>, String> {
        use crate::batch_log_entity;
        batch_log_entity::Entity::find()
            .filter(batch_log_entity::Column::TaskId.eq(task_id))
            .order_by_asc(batch_log_entity::Column::CreatedAt)
            .all(self.db.as_ref())
            .await
            .map_err(|e| e.to_string())
    }


    pub async fn continue_batch_operation(&self, task_id: Uuid) -> Result<(Uuid, usize), String> {
        use crate::batch_log_entity;
        let task = self
            .get_task(task_id)
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Task not found".to_string())?;
        if task.status != "failed" && task.status != "interrupted" {
            return Err(
                "Task cannot be continued unless status is failed or interrupted".to_string(),
            );
        }
        let failed_items = batch_log_entity::Entity::find()
            .filter(batch_log_entity::Column::TaskId.eq(task_id))
            .filter(batch_log_entity::Column::Status.eq("failed"))
            .all(self.db.as_ref())
            .await
            .map_err(|e| e.to_string())?;
        if failed_items.is_empty() {
            return Err("Task cannot be continued: no failed items found".to_string());
        }
        let mut payload: serde_json::Value = serde_json::from_str(&task.payload)
            .map_err(|e| format!("Invalid task payload: {}", e))?;
        let payload_obj = payload
            .as_object_mut()
            .ok_or_else(|| "Invalid task payload: root must be object".to_string())?;
        let retry_paths: Vec<&str> = failed_items
            .iter()
            .map(|item| item.file_path.as_str())
            .collect();
        let retry_count = retry_paths.len();
        match task.task_type.as_str() {
            "batch_move" | "batch_copy" => {
                payload_obj.insert("src_paths".to_string(), serde_json::json!(retry_paths));
            }
            "batch_delete"
            | "batch_compress"
            | "batch_decompress"
            | "batch_video_compress"
            | "compress"
            | "decompress" => {
                payload_obj.insert("paths".to_string(), serde_json::json!(retry_paths));
            }
            _ => {
                return Err(format!(
                    "Task type '{}' is not supported for continue operation",
                    task.task_type
                ));
            }
        }
        let new_task_id = self
            .create_task(&task.user_id, &task.task_type, payload)
            .await
            .map_err(|e| e.to_string())?;
        for item in failed_items {
            let log_entry = batch_log_entity::ActiveModel {
                id: Set(Uuid::now_v7()),
                task_id: Set(new_task_id),
                user_id: Set(task.user_id.to_owned()),
                operation_type: Set(item.operation_type),
                file_path: Set(item.file_path),
                target_path: Set(item.target_path),
                status: Set("pending".to_string()),
                error_message: Set(None),
                file_size: Set(item.file_size),
                execution_time_ms: Set(None),
                created_at: Set(Utc::now().into()),
                updated_at: Set(Utc::now().into()),
            };
            log_entry
                .insert(self.db.as_ref())
                .await
                .map_err(|e| e.to_string())?;
        }
        Ok((new_task_id, retry_count))
    }
}
