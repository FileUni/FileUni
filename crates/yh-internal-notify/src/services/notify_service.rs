use crate::models::{notification, recipient};
use chrono::Utc;
use sea_orm::sea_query::Index;
use sea_orm::{
    ConnectionTrait, DbErr, QueryFilter, QueryOrder, QuerySelect, QueryTrait, Set,
    entity::prelude::*,
};
use std::sync::Arc;
use uuid::Uuid;
use yh_fast_kv_storage_hub::api::cache_manager::CacheManager;

pub struct NotifyPayload {
    pub title: String,
    pub content: String,
    pub msg_type: String,
    pub level: String,
    pub sender_id: Option<i64>,
    pub recipient_ids: Vec<i64>,
    pub extra_data: Option<serde_json::Value>,
    pub expired_at: Option<chrono::DateTime<Utc>>,
}

pub struct InternalNotifyService;

impl InternalNotifyService {
    async fn unread_count_cache_ttl() -> Result<u64, DbErr> {
        let manager = crate::config::get_notify_config_manager().ok_or_else(|| {
            DbErr::Custom("internal_notify config manager not initialized".to_string())
        })?;
        Ok(manager.get_unread_count_cache_ttl().await)
    }

    async fn retention_days() -> Result<u64, DbErr> {
        let manager = crate::config::get_notify_config_manager().ok_or_else(|| {
            DbErr::Custom("internal_notify config manager not initialized".to_string())
        })?;
        Ok(manager.get_retention_days().await)
    }


    fn get_unread_count_key(user_id: i64) -> String {
        format!("notify:unread:{}", user_id)
    }


    pub async fn init_tables(db: &Arc<DatabaseConnection>) -> Result<(), DbErr> {
        let backend = db.get_database_backend();
        let schema = sea_orm::Schema::new(backend);

        let stmt_notifications = schema
            .create_table_from_entity(notification::Entity)
            .if_not_exists()
            .to_owned();
        db.execute(backend.build(&stmt_notifications)).await?;
        let stmt_recipients = schema
            .create_table_from_entity(recipient::Entity)
            .if_not_exists()
            .to_owned();
        db.execute(backend.build(&stmt_recipients)).await?;

        let idx_recipient_user = Index::create()
            .name("idx_notify_recipient_user")
            .table(recipient::Entity)
            .col(recipient::Column::UserId)
            .col(recipient::Column::IsRead)
            .col(recipient::Column::IsDeleted)
            .if_not_exists()
            .to_owned();
        let idx_notify_created_at = Index::create()
            .name("idx_notify_created_at")
            .table(notification::Entity)
            .col(notification::Column::CreatedAt)
            .if_not_exists()
            .to_owned();

        db.execute(backend.build(&idx_recipient_user)).await?;
        db.execute(backend.build(&idx_notify_created_at)).await?;
        Ok(())
    }

    pub async fn send_notification(
        db: &DatabaseConnection,
        payload: NotifyPayload,
    ) -> Result<Uuid, DbErr> {
        let notification_id = Uuid::now_v7();
        let now = Utc::now();
        let notification_active = notification::ActiveModel {
            id: Set(notification_id),
            title: Set(payload.title),
            content: Set(payload.content),
            msg_type: Set(payload.msg_type),
            level: Set(payload.level),
            sender_id: Set(payload.sender_id),
            extra_data: Set(payload.extra_data),
            created_at: Set(now.into()),
            expired_at: Set(payload.expired_at.map(|t| t.into())),
        };
        notification::Entity::insert(notification_active)
            .exec(db)
            .await?;
        if !payload.recipient_ids.is_empty() {
            let recipient_models: Vec<recipient::ActiveModel> = payload
                .recipient_ids
                .iter()
                .map(|user_id| recipient::ActiveModel {
                    id: Set(Uuid::now_v7()),
                    user_id: Set(*user_id),
                    notification_id: Set(notification_id),
                    is_read: Set(false),
                    read_at: Set(None),
                    is_deleted: Set(false),
                })
                .collect();
            recipient::Entity::insert_many(recipient_models)
                .exec(db)
                .await?;

            if let Ok(manager) = CacheManager::get().await {
                let backend = manager.get_backend().await;
                let keys: Vec<String> = payload
                    .recipient_ids
                    .iter()
                    .map(|user_id| Self::get_unread_count_key(*user_id))
                    .collect();
                for key in keys {
                    let _ = backend.del(&key).await;
                }
            }
        }
        Ok(notification_id)
    }


