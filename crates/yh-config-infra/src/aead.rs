use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit},
};
use base64::{Engine, engine::general_purpose};

pub const ENC_V1_PREFIX: &str = "enc:v1:";

pub fn encrypt_to_string_v1(plaintext: &str, key: &[u8; 32]) -> Result<String, String> {
    let cipher =
        Aes256Gcm::new_from_slice(key).map_err(|_| "invalid encryption key".to_string())?;

    let nonce_bytes: [u8; 12] = rand::random();
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_bytes())
        .map_err(|_| "encryption failed".to_string())?;
    let mut out = Vec::with_capacity(12 + ciphertext.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(format!(
        "{}{}",
        ENC_V1_PREFIX,
        general_purpose::STANDARD.encode(&out)
    ))
}

pub fn decrypt_from_string_v1(encrypted: &str, key: &[u8; 32]) -> Result<String, String> {
    let cipher =
        Aes256Gcm::new_from_slice(key).map_err(|_| "invalid encryption key".to_string())?;
    let raw = encrypted
        .strip_prefix(ENC_V1_PREFIX)
        .ok_or_else(|| "ciphertext prefix mismatch".to_string())?;
    let data = general_purpose::STANDARD
        .decode(raw)
        .map_err(|_| "base64 decode failed".to_string())?;
    if data.len() < 12 {
        return Err("invalid ciphertext format".to_string());
    }
    let (nonce_bytes, ciphertext) = data.split_at(12);
    let nonce = Nonce::from_slice(nonce_bytes);
    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| "decryption failed".to_string())?;
    String::from_utf8(plaintext).map_err(|_| "invalid utf8 plaintext".to_string())
}


pub fn decrypt_if_encrypted(value: &str, key: &[u8; 32]) -> Result<String, String> {
    if value.trim_start().starts_with(ENC_V1_PREFIX) {
        decrypt_from_string_v1(value.trim(), key)
    } else {
        Ok(value.to_string())
    }
}
#[cfg(test)]
#[allow(clippy::assertions_on_constants)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let key: [u8; 32] = [0u8; 32];
        let plaintext = "Hello, World! 你好世界！";

        let encrypted = match encrypt_to_string_v1(plaintext, &key) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "encryption failed: {e}");
                return;
            }
        };
        assert!(encrypted.starts_with(ENC_V1_PREFIX));

        let decrypted = match decrypt_from_string_v1(&encrypted, &key) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "decryption failed: {e}");
                return;
            }
        };
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn test_encrypt_produces_different_nonces() {
        let key: [u8; 32] = [1u8; 32];
        let plaintext = "test message";

        let encrypted1 = match encrypt_to_string_v1(plaintext, &key) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "first encryption failed: {e}");
                return;
            }
        };
        let encrypted2 = match encrypt_to_string_v1(plaintext, &key) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "second encryption failed: {e}");
                return;
            }
        };


        assert_ne!(encrypted1, encrypted2);
    }

    #[test]
    fn test_decrypt_if_encrypted_with_prefix() {
        let key: [u8; 32] = [0u8; 32];
        let plaintext = "secret data";

        let encrypted = match encrypt_to_string_v1(plaintext, &key) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "encryption failed: {e}");
                return;
            }
        };
        let result = match decrypt_if_encrypted(&encrypted, &key) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "decrypt_if_encrypted failed: {e}");
                return;
            }
        };
        assert_eq!(result, plaintext);
    }

    #[test]
    fn test_decrypt_if_encrypted_without_prefix() {
        let key: [u8; 32] = [0u8; 32];
        let plaintext = "plain text without encryption";

        let result = match decrypt_if_encrypted(plaintext, &key) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "decrypt_if_encrypted on plain text failed: {e}");
                return;
            }
        };
        assert_eq!(result, plaintext);
    }

    #[test]
    fn test_decrypt_with_wrong_key_fails() {
        let key1: [u8; 32] = [0u8; 32];
        let key2: [u8; 32] = [1u8; 32];
        let plaintext = "secret";

        let encrypted = match encrypt_to_string_v1(plaintext, &key1) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "encryption failed: {e}");
                return;
            }
        };
        let result = decrypt_from_string_v1(&encrypted, &key2);
        assert!(result.is_err());
    }

    #[test]
    fn test_decrypt_invalid_prefix_fails() {
        let key: [u8; 32] = [0u8; 32];
        let result = decrypt_from_string_v1("invalid:data", &key);
        assert!(result.is_err());
    }
}
