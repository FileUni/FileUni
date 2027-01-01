use crate::models::*;
use crate::password_policy;
use crate::services::BlacklistService;
use sea_orm::{ActiveModelTrait, DatabaseConnection, EntityTrait, Set, TransactionTrait};
use yh_console_log::yhlog;
use yh_database::DbResult;
use yh_fast_kv_storage_hub::api::{del, hdel, hgetall};
pub struct UserDeleteService;
impl UserDeleteService {
    pub async fn soft_delete_user(
        db: &DatabaseConnection,
        id: i64,
        operator_username: Option<&str>,
    ) -> DbResult<bool> {
        let op_user = operator_username.map(|s| s.to_string());
        db.transaction::<_, bool, sea_orm::DbErr>(move |txn| {
            Box::pin(async move {
                if let Some(user) = Entity::find_by_id(id).one(txn).await? {
                    if user.deleted_at.is_some() {
                        yhlog("warn", "User is already deleted");
                        return Ok(false);
                    }
                    let mut active_user: ActiveModel = user.into();
                    active_user.deleted_at = Set(Some(chrono::Utc::now().into()));
                    active_user.update(txn).await?;

                    let user_id_str = id.to_string();
                    let _ = BlacklistService::add_to_blacklist(
                        txn,
                        "blacklist",
                        "user_id",
                        &user_id_str,
                        id,
                        Some("User soft deleted by admin"),
                        None,
                    )
                    .await?;
                    let operator = op_user.as_deref().unwrap_or("unknown");
                    yhlog(
                        "audit",
                        &format!(
                            "ADMIN_SOFT_DELETE | target_user_id: {} | operator: {}",
                            id, operator
                        ),
                    );
                    Ok(true)
                } else {
                    yhlog("warn", "User not found, delete failed");
                    Ok(false)
                }
            })
        })
        .await
        .map_err(|e| match e {
            sea_orm::TransactionError::Connection(e) => e,
            sea_orm::TransactionError::Transaction(e) => e,
        })
    }
    pub async fn delete_account(
        db: &DatabaseConnection,
        id: i64,
        password: &str,
    ) -> DbResult<bool> {
        yhlog("info", &format!("Delete account request, ID: {}", id));
        let user = Entity::find_by_id(id).one(db).await?;
        let Some(user) = user else {
            yhlog("warn", "User not found, account deletion failed");
            return Ok(false);
        };
        if user.deleted_at.is_some() {
            yhlog("warn", "User account is already deleted");
            return Ok(false);
        }
        if !password_policy::verify_frontend_password_digest(password, user.password_type, &user.password_hash)
            .await
            .map_err(|e| sea_orm::DbErr::Custom(format!("Password verification failed: {}", e)))?
            .valid
        {
            yhlog("warn", "Password verification failed for account deletion");
            return Ok(false);
        }
        let user_id_str = id.to_string();
        let _ = Self::cleanup_user_data(&user_id_str).await.map_err(|e| {
            yhlog("warn", &format!("Failed to cleanup user data: {}", e));
        });
        db.transaction::<_, bool, sea_orm::DbErr>(|txn| {
            Box::pin(async move {
                let mut active_user: ActiveModel = user.into();
                active_user.deleted_at = Set(Some(chrono::Utc::now().into()));
                active_user.update(txn).await?;

                let _ = BlacklistService::add_to_blacklist(
                    txn,
                    "blacklist",
                    "user_id",
                    &user_id_str,
                    id,
                    Some("User account deleted by user"),
                    None,
                )
                .await?;
                yhlog("info", "User account deleted successfully");
                Ok(true)
            })
        })
        .await
        .map_err(|e| match e {
            sea_orm::TransactionError::Connection(e) => e,
            sea_orm::TransactionError::Transaction(e) => e,
        })
    }
    async fn cleanup_user_data(user_id: &str) -> Result<(), Box<dyn std::error::Error>> {
        yhlog(
            "info",
            &format!("Cleaning up user manager data for user: {}", user_id),
        );
        Self::cleanup_user_sessions(user_id).await?;
        Self::cleanup_user_blacklist(user_id).await?;
        Self::cleanup_user_cache(user_id).await?;
        yhlog(
            "info",
            &format!("User manager data cleanup completed for user: {}", user_id),
        );
        Ok(())
    }
    async fn cleanup_user_sessions(user_id: &str) -> Result<(), Box<dyn std::error::Error>> {
        let sessions_key = format!("yh:sessions:user:{}", user_id);
        let all_sessions: std::collections::HashMap<String, bytes::Bytes> =
            hgetall(&sessions_key).await.map_err(|e| {
                let msg = format!(
                    "Failed to list sessions for cleanup (user_id={}): {}",
                    user_id, e
                );
                yhlog("warn", &msg);
                std::io::Error::other(msg)
            })?;
        for (session_id, _) in all_sessions {
            let _ = hdel(&sessions_key, &session_id).await;
        }
        yhlog("info", &format!("Cleaned up sessions for user {}", user_id));
        Ok(())
    }
    async fn cleanup_user_blacklist(user_id: &str) -> Result<(), Box<dyn std::error::Error>> {
        let _ =
            BlacklistService::remove_from_blacklist_cache("blacklist", "user_id", user_id).await;
        let _ =
            BlacklistService::remove_from_blacklist_cache("high_risk", "user_id", user_id).await;
        yhlog(
            "info",
            &format!("Cleaned up blacklist cache fields for user {}", user_id),
        );
        Ok(())
    }
    async fn cleanup_user_cache(user_id: &str) -> Result<(), Box<dyn std::error::Error>> {

        let cache_keys = [
            format!("yh:user:{}", user_id),
            format!("yh:user:by_id:{}", user_id),
        ];
        for key in &cache_keys {
            let _ = del(key).await;
        }
        yhlog(
            "info",
            &format!("Cleaned up cache entries for user {}", user_id),
        );
        Ok(())
    }
}
