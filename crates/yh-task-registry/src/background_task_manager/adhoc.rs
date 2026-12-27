use super::BackgroundTaskManager;
use super::TaskUpdateEvent;
use crate::background_task_manager::types::TaskQueryRequest;
use crate::entity;
use chrono::Utc;
use sea_orm::{sea_query::Expr, *};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;
use yh_console_log::yhlog;
impl BackgroundTaskManager {

    pub async fn query_tasks(
        &self,
        req: TaskQueryRequest,
    ) -> Result<(Vec<entity::Model>, u64), DbErr> {
        let mut query = entity::Entity::find();
        if let Some(user_id) = req.user_id {
            query = query.filter(entity::Column::UserId.eq(user_id));
        }
        if let Some(task_type) = req.task_type {
            query = query.filter(entity::Column::TaskType.eq(task_type));
        }
        if let Some(status) = req.status {
            query = query.filter(entity::Column::Status.eq(status));
        }
        query = query.order_by_desc(entity::Column::CreatedAt);
        let paginator = query.paginate(self.db.as_ref(), req.page_size);
        let total = paginator.num_items().await?;
        let tasks = paginator.fetch_page(req.page.saturating_sub(1)).await?;
        Ok((tasks, total))
    }

    pub async fn create_task_cancelable(
        &self,
        user_id: &str,
        task_type: &str,
        payload: serde_json::Value,
    ) -> Result<(Uuid, CancellationToken), DbErr> {
        let id = self.create_task(user_id, task_type, payload).await?;
        let token = CancellationToken::new();

        self.active_tokens.insert(id, token.child_token());
        Ok((id, token))
    }

    pub async fn cancel_task(&self, id: Uuid) -> Result<bool, DbErr> {
        if let Some((_, token)) = self.active_tokens.remove(&id) {
            token.cancel();
            let _ = self
                .update_task_full(id, 0, Some("failed"), Some("Task cancelled by user"))
                .await;
            Ok(true)
        } else {

            let task = self.get_task(id).await?;
            if let Some(t) = task
                && (t.status == "pending" || t.status == "running")
            {
                let _ = self
                    .update_task_full(
                        id,
                        0,
                        Some("failed"),
                        Some("Task cancelled by administrator"),
                    )
                    .await;
                return Ok(true);
            }
            Ok(false)
        }
    }

    pub fn cleanup_task_token(&self, id: Uuid) {
        self.active_tokens.remove(&id);
    }

    pub async fn create_task(
        &self,
        user_id: &str,
        task_type: &str,
        payload: serde_json::Value,
    ) -> Result<Uuid, DbErr> {
        let id = Uuid::now_v7();
        let now: chrono::DateTime<chrono::FixedOffset> = Utc::now().into();
        let active_model = entity::ActiveModel {
            id: Set(id),
            user_id: Set(user_id.to_string()),
            task_type: Set(task_type.to_string()),
            status: Set("pending".to_string()),
            payload: Set(payload.to_string()),
            progress: Set(0),
            message: Set(None),
            created_at: Set(now),
            updated_at: Set(now),
        };
        active_model.insert(self.db.as_ref()).await?;

        self.emit_task_event(TaskUpdateEvent {
            id,
            progress: Some(0),
            status: Some("pending".to_string()),
            message: None,
            updated_at: now,
        });
        Ok(id)
    }

    pub async fn update_progress(
        &self,
        id: Uuid,
        progress: i32,
        status: Option<&str>,
    ) -> Result<(), DbErr> {
        let now: chrono::DateTime<chrono::FixedOffset> = Utc::now().into();
        let mut update = entity::ActiveModel {
            id: Set(id),
            progress: Set(progress),
            updated_at: Set(now),
            ..Default::default()
        };
        if let Some(s) = status {
            update.status = Set(s.to_string());
        }
        update.update(self.db.as_ref()).await?;

        self.emit_task_event(TaskUpdateEvent {
            id,
            progress: Some(progress),
            status: status.map(|v| v.to_string()),
            message: None,
            updated_at: now,
        });
        Ok(())
    }

    pub async fn update_task_full(
        &self,
        id: Uuid,
        progress: i32,
        status: Option<&str>,
        message: Option<&str>,
    ) -> Result<(), DbErr> {
        let now: chrono::DateTime<chrono::FixedOffset> = Utc::now().into();
        let mut update = entity::ActiveModel {
            id: Set(id),
            progress: Set(progress),
            updated_at: Set(now),
            ..Default::default()
        };
        if let Some(s) = status {
            update.status = Set(s.to_string());
        }
        if let Some(m) = message {
            update.message = Set(Some(m.to_string()));
        }
        update.update(self.db.as_ref()).await?;

        self.emit_task_event(TaskUpdateEvent {
            id,
            progress: Some(progress),
            status: status.map(|v| v.to_string()),
            message: message.map(|v| v.to_string()),
            updated_at: now,
        });
        Ok(())
    }