    pub async fn get_user_notifications(
        db: &DatabaseConnection,
        user_id: i64,
        page: u64,
        page_size: u64,
        only_unread: bool,
    ) -> Result<(Vec<(notification::Model, recipient::Model)>, u64), DbErr> {
        let mut query = notification::Entity::find()
            .find_also_related(recipient::Entity)
            .filter(recipient::Column::UserId.eq(user_id))
            .filter(recipient::Column::IsDeleted.eq(false))
            .order_by_desc(notification::Column::CreatedAt);
        if only_unread {
            query = query.filter(recipient::Column::IsRead.eq(false));
        }
        let paginator = query.paginate(db, page_size);
        let total = paginator.num_items().await?;
        let results = paginator.fetch_page(page - 1).await?;
        let filtered: Vec<(notification::Model, recipient::Model)> = results
            .into_iter()
            .filter_map(|(n, r)| r.map(|ri| (n, ri)))
            .collect();
        Ok((filtered, total))
    }


    pub async fn get_unread_count(db: &DatabaseConnection, user_id: i64) -> Result<u64, DbErr> {
        let key = Self::get_unread_count_key(user_id);

        if let Ok(manager) = CacheManager::get().await {
            let backend = manager.get_backend().await;
            if let Ok(Some(cached)) = backend.get(&key).await
                && let Ok(count_str) = String::from_utf8(cached.to_vec())
                && let Ok(count) = count_str.parse::<u64>()
            {
                return Ok(count);
            }
        }

        let count = recipient::Entity::find()
            .filter(recipient::Column::UserId.eq(user_id))
            .filter(recipient::Column::IsRead.eq(false))
            .filter(recipient::Column::IsDeleted.eq(false))
            .count(db)
            .await?;

        if let Ok(manager) = CacheManager::get().await {
            let backend = manager.get_backend().await;
            let ttl = Self::unread_count_cache_ttl().await?;
            let _ = backend.set(&key, count.to_string().into(), Some(ttl)).await;
        }
        Ok(count)
    }


    pub async fn mark_as_read(
        db: &DatabaseConnection,
        user_id: i64,
        notification_ids: Vec<Uuid>,
    ) -> Result<u64, DbErr> {
        let now = Utc::now();
        let res = recipient::Entity::update_many()
            .col_expr(recipient::Column::IsRead, Expr::value(true))
            .col_expr(recipient::Column::ReadAt, Expr::value(now))
            .filter(recipient::Column::UserId.eq(user_id))
            .filter(recipient::Column::NotificationId.is_in(notification_ids))
            .exec(db)
            .await?;
        if res.rows_affected > 0 {
            let _ = Self::invalidate_unread_cache(user_id).await;
        }
        Ok(res.rows_affected)
    }


    pub async fn mark_all_as_read(db: &DatabaseConnection, user_id: i64) -> Result<u64, DbErr> {
        let now = Utc::now();
        let res = recipient::Entity::update_many()
            .col_expr(recipient::Column::IsRead, Expr::value(true))
            .col_expr(recipient::Column::ReadAt, Expr::value(now))
            .filter(recipient::Column::UserId.eq(user_id))
            .filter(recipient::Column::IsRead.eq(false))
            .exec(db)
            .await?;
        if res.rows_affected > 0 {
            let _ = Self::invalidate_unread_cache(user_id).await;
        }
        Ok(res.rows_affected)
    }

    async fn invalidate_unread_cache(user_id: i64) -> Result<(), ()> {
        if let Ok(manager) = CacheManager::get().await {
            let backend = manager.get_backend().await;
            let key = Self::get_unread_count_key(user_id);
            let _ = backend.del(&key).await;
        }
        Ok(())
    }


    pub async fn delete_notifications(
        db: &DatabaseConnection,
        user_id: i64,
        notification_ids: Vec<Uuid>,
    ) -> Result<u64, DbErr> {
        let res = recipient::Entity::update_many()
            .col_expr(recipient::Column::IsDeleted, Expr::value(true))
            .filter(recipient::Column::UserId.eq(user_id))
            .filter(recipient::Column::NotificationId.is_in(notification_ids))
            .exec(db)
            .await?;
        if res.rows_affected > 0 {
            let _ = Self::invalidate_unread_cache(user_id).await;
        }
        Ok(res.rows_affected)
    }


