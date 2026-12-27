use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit},
};
use base64::{Engine, engine::general_purpose};

pub fn encrypt_password(password: &str, key: &[u8; 32]) -> Result<String, PluginSecretCryptoError> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| PluginSecretCryptoError::InvalidKey)?;

    let nonce_bytes: [u8; 12] = rand::random();
    let nonce = Nonce::from_slice(&nonce_bytes);
    let plaintext = password.as_bytes();
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|_| PluginSecretCryptoError::EncryptionFailed)?;

    let mut result = Vec::with_capacity(12 + ciphertext.len());
    result.extend_from_slice(&nonce_bytes);
    result.extend_from_slice(&ciphertext);
    Ok(general_purpose::STANDARD.encode(&result))
}

pub fn decrypt_password(encrypted: &str, key: &[u8; 32]) -> Result<String, PluginSecretCryptoError> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| PluginSecretCryptoError::InvalidKey)?;
    let data = general_purpose::STANDARD
        .decode(encrypted)
        .map_err(|_| PluginSecretCryptoError::DecodeFailed)?;
    if data.len() < 12 {
        return Err(PluginSecretCryptoError::InvalidData);
    }
    let nonce_bytes = data.get(..12).ok_or(PluginSecretCryptoError::InvalidData)?;
    let ciphertext = data.get(12..).ok_or(PluginSecretCryptoError::InvalidData)?;
    let nonce = Nonce::from_slice(nonce_bytes);
    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| PluginSecretCryptoError::DecryptionFailed)?;
    String::from_utf8(plaintext).map_err(|_| PluginSecretCryptoError::InvalidUtf8)
}

#[derive(Debug, thiserror::Error)]
pub enum PluginSecretCryptoError {
    #[error("Invalid encryption key")]
    InvalidKey,
    #[error("Encryption failed")]
    EncryptionFailed,
    #[error("Decryption failed")]
    DecryptionFailed,
    #[error("Base64 decode failed")]
    DecodeFailed,
    #[error("Invalid data format")]
    InvalidData,
    #[error("Invalid UTF-8 data")]
    InvalidUtf8,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get_test_key() -> [u8; 32] {

        *b"test_key_32_bytes_aes256gcm_key!"
    }


    #[test]
    fn test_encrypt_password_basic() {
        let key = get_test_key();
        let result = encrypt_password("my_secret_password", &key);
        assert!(matches!(result, Ok(encrypted) if !encrypted.is_empty() && encrypted.len() > 12));
    }

    #[test]
    fn test_encrypt_password_empty() {
        let key = get_test_key();
        let result = encrypt_password("", &key);
        assert!(result.is_ok());
    }

    #[test]
    fn test_encrypt_password_produces_different_ciphertext() {
        let key = get_test_key();

        let result1 = encrypt_password("same_password", &key);
        let result2 = encrypt_password("same_password", &key);
        assert!(matches!((result1, result2), (Ok(cipher1), Ok(cipher2)) if cipher1 != cipher2));
    }

    #[test]
    fn test_encrypt_password_special_characters() {
        let key = get_test_key();
        let result = encrypt_password("p@ssw0rd!#$%^&*()", &key);
        assert!(result.is_ok());
    }

    #[test]
    fn test_encrypt_password_unicode() {
        let key = get_test_key();
        let result = encrypt_password("密码测试🔐", &key);
        assert!(result.is_ok());
    }


    #[test]
    fn test_decrypt_password_roundtrip() {
        let key = get_test_key();
        let password = "my_secret_password";
        let roundtrip = encrypt_password(password, &key)
            .and_then(|encrypted| decrypt_password(&encrypted, &key));
        assert!(matches!(roundtrip, Ok(decrypted) if decrypted == password));
    }

    #[test]
    fn test_decrypt_password_empty_roundtrip() {
        let key = get_test_key();
        let password = "";
        let roundtrip = encrypt_password(password, &key)
            .and_then(|encrypted| decrypt_password(&encrypted, &key));
        assert!(matches!(roundtrip, Ok(decrypted) if decrypted == password));
    }

    #[test]
    fn test_decrypt_password_unicode_roundtrip() {
        let key = get_test_key();
        let password = "中文密码测试🔑";
        let roundtrip = encrypt_password(password, &key)
            .and_then(|encrypted| decrypt_password(&encrypted, &key));
        assert!(matches!(roundtrip, Ok(decrypted) if decrypted == password));
    }

    #[test]
    fn test_decrypt_password_wrong_key() {
        let key1 = get_test_key();
        let key2 = *b"different_key_32_bytes_for_aes!!";
        let result = encrypt_password("password", &key1)
            .and_then(|encrypted| decrypt_password(&encrypted, &key2));
        assert!(result.is_err());
    }

    #[test]
    fn test_decrypt_password_invalid_base64() {
        let key = get_test_key();
        let result = decrypt_password("not-valid-base64!!!", &key);
        assert!(result.is_err());
        match result {
            Err(PluginSecretCryptoError::DecodeFailed) => {}
            _ => panic!("Expected DecodeFailed error"),
        }
    }

    #[test]
    fn test_decrypt_password_too_short() {
        let key = get_test_key();

        let short_data =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [0u8; 11]);
        let result = decrypt_password(&short_data, &key);
        assert!(result.is_err());
        match result {
            Err(PluginSecretCryptoError::InvalidData) => {}
            _ => panic!("Expected InvalidData error"),
        }
    }

    #[test]
    fn test_decrypt_password_tampered_ciphertext() {
        let key = get_test_key();
        let encrypt_result = encrypt_password("password", &key);
        assert!(encrypt_result.is_ok());
        if let Ok(encrypted) = encrypt_result {
            let mut chars: Vec<char> = encrypted.chars().collect();
            if let Some(last) = chars.last_mut() {
                *last = if *last == 'A' { 'B' } else { 'A' };
            }
            let tampered: String = chars.into_iter().collect();
            let result = decrypt_password(&tampered, &key);
            assert!(result.is_err());
        }
    }


    #[test]
    fn test_long_password() {
        let key = get_test_key();
        let long_password = "a".repeat(1000);
        let roundtrip = encrypt_password(&long_password, &key)
            .and_then(|encrypted| decrypt_password(&encrypted, &key));
        assert!(matches!(roundtrip, Ok(decrypted) if decrypted == long_password));
    }
}
