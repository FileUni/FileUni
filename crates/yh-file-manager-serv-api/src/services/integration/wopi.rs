use crate::config::FileManagerConfigManager;
use hmac::{Hmac, Mac};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
type HmacSha256 = Hmac<Sha256>;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WopiToken {
    pub file_path: String,
    pub user_id: String,
    pub role_id: String,
    pub pool_name: String,
    pub can_write: bool,
    pub exp: u64,
    pub nonce: u64,
}
#[derive(Clone)]
pub struct WopiService {
    config_manager: Arc<FileManagerConfigManager>,
}
impl WopiService {
    pub fn new(config_manager: Arc<FileManagerConfigManager>) -> Self {
        Self { config_manager }
    }

    pub async fn get_config(&self) -> crate::config::ExternalAppsConfig {
        self.config_manager.get_external_apps_config().await
    }

    pub fn get_config_arc(
        &self,
    ) -> Arc<tokio::sync::RwLock<Arc<crate::config::FileManagerAppConfig>>> {
        self.config_manager.get_config_arc()
    }


    pub async fn generate_token(
        &self,
        user_id: &str,
        role_id: &str,
        pool_name: &str,
        file_path: &str,
        can_write: bool,
    ) -> Result<String, String> {


        let secret = self.config_manager.get_binary_download_token_key().await?;

        let expire_minutes = 30;
        let start = SystemTime::now();
        let since_the_epoch = start
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?;
        let exp = since_the_epoch.as_secs() + (expire_minutes * 60);
        let nonce = rand::thread_rng().next_u64();
        let token_data = WopiToken {
            file_path: file_path.to_string(),
            user_id: user_id.to_string(),
            role_id: role_id.to_string(),
            pool_name: pool_name.to_string(),
            can_write,
            exp,
            nonce,
        };
        let json = serde_json::to_string(&token_data).map_err(|e| e.to_string())?;
        let mut mac = HmacSha256::new_from_slice(&secret).map_err(|e| e.to_string())?;
        mac.update(json.as_bytes());
        let result = mac.finalize();
        let signature = base64::Engine::encode(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD,
            result.into_bytes(),
        );

        let payload = base64::Engine::encode(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD,
            json.as_bytes(),
        );
        Ok(format!("{}.{}", payload, signature))
    }

    pub async fn validate_token(&self, token_str: &str) -> Result<WopiToken, String> {
        let secret = self.config_manager.get_binary_download_token_key().await?;
        let (payload_b64, signature) = token_str
            .split_once('.')
            .ok_or_else(|| "Invalid token format".to_string())?;
        let payload_bytes = base64::Engine::decode(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD,
            payload_b64,
        )
        .map_err(|e| format!("Base64 decode failed: {}", e))?;
        let json =
            String::from_utf8(payload_bytes).map_err(|e| format!("UTF8 decode failed: {}", e))?;
        let mut mac = HmacSha256::new_from_slice(&secret).map_err(|e| e.to_string())?;
        mac.update(json.as_bytes());
        let expected_sig = base64::Engine::encode(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD,
            mac.finalize().into_bytes(),
        );
        if signature != expected_sig {
            return Err("Invalid signature".to_string());
        }
        let token: WopiToken =
            serde_json::from_str(&json).map_err(|e| format!("JSON parse failed: {}", e))?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| format!("Clock error: {}", e))?
            .as_secs();
        if now > token.exp {
            return Err("Token expired".to_string());
        }
        Ok(token)
    }
}