    pub async fn cleanup_expired_notifications(db: &DatabaseConnection) -> Result<u64, DbErr> {
        let retention_days = Self::retention_days().await?;
        let cutoff = Utc::now() - chrono::Duration::days(retention_days as i64);

        let subquery = notification::Entity::find()
            .select_only()
            .column(notification::Column::Id)
            .filter(notification::Column::CreatedAt.lt(cutoff))
            .into_query();
        let _res_recipients = recipient::Entity::delete_many()
            .filter(recipient::Column::NotificationId.in_subquery(subquery))
            .exec(db)
            .await?;

        let res_notifications = notification::Entity::delete_many()
            .filter(notification::Column::CreatedAt.lt(cutoff))
            .exec(db)
            .await?;
        Ok(res_notifications.rows_affected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::Database;

    async fn setup_db() -> Result<Arc<DatabaseConnection>, Box<dyn std::error::Error>> {
        let db = Database::connect("sqlite::memory:").await?;
        let db_arc = Arc::new(db);
        InternalNotifyService::init_tables(&db_arc).await?;
        Ok(db_arc)
    }

    #[tokio::test]
    async fn test_notify_service_basic() -> Result<(), Box<dyn std::error::Error>> {
        let db_arc = setup_db().await?;
        let user_id = 62_101_952_i64;
        let payload = NotifyPayload {
            title: "Test".into(),
            content: "Hello".into(),
            msg_type: "info".into(),
            level: "normal".into(),
            sender_id: None,
            recipient_ids: vec![user_id],
            extra_data: None,
            expired_at: None,
        };
        let nid = InternalNotifyService::send_notification(&db_arc, payload).await?;
        assert!(!nid.is_nil());

        let (notifications, total) =
            InternalNotifyService::get_user_notifications(&db_arc, user_id, 1, 10, false).await?;
        assert_eq!(total, 1);
        assert_eq!(notifications.len(), 1);
        let first = notifications
            .first()
            .ok_or("first notification should exist")?;
        assert_eq!(first.0.title, "Test");

        let unread = InternalNotifyService::get_unread_count(&db_arc, user_id).await?;
        assert_eq!(unread, 1);
        Ok(())
    }

    #[tokio::test]
    async fn test_mark_as_read() -> Result<(), Box<dyn std::error::Error>> {
        let db_arc = setup_db().await?;
        let user_id = 62_101_953_i64;

        let payload = NotifyPayload {
            title: "Read Test".into(),
            content: "Content".into(),
            msg_type: "info".into(),
            level: "normal".into(),
            sender_id: None,
            recipient_ids: vec![user_id],
            extra_data: None,
            expired_at: None,
        };
        let nid = InternalNotifyService::send_notification(&db_arc, payload).await?;

        let unread_before = InternalNotifyService::get_unread_count(&db_arc, user_id).await?;
        assert_eq!(unread_before, 1);

        InternalNotifyService::mark_as_read(&db_arc, user_id, vec![nid]).await?;

        let unread_after = InternalNotifyService::get_unread_count(&db_arc, user_id).await?;
        assert_eq!(unread_after, 0);
        Ok(())
    }

    #[tokio::test]
    async fn test_mark_all_as_read() -> Result<(), Box<dyn std::error::Error>> {
        let db_arc = setup_db().await?;
        let user_id = 62_101_954_i64;


        for i in 0..3 {
            let payload = NotifyPayload {
                title: format!("Notification {}", i),
                content: "Content".into(),
                msg_type: "info".into(),
                level: "normal".into(),
                sender_id: None,
                recipient_ids: vec![user_id],
                extra_data: None,
                expired_at: None,
            };
            let _ = InternalNotifyService::send_notification(&db_arc, payload).await?;
        }

        let unread_before = InternalNotifyService::get_unread_count(&db_arc, user_id).await?;
        assert_eq!(unread_before, 3);

        let affected = InternalNotifyService::mark_all_as_read(&db_arc, user_id).await?;
        assert_eq!(affected, 3);

        let unread_after = InternalNotifyService::get_unread_count(&db_arc, user_id).await?;
        assert_eq!(unread_after, 0);
        Ok(())
    }

    #[tokio::test]
    async fn test_delete_notifications() -> Result<(), Box<dyn std::error::Error>> {
        let db_arc = setup_db().await?;
        let user_id = 62_101_955_i64;

        let payload = NotifyPayload {
            title: "Delete Test".into(),
            content: "Content".into(),
            msg_type: "info".into(),
            level: "normal".into(),
            sender_id: None,
            recipient_ids: vec![user_id],
            extra_data: None,
            expired_at: None,
        };
        let nid = InternalNotifyService::send_notification(&db_arc, payload).await?;

        let affected =
            InternalNotifyService::delete_notifications(&db_arc, user_id, vec![nid]).await?;
        assert_eq!(affected, 1);

        let (notifications, total) =
            InternalNotifyService::get_user_notifications(&db_arc, user_id, 1, 10, false).await?;
        assert_eq!(total, 0);
        assert!(notifications.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn test_multiple_recipients() -> Result<(), Box<dyn std::error::Error>> {
        let db_arc = setup_db().await?;
        let user1 = 62_101_956_i64;
        let user2 = 62_101_957_i64;

        let payload = NotifyPayload {
            title: "Multi Recipient".into(),
            content: "Content".into(),
            msg_type: "info".into(),
            level: "normal".into(),
            sender_id: None,
            recipient_ids: vec![user1, user2],
            extra_data: None,
            expired_at: None,
        };
        let _ = InternalNotifyService::send_notification(&db_arc, payload).await?;

        let unread1 = InternalNotifyService::get_unread_count(&db_arc, user1).await?;
        let unread2 = InternalNotifyService::get_unread_count(&db_arc, user2).await?;

        assert_eq!(unread1, 1);
        assert_eq!(unread2, 1);
        Ok(())
    }

    #[tokio::test]
    async fn test_get_notifications_only_unread() -> Result<(), Box<dyn std::error::Error>> {
        let db_arc = setup_db().await?;
        let user_id = 62_101_958_i64;


        let mut nids = vec![];
        for i in 0..2 {
            let payload = NotifyPayload {
                title: format!("N{}", i),
                content: "Content".into(),
                msg_type: "info".into(),
                level: "normal".into(),
                sender_id: None,
                recipient_ids: vec![user_id],
                extra_data: None,
                expired_at: None,
            };
            nids.push(InternalNotifyService::send_notification(&db_arc, payload).await?);
        }


        let first_nid = nids.first().ok_or("first notification id should exist")?;
        InternalNotifyService::mark_as_read(&db_arc, user_id, vec![*first_nid]).await?;


        let (unread_only, total) =
            InternalNotifyService::get_user_notifications(&db_arc, user_id, 1, 10, true).await?;
        assert_eq!(total, 1);
        assert_eq!(unread_only.len(), 1);
        let first_unread = unread_only
            .first()
            .ok_or("unread notification should exist")?;
        assert_eq!(first_unread.0.title, "N1");
        Ok(())
    }

    #[tokio::test]
    async fn test_notification_with_extra_data() -> Result<(), Box<dyn std::error::Error>> {
        let db_arc = setup_db().await?;
        let user_id = 62_101_959_i64;

        let extra = serde_json::json!({"action": "click", "url": "/path"});
        let payload = NotifyPayload {
            title: "With Extra".into(),
            content: "Content".into(),
            msg_type: "action".into(),
            level: "high".into(),
            sender_id: Some(62_101_960_i64),
            recipient_ids: vec![user_id],
            extra_data: Some(extra),
            expired_at: None,
        };
        let _ = InternalNotifyService::send_notification(&db_arc, payload).await?;

        let (notifications, _) =
            InternalNotifyService::get_user_notifications(&db_arc, user_id, 1, 10, false).await?;
        let first = notifications
            .first()
            .ok_or("notification with extra data should exist")?;
        assert_eq!(
            first.0.extra_data,
            Some(serde_json::json!({"action": "click", "url": "/path"}))
        );
        assert_eq!(first.0.msg_type, "action");
        assert_eq!(first.0.level, "high");
        Ok(())
    }

    #[tokio::test]
    async fn test_pagination() -> Result<(), Box<dyn std::error::Error>> {
        let db_arc = setup_db().await?;
        let user_id = 62_101_961_i64;


        for i in 0..5 {
            let payload = NotifyPayload {
                title: format!("Page {}", i),
                content: "Content".into(),
                msg_type: "info".into(),
                level: "normal".into(),
                sender_id: None,
                recipient_ids: vec![user_id],
                extra_data: None,
                expired_at: None,
            };
            let _ = InternalNotifyService::send_notification(&db_arc, payload).await?;
        }


        let (page1, total) =
            InternalNotifyService::get_user_notifications(&db_arc, user_id, 1, 2, false).await?;
        assert_eq!(total, 5);
        assert_eq!(page1.len(), 2);


        let (page2, _) =
            InternalNotifyService::get_user_notifications(&db_arc, user_id, 2, 2, false).await?;
        assert_eq!(page2.len(), 2);


        let (page3, _) =
            InternalNotifyService::get_user_notifications(&db_arc, user_id, 3, 2, false).await?;
        assert_eq!(page3.len(), 1);
        Ok(())
    }

    #[test]
    fn test_notify_payload_struct() {
        let user_id = 62_101_962_i64;
        let sender_id = 62_101_963_i64;

        let payload = NotifyPayload {
            title: "Title".to_string(),
            content: "Content".to_string(),
            msg_type: "system".to_string(),
            level: "warning".to_string(),
            sender_id: Some(sender_id),
            recipient_ids: vec![user_id],
            extra_data: Some(serde_json::json!({"key": "value"})),
            expired_at: Some(Utc::now()),
        };

        assert_eq!(payload.title, "Title");
        assert_eq!(payload.msg_type, "system");
        assert_eq!(payload.level, "warning");
        assert_eq!(payload.recipient_ids.len(), 1);
    }

    #[test]
    fn test_unread_count_key_format() -> Result<(), Box<dyn std::error::Error>> {
        let user_id = 62_101_964_i64;
        let key = InternalNotifyService::get_unread_count_key(user_id);
        assert_eq!(key, "notify:unread:62101964");
        Ok(())
    }
}