    pub async fn fail_task(&self, id: Uuid, error: &str) -> Result<(), DbErr> {
        let task_opt = self.get_task(id).await?;
        let now: chrono::DateTime<chrono::FixedOffset> = Utc::now().into();
        entity::ActiveModel {
            id: Set(id),
            status: Set("failed".to_string()),
            message: Set(Some(error.to_string())),
            updated_at: Set(now),
            ..Default::default()
        }
        .update(self.db.as_ref())
        .await?;

        self.emit_task_event(TaskUpdateEvent {
            id,
            progress: task_opt.as_ref().map(|t| t.progress),
            status: Some("failed".to_string()),
            message: Some(error.to_string()),
            updated_at: now,
        });
        if let Some(task) = task_opt
            && let Ok(user_id) = yh_user_center::utils::parse_user_id(&task.user_id)
        {
            let task_name = match task.task_type.as_str() {
                "batch_move" => "Batch Move",
                "batch_copy" => "Batch Copy",
                "batch_delete" => "Batch Delete",
                "batch_compress" => "Batch Compression",
                "batch_decompress" => "Batch Decompression",
                "batch_video_compress" => "Video Compression",
                _ => &task.task_type,
            };
            let payload = yh_internal_notify::NotifyPayload {
                title: format!("Task Failed: {}", task_name),
                content: format!("Task failed: {}", error),
                msg_type: "task".to_string(),
                level: "error".to_string(),
                sender_id: None,
                recipient_ids: vec![user_id],
                extra_data: Some(serde_json::json!({"task_id": id})),
                expired_at: None,
            };
            let _ = yh_internal_notify::InternalNotifyService::send_notification(
                self.db.as_ref(),
                payload,
            )
            .await;
        }
        Ok(())
    }

    pub async fn success_task(&self, id: Uuid) -> Result<(), DbErr> {
        let task_opt = self.get_task(id).await?;
        let now: chrono::DateTime<chrono::FixedOffset> = Utc::now().into();
        entity::ActiveModel {
            id: Set(id),
            status: Set("success".to_string()),
            progress: Set(100),
            updated_at: Set(now),
            ..Default::default()
        }
        .update(self.db.as_ref())
        .await?;

        self.emit_task_event(TaskUpdateEvent {
            id,
            progress: Some(100),
            status: Some("success".to_string()),
            message: None,
            updated_at: now,
        });
        if let Some(task) = task_opt
            && let Ok(user_id) = yh_user_center::utils::parse_user_id(&task.user_id)
        {
            let task_name = match task.task_type.as_str() {
                "batch_move" => "Batch Move",
                "batch_copy" => "Batch Copy",
                "batch_delete" => "Batch Delete",
                "batch_compress" => "Batch Compression",
                "batch_decompress" => "Batch Decompression",
                "batch_video_compress" => "Video Compression",
                _ => &task.task_type,
            };
            let payload = yh_internal_notify::NotifyPayload {
                title: format!("Task Success: {}", task_name),
                content: "The background task has been completed successfully.".to_string(),
                msg_type: "task".to_string(),
                level: "success".to_string(),
                sender_id: None,
                recipient_ids: vec![user_id],
                extra_data: Some(serde_json::json!({"task_id": id})),
                expired_at: None,
            };
            let _ = yh_internal_notify::InternalNotifyService::send_notification(
                self.db.as_ref(),
                payload,
            )
            .await;
        }
        Ok(())
    }

    pub async fn get_task(&self, id: Uuid) -> Result<Option<entity::Model>, DbErr> {
        entity::Entity::find_by_id(id).one(self.db.as_ref()).await
    }

    pub async fn get_interrupted_tasks(&self) -> Result<Vec<entity::Model>, DbErr> {
        entity::Entity::find()
            .filter(entity::Column::Status.eq("interrupted"))
            .all(self.db.as_ref())
            .await
    }
    pub async fn handle_interrupted_tasks(&self) -> Result<usize, DbErr> {
        let result = entity::Entity::update_many()
            .col_expr(entity::Column::Status, Expr::value("interrupted"))
            .filter(entity::Column::Status.is_in(vec!["running", "pending"]))
            .exec(self.db.as_ref())
            .await?;
        if result.rows_affected > 0 {
            yhlog(
                "warn",
                &format!(
                    "Recovered {} interrupted tasks after restart",
                    result.rows_affected
                ),
            );
        }
        Ok(result.rows_affected as usize)
    }
}
