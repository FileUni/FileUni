use sha2::{Digest, Sha256};
use yh_config_infra::aead::{ENC_V1_PREFIX, decrypt_if_encrypted, encrypt_to_string_v1};

async fn derive_encryption_key() -> Result<Option<[u8; 32]>, String> {
    let Some(cfg_arc) = crate::config::get_externalize_net_config() else {
        return Ok(None);
    };
    let cfg = cfg_arc.read().await;
    let key = cfg
        .externalize_net
        .encryption_key
        .as_ref()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    let Some(key) = key else {
        return Ok(None);
    };
    let digest = Sha256::digest(key.as_bytes());
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    Ok(Some(out))
}

pub async fn encrypt_for_storage(value: &str) -> Result<String, String> {
    if value.trim().is_empty() {
        return Ok(value.to_string());
    }
    if value.trim_start().starts_with(ENC_V1_PREFIX) {
        return Ok(value.to_string());
    }
    match derive_encryption_key().await? {
        Some(key) => encrypt_to_string_v1(value, &key),
        None => Ok(value.to_string()),
    }
}

pub async fn decrypt_for_runtime(value: &str) -> Result<String, String> {
    if !value.trim_start().starts_with(ENC_V1_PREFIX) {
        return Ok(value.to_string());
    }
    let key = derive_encryption_key().await?.ok_or_else(|| {
        "externalize_net.encryption_key is required for encrypted value".to_string()
    })?;
    decrypt_if_encrypted(value, &key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
        match result {
            Ok(v) => v,
            Err(e) => panic!("{}: {}", context, e),
        }
    }

    #[tokio::test]
    async fn encrypt_for_storage_matches_runtime_key_state() {
        let input = "plain";
        let out = must_ok(encrypt_for_storage(input).await, "encrypt should succeed");
        let key = must_ok(
            derive_encryption_key().await,
            "derive_encryption_key should succeed",
        );
        if key.is_some() {
            assert!(out.starts_with(ENC_V1_PREFIX));
        } else {
            assert_eq!(out, input);
        }
    }

    #[tokio::test]
    async fn decrypt_plaintext_without_config_works() {
        let input = "plain";
        let out = must_ok(decrypt_for_runtime(input).await, "decrypt should succeed");
        assert_eq!(out, input);
    }

    #[tokio::test]
    async fn decrypt_encrypted_requires_matching_runtime_key() {
        let runtime_key = must_ok(
            derive_encryption_key().await,
            "derive_encryption_key should succeed",
        );
        if let Some(key) = runtime_key {
            let encrypted = must_ok(
                yh_config_infra::aead::encrypt_to_string_v1("secret", &key),
                "encrypt helper should succeed",
            );
            let output = must_ok(
                decrypt_for_runtime(&encrypted).await,
                "decrypt should succeed with runtime key",
            );
            assert_eq!(output, "secret");
        } else {
            let key = [9u8; 32];
            let encrypted = must_ok(
                yh_config_infra::aead::encrypt_to_string_v1("secret", &key),
                "encrypt helper should succeed",
            );
            let err = match decrypt_for_runtime(&encrypted).await {
                Ok(_) => panic!("decrypt must fail without config key"),
                Err(e) => e,
            };
            assert!(err.contains("encryption_key"));
        }
    }
}
