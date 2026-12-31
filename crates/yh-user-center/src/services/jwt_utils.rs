use crate::models::Model;
use crate::services::BlacklistService;
use async_trait::async_trait;
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};
use std::sync::Arc;
use yh_api_middlewares::jwt_auth::{Claims, JwtAuthMiddleware, JwtConfig, UserStatusChecker};

async fn get_jwt_config() -> Result<JwtConfig, String> {
    let config = crate::config::get_user_center_config()
        .ok_or_else(|| "User center config is not initialized".to_string())?;
    let config_read = config.read().await;
    let user_config = &config_read.user_center;

    let access_key = crate::config::get_access_key()
        .await
        .ok_or_else(|| "user_center.access_token_secret is not ready".to_string())?;
    let refresh_key = crate::config::get_refresh_key()
        .await
        .ok_or_else(|| "user_center.refresh_token_secret is not ready".to_string())?;
    let access_key = Arc::<[u8]>::from(access_key.as_slice());
    let refresh_key = Arc::<[u8]>::from(refresh_key.as_slice());
    Ok(JwtConfig::new(
        user_config.get_jwt_header(),
        user_config.get_token_prefix(),
        access_key,
        refresh_key,
    ))
}

async fn get_expires_config() -> (usize, usize) {
    let manager = yh_config_infra::config_require_manager!(
        crate::config::get_user_center_config_manager(),
        "user_center"
    );
    let config_arc = manager.get_config_arc();
    let read = config_arc.read().await;
    let uc = &read.user_center;
    (
        uc.get_access_token_expires_in() as usize,
        uc.get_refresh_token_expires_in() as usize,
    )
}
pub struct AppUserStatusChecker {
    pub db: Arc<DatabaseConnection>,
}
#[async_trait]
impl UserStatusChecker for AppUserStatusChecker {
    async fn check_user_status(&self, user_id: &str) -> Result<String, String> {

        if BlacklistService::check_blacklist(self.db.as_ref(), "user_id", user_id)
            .await
            .map_err(|e| format!("Blacklist check failed: {}", e))?
        {
            return Ok("banned".to_string());
        }
        Ok("active".to_string())
    }
}

pub struct JwtUtils;
impl JwtUtils {

    pub async fn check_token(token_type: &str, token: &str) -> Result<Claims, String> {
        let config = get_jwt_config().await?;
        let is_refresh = token_type == "refresh";
        let jwt_middleware = JwtAuthMiddleware::new(config);
        jwt_middleware.validate_token(token, is_refresh)
    }

