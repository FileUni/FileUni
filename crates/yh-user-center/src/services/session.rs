use crate::models::UserSession;
use sea_orm::DatabaseConnection;
use yh_console_log::yhlog;
use yh_database::DbResult;
use yh_fast_kv_storage_hub::api::{hdel, hget, hgetall, hset};
pub struct SessionService;
pub struct SessionMetadata<'a> {
    pub client_id: &'a str,
    pub ip_address: Option<&'a str>,
    pub user_agent: Option<&'a str>,
}
impl SessionService {
    async fn fetch_all_sessions(
        sessions_key: &str,
    ) -> DbResult<std::collections::HashMap<String, bytes::Bytes>> {
        hgetall(sessions_key)
            .await
            .map_err(|e| sea_orm::DbErr::Custom(format!("Cache error: {}", e)))
    }

    pub async fn get_session(
        _db: &DatabaseConnection,
        user_id: &str,
        session_id: &str,
    ) -> DbResult<Option<UserSession>> {
        let sessions_key = format!("yh:sessions:user:{}", user_id);
        match hget(&sessions_key, session_id).await {
            Ok(Some(data)) => match serde_json::from_slice::<UserSession>(&data) {
                Ok(session) => Ok(Some(session)),
                Err(e) => {
                    yhlog("error", &format!("Failed to parse session data: {}", e));
                    Ok(None)
                }
            },
            Ok(None) => Ok(None),
            Err(e) => Err(sea_orm::DbErr::Custom(format!("Cache error: {}", e))),
        }
    }
    pub async fn get_user_sessions(
        _db: &DatabaseConnection,
        user_id: &str,
        current_session_id: Option<&str>,
    ) -> DbResult<(Vec<UserSession>, u64, u64, bool)> {
        let max_devices = {
            let config_manager = yh_config_infra::config_require_manager!(
                crate::config::get_user_center_config_manager(),
                "user_center"
            );
            let config_arc = config_manager.get_config_arc();
            let config_read = config_arc.read().await;
            config_read.user_center.get_max_devices()
        };
        let sessions_key = format!("yh:sessions:user:{}", user_id);
        let all_sessions = Self::fetch_all_sessions(&sessions_key).await?;
        let mut sessions = Vec::new();
        for (session_id, session_json) in all_sessions {
            if let Ok(mut user_session) = serde_json::from_slice::<UserSession>(&session_json) {
                user_session.is_current =
                    current_session_id.is_some_and(|id| id == user_session.id);
                sessions.push(user_session);
            } else {
                let _ = hdel(&sessions_key, &session_id).await;
            }
        }
        sessions.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        let total = sessions.len() as u64;
        Ok((sessions, total, max_devices, total < max_devices))
    }

    pub async fn create_session(
        _db: &DatabaseConnection,
        user_id: &str,
        session_id: &str,
        metadata: SessionMetadata<'_>,
        max_devices: u64,
        session_ttl: u64,
    ) -> DbResult<bool> {
        let sessions_key = format!("yh:sessions:user:{}", user_id);

        let all_sessions = Self::fetch_all_sessions(&sessions_key).await?;
        let mut active_count = 0;
        let now_utc = chrono::Utc::now();
        for (sid, json_data) in all_sessions {
            if let Ok(session) = serde_json::from_slice::<UserSession>(&json_data) {

                if let Ok(expires_at) = chrono::DateTime::parse_from_rfc3339(&session.expires_at) {
                    if expires_at > now_utc {
                        active_count += 1;
                    } else {

                        let _ = hdel(&sessions_key, &sid).await;
                    }
                }
            } else {

                let _ = hdel(&sessions_key, &sid).await;
            }
        }

        if active_count >= max_devices {
            return Err(sea_orm::DbErr::Custom(format!(
                "{}: Maximum device limit exceeded (Active: {}, Max: {})",
                crate::consts::ERR_MAX_DEVICES_EXCEEDED,
                active_count,
                max_devices
            )));
        }

        let now = chrono::Utc::now();
        let user_session = UserSession {
            id: session_id.to_string(),
            user_id: user_id.to_string(),
            client_id: metadata.client_id.to_string(),
            device_name: Some(match metadata.user_agent {
                Some(v) => v.to_string(),
                None => "Unknown".to_string(),
            }),
            ip_address: metadata.ip_address.map(|s| s.to_string()),
            user_agent: metadata.user_agent.map(|s| s.to_string()),
            is_current: true,
            created_at: now.to_rfc3339(),
            last_accessed_at: now.to_rfc3339(),
            expires_at: (now + chrono::Duration::seconds(session_ttl as i64)).to_rfc3339(),
        };

        let json = match serde_json::to_vec(&user_session) {
            Ok(v) => v,
            Err(e) => {
                return Err(sea_orm::DbErr::Custom(format!(
                    "Failed to serialize session payload: {}",
                    e
                )));
            }
        };

        hset(&sessions_key, session_id, json.into(), Some(session_ttl))
            .await
            .map_err(|e| sea_orm::DbErr::Custom(format!("Cache error: {}", e)))?;
        yhlog(
            "info",
            &format!(
                "Created session {} with {}s subkey TTL",
                session_id, session_ttl
            ),
        );
        Ok(true)
    }


    pub async fn delete_session(
        _db: &DatabaseConnection,
        user_id: &str,
        session_id: &str,
    ) -> DbResult<bool> {
        let sessions_key = format!("yh:sessions:user:{}", user_id);
        hdel(&sessions_key, session_id)
            .await
            .map_err(|e| sea_orm::DbErr::Custom(format!("Cache error: {}", e)))?;
        Ok(true)
    }

    pub async fn cleanup_expired_sessions(_user_id: &str) -> DbResult<u64> {
        Ok(0)
    }
    pub async fn batch_delete_sessions(
        db: &DatabaseConnection,
        user_id: &str,
        session_ids: &[String],
    ) -> DbResult<u64> {
        let mut count = 0;
        for id in session_ids {
            if Self::delete_session(db, user_id, id).await? {
                count += 1;
            }
        }
        Ok(count)
    }
}
