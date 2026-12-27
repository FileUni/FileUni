use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::Sha256;
use std::time::{SystemTime, UNIX_EPOCH};
use yh_fast_kv_storage_hub::api::incr;
type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FileDownloadToken {
    pub user_id: String,
    pub role_id: String,
    pub pool_name: String,
    pub file_path: String,
    pub expire_time: u64,
    pub nonce: u64,
    pub issued_at: u64,
    pub signature: String,
}


pub fn generate_file_download_token(
    user_id: &str,
    role_id: &str,
    pool_name: &str,
    file_path: &str,
    key: &[u8],
    expire_minutes: u64,
) -> Result<String, Box<dyn std::error::Error>> {
    let current_time = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let expire_time = current_time + (expire_minutes * 60);

    let nonce = rand::thread_rng().next_u64();

    let mut token_data = FileDownloadToken {
        user_id: user_id.to_string(),
        role_id: role_id.to_string(),
        pool_name: pool_name.to_string(),
        file_path: file_path.to_string(),
        expire_time,
        nonce,
        issued_at: current_time,
        signature: String::new(),
    };

    let json_data = serde_json::to_string(&token_data)?;

    let mut mac = HmacSha256::new_from_slice(key)?;
    mac.update(json_data.as_bytes());
    let auth_code = mac.finalize().into_bytes();
    let auth_code_b64 =
        base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, auth_code);
    token_data.signature = auth_code_b64;
    let final_json = serde_json::to_string(&token_data)?;

    let token = base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        final_json.as_bytes(),
    );
    Ok(token)
}


pub async fn verify_file_download_token(
    token: &str,
    key: &[u8],
) -> Result<FileDownloadToken, Box<dyn std::error::Error>> {
    let decoded_data =
        base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, token)?;
    let json_data = String::from_utf8(decoded_data)?;
    let mut token_data: FileDownloadToken = serde_json::from_str(&json_data)?;
    let signature = std::mem::take(&mut token_data.signature);
    let raw_json = serde_json::to_string(&token_data)?;

    let mut mac = HmacSha256::new_from_slice(key)?;
    mac.update(raw_json.as_bytes());
    let expected_auth = mac.finalize().into_bytes();
    let expected_auth_b64 = base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        expected_auth,
    );
    if expected_auth_b64 != signature {
        return Err("Token authentication failed".into());
    }
    token_data.signature = signature;

    let current_time = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    if current_time > token_data.expire_time {
        return Err("Token has expired".into());
    }

    if !check_token_usage(&token_data.signature).await? {
        return Err("Token use limit exceeded".into());
    }

    if token_data.file_path.contains("..") || token_data.file_path.starts_with('/') {
        return Err("Invalid file path in token".into());
    }

    if current_time - token_data.issued_at > 24 * 60 * 60 {
        return Err("Token is too old".into());
    }
    Ok(token_data)
}

async fn check_token_usage(signature: &str) -> Result<bool, Box<dyn std::error::Error>> {
    let usage_key = format!("yh:down_token:usage:{}", signature);

    let (max_use, expire_minutes) = if let Some(config) = crate::config::get_file_manager_config() {
        let read_guard = config.read().await;
        let cfg = &read_guard.file_manager_api;

        (
            cfg.down_token_max_use.unwrap_or(10),
            cfg.file_download_token_expire_minutes.unwrap_or(60),
        )
    } else {
        (10, 60)
    };
    let count = incr(&usage_key).await?;
    if count == 1 {
        let _ = yh_fast_kv_storage_hub::api::expire(&usage_key, expire_minutes * 60).await;
    }
    Ok(count <= max_use as i64)
}