    pub async fn generate_token(claims: &Claims, token_type: &str) -> Result<String, String> {
        let config = get_jwt_config().await?;
        let is_refresh = token_type == "refresh";
        let jwt_middleware = JwtAuthMiddleware::new(config);
        jwt_middleware.generate_token(claims, is_refresh)
    }
    pub async fn get_two_token(
        db: &DatabaseConnection,
        user: &crate::models::Model,
        client_id: &str,
        session_id: &str,
        access_expires_in: usize,
        refresh_expires_in: usize,
    ) -> Result<super::JwtTokens, String> {
        let sub_arc: Arc<str> = Arc::from(user.id.to_string().as_str());
        let username_arc: Arc<str> = Arc::from(user.username.as_str());
        let status_arc: Arc<str> = Arc::from(user.status.as_str());
        let role_id = user.role_id;

        if BlacklistService::check_blacklist(db, "user_id", &sub_arc)
            .await
            .map_err(|e| format!("Blacklist check failed for user_id: {}", e))?
        {
            return Err("User ID is in blacklist".to_string());
        }
        if BlacklistService::check_blacklist(db, "client_id", client_id)
            .await
            .map_err(|e| format!("Blacklist check failed for client_id: {}", e))?
        {
            return Err("Client ID is in blacklist".to_string());
        }
        if status_arc.as_ref() == "banned" {
            return Err("Account is banned".to_string());
        }
        let now = chrono::Utc::now().timestamp() as usize;
        let access_claims = Claims {
            sub: Arc::clone(&sub_arc),
            client_id: client_id.into(),
            sid: session_id.into(),
            role_id,
            username: Arc::clone(&username_arc),
            status: Arc::clone(&status_arc),
            typ: "access".into(),
            exp: (now + access_expires_in) as i64,
            iat: now as i64,
        };
        let refresh_claims = Claims {
            sub: sub_arc,
            client_id: client_id.into(),
            sid: session_id.into(),
            role_id,
            username: username_arc,
            status: status_arc,
            typ: "refresh".into(),
            exp: (now + refresh_expires_in) as i64,
            iat: now as i64,
        };
        let access_token = Self::generate_token(&access_claims, "access").await?;
        let refresh_token = Self::generate_token(&refresh_claims, "refresh").await?;
        Ok(super::JwtTokens {
            access_token,
            refresh_token,
            token_type: "Bearer".to_string(),
            at_expires_in: access_expires_in as i64,
            rt_expires_in: refresh_expires_in as i64,
        })
    }
    pub async fn refresh_access_token_with_blacklist(
        db: &DatabaseConnection,
        refresh_token: &str,
    ) -> Result<super::JwtTokens, String> {
        let claims = Self::check_token("refresh", refresh_token).await?;
        if claims.typ.as_ref() != "refresh" {
            return Err("Invalid refresh token type".to_string());
        }
        if let Some(session) =
            crate::services::SessionService::get_session(db, &claims.sub, &claims.sid)
                .await
                .map_err(|e| e.to_string())?
        {
            let expires_at = chrono::DateTime::parse_from_rfc3339(&session.expires_at)
                .map_err(|e| format!("Failed to parse session expiry: {}", e))?
                .naive_utc();
            if expires_at < chrono::Utc::now().naive_utc() {
                return Err("Session has expired".to_string());
            }
        } else {
            return Err("Session does not exist or has expired".to_string());
        }
        let user_id = crate::utils::parse_user_id(&claims.sub)
            .map_err(|e| format!("Invalid user ID in token: {}", e))?;
        let user: Model = crate::models::Entity::find_by_id(user_id)
            .filter(crate::models::Column::DeletedAt.is_null())
            .one(db)
            .await
            .map_err(|e| format!("Database error: {}", e))?
            .ok_or_else(|| "User not found or deleted".to_string())?;
        let (access_expires_in, refresh_expires_in) = get_expires_config().await;
        Self::get_two_token(
            db,
            &user,
            &claims.client_id,
            &claims.sid,
            access_expires_in,
            refresh_expires_in,
        )
        .await
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{UserManagerAppConfig, init_user_center_config};
    #[tokio::test]
    async fn test_jwt_token_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
        let tmp_dir = std::env::temp_dir();
        let config_path = tmp_dir
            .join("jwt_test_config.yml")
            .to_str()
            .ok_or("invalid path")?
            .to_string();
        let mut cfg = UserManagerAppConfig::default();
        cfg.user_center.access_token_secret =
            Some(Arc::from("my-very-long-secret-key-at-least-32-bytes-long"));
        cfg.user_center.refresh_token_secret = Some(Arc::from(
            "another-very-long-secret-key-at-least-32-bytes-long",
        ));
        cfg.user_center.jwt_header = Some(Arc::from("Authorization"));
        cfg.user_center.token_prefix = Some(Arc::from("Bearer "));
        cfg.user_center.enable_registration = Some(true);
        cfg.user_center.enable_mobile_auth = Some(false);
        cfg.user_center.enable_email_auth = Some(false);
        let yaml = yh_config_infra::format::serialize_yaml(
            &serde_json::to_value(&cfg)?,
        )
        .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
        tokio::fs::write(&config_path, yaml).await?;

        init_user_center_config(&config_path).await?;
        let now = chrono::Utc::now().timestamp();
        let claims = Claims {
            sub: "user-123".into(),
            client_id: "client-abc".into(),
            sid: "session-xyz".into(),
            role_id: 100,
            username: "testuser".into(),
            status: "active".into(),
            typ: "access".into(),
            exp: now + 3600,
            iat: now,
        };
        let token = JwtUtils::generate_token(&claims, "access").await?;
        assert!(!token.is_empty());
        let decoded_claims = JwtUtils::check_token("access", &token).await?;
        assert_eq!(decoded_claims.sub.as_ref(), claims.sub.as_ref());
        assert_eq!(decoded_claims.username.as_ref(), claims.username.as_ref());
        assert_eq!(decoded_claims.role_id, 100);
        assert_eq!(decoded_claims.status.as_ref(), "active");
        Ok(())
    }

    #[tokio::test]
    async fn test_refresh_token_cannot_be_validated_as_access_token()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp_dir = std::env::temp_dir();
        let config_path = tmp_dir
            .join("jwt_test_config_2.yml")
            .to_str()
            .ok_or("invalid path")?
            .to_string();
        let mut cfg = UserManagerAppConfig::default();
        cfg.user_center.access_token_secret =
            Some(Arc::from("my-very-long-secret-key-at-least-32-bytes-long"));
        cfg.user_center.refresh_token_secret = Some(Arc::from(
            "another-very-long-secret-key-at-least-32-bytes-long",
        ));
        cfg.user_center.jwt_header = Some(Arc::from("Authorization"));
        cfg.user_center.token_prefix = Some(Arc::from("Bearer "));
        cfg.user_center.enable_registration = Some(true);
        cfg.user_center.enable_mobile_auth = Some(false);
        cfg.user_center.enable_email_auth = Some(false);
        let yaml = yh_config_infra::format::serialize_yaml(
            &serde_json::to_value(&cfg)?,
        )
        .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
        tokio::fs::write(&config_path, yaml).await?;
        init_user_center_config(&config_path).await?;

        let now = chrono::Utc::now().timestamp();
        let claims = Claims {
            sub: "user-123".into(),
            client_id: "client-abc".into(),
            sid: "session-xyz".into(),
            role_id: 100,
            username: "testuser".into(),
            status: "active".into(),
            typ: "refresh".into(),
            exp: now + 3600,
            iat: now,
        };

        let token = JwtUtils::generate_token(&claims, "refresh").await?;
        let result = JwtUtils::check_token("access", &token).await;
        assert!(result.is_err());
        Ok(())
    }
}