pub async fn is_file_download_token_valid(token: &str, key: &[u8]) -> bool {
    verify_file_download_token(token, key).await.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get_test_key() -> &'static [u8] {
        b"test_key_12345678901234567890"
    }


    #[test]
    fn test_generate_token_basic() {
        let result = generate_file_download_token(
            "user123",
            "role1",
            "pool1",
            "folder/file.txt",
            get_test_key(),
            60,
        );
        assert!(matches!(result, Ok(token) if !token.is_empty()));
    }

    #[test]
    fn test_generate_token_different_paths() {
        let result1 = generate_file_download_token(
            "user1",
            "role1",
            "pool1",
            "file1.txt",
            get_test_key(),
            60,
        );
        let result2 = generate_file_download_token(
            "user1",
            "role1",
            "pool1",
            "file2.txt",
            get_test_key(),
            60,
        );

        assert!(result1.is_ok());
        assert!(result2.is_ok());

        assert!(matches!((result1, result2), (Ok(token1), Ok(token2)) if token1 != token2));
    }

    #[test]
    fn test_generate_token_different_users() {
        let result1 =
            generate_file_download_token("user1", "role1", "pool1", "file.txt", get_test_key(), 60);
        let result2 =
            generate_file_download_token("user2", "role1", "pool1", "file.txt", get_test_key(), 60);

        assert!(result1.is_ok());
        assert!(result2.is_ok());

        assert!(matches!((result1, result2), (Ok(token1), Ok(token2)) if token1 != token2));
    }

    #[test]
    fn test_generate_token_different_expiry() {
        let result1 =
            generate_file_download_token("user1", "role1", "pool1", "file.txt", get_test_key(), 60);
        let result2 = generate_file_download_token(
            "user1",
            "role1",
            "pool1",
            "file.txt",
            get_test_key(),
            120,
        );

        assert!(result1.is_ok());
        assert!(result2.is_ok());

        assert!(matches!((result1, result2), (Ok(token1), Ok(token2)) if token1 != token2));
    }

    #[test]
    fn test_generate_token_unique_nonces() {

        let result1 =
            generate_file_download_token("user1", "role1", "pool1", "file.txt", get_test_key(), 60);
        let result2 =
            generate_file_download_token("user1", "role1", "pool1", "file.txt", get_test_key(), 60);
        assert!(matches!((result1, result2), (Ok(token1), Ok(token2)) if token1 != token2));
    }


    #[test]
    fn test_token_is_base64_encoded() {
        let token_result =
            generate_file_download_token("user1", "role1", "pool1", "file.txt", get_test_key(), 60);
        assert!(matches!(
            token_result,
            Ok(token) if base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, &token).is_ok()
        ));
    }

    #[test]
    fn test_token_contains_signature() {
        let token_result =
            generate_file_download_token("user1", "role1", "pool1", "file.txt", get_test_key(), 60);
        assert!(matches!(
            token_result
                .and_then(|token| {
                    base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, &token)
                        .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })
                })
                .and_then(|decoded| String::from_utf8(decoded).map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })),
            Ok(json_str) if json_str.contains("\"signature\"")
        ));
    }


    #[test]
    fn test_generate_token_empty_user_id() {
        let result =
            generate_file_download_token("", "role1", "pool1", "file.txt", get_test_key(), 60);
        assert!(result.is_ok());
    }

    #[test]
    fn test_generate_token_empty_file_path() {
        let result =
            generate_file_download_token("user1", "role1", "pool1", "", get_test_key(), 60);
        assert!(result.is_ok());
    }

    #[test]
    fn test_generate_token_special_characters_in_path() {
        let result = generate_file_download_token(
            "user1",
            "role1",
            "pool1",
            "folder/sub-folder/file name (1).txt",
            get_test_key(),
            60,
        );
        assert!(result.is_ok());
    }

    #[test]
    fn test_generate_token_unicode_in_path() {
        let result = generate_file_download_token(
            "user1",
            "role1",
            "pool1",
            "文档/文件.txt",
            get_test_key(),
            60,
        );
        assert!(result.is_ok());
    }

    #[test]
    fn test_generate_token_zero_expiry() {
        let result =
            generate_file_download_token("user1", "role1", "pool1", "file.txt", get_test_key(), 0);
        assert!(result.is_ok());
    }

    #[test]
    fn test_generate_token_long_expiry() {
        let result = generate_file_download_token(
            "user1",
            "role1",
            "pool1",
            "file.txt",
            get_test_key(),
            10080,
        );
        assert!(result.is_ok());
    }


    #[test]
    fn test_generate_token_different_keys() {
        let key1 = b"test_key_12345678901234567890";
        let key2 = b"different_key_12345678901234";

        let result1 = generate_file_download_token("user1", "role1", "pool1", "file.txt", key1, 60);
        let result2 = generate_file_download_token("user1", "role1", "pool1", "file.txt", key2, 60);


        assert!(matches!((result1, result2), (Ok(token1), Ok(token2)) if token1 != token2));
    }


    #[test]
    fn test_file_download_token_serialization() {
        let token = FileDownloadToken {
            user_id: "user123".to_string(),
            role_id: "role1".to_string(),
            pool_name: "pool1".to_string(),
            file_path: "folder/file.txt".to_string(),
            expire_time: 1234567890,
            nonce: 987654321,
            issued_at: 1234567830,
            signature: "test_signature".to_string(),
        };

        let json_result = serde_json::to_string(&token);
        assert!(matches!(
            json_result
                .as_ref()
                .ok()
                .and_then(|json| serde_json::from_str::<FileDownloadToken>(json).ok()),
            Some(decoded) if decoded.user_id == "user123" && decoded.signature == "test_signature"
        ));
    }

    #[test]
    fn test_file_download_token_deserialization() {
        let json = r#"{
            "user_id": "user1",
            "role_id": "role1",
            "pool_name": "pool1",
            "file_path": "file.txt",
            "expire_time": 9999999999,
            "nonce": 12345,
            "issued_at": 1000000000,
            "signature": "abc123"
        }"#;

        let token_result: Result<FileDownloadToken, _> = serde_json::from_str(json);
        assert!(matches!(
            token_result,
            Ok(token)
                if token.user_id == "user1"
                    && token.role_id == "role1"
                    && token.pool_name == "pool1"
                    && token.file_path == "file.txt"
                    && token.expire_time == 9999999999
                    && token.nonce == 12345
                    && token.issued_at == 1000000000
                    && token.signature == "abc123"
        ));
    }
}
