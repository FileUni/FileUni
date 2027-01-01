use yh_password_hash::{
    PasswordHashConfig, PasswordHashRecord, PasswordType, PasswordVerifyResult,
};
use yh_rust_crypto::crypto::{Sha256, pbkdf2::pbkdf2_hmac};

pub const FRONTEND_PASSWORD_SALT: &str = "fileuni-account-password-v1";
pub const FRONTEND_PASSWORD_ITERATIONS: u32 = 210_000;
pub const FRONTEND_PASSWORD_DIGEST_ERROR: &str =
    "Account password must be a 64-character lowercase hexadecimal frontend digest";

pub fn is_frontend_password_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub fn require_frontend_password_digest(value: &str) -> Result<&str, String> {
    if is_frontend_password_digest(value) {
        Ok(value)
    } else {
        Err(FRONTEND_PASSWORD_DIGEST_ERROR.to_string())
    }
}

pub fn derive_frontend_password_digest(password: &str) -> String {
    let mut digest = [0_u8; 32];
    pbkdf2_hmac::<Sha256>(
        password.as_bytes(),
        FRONTEND_PASSWORD_SALT.as_bytes(),
        FRONTEND_PASSWORD_ITERATIONS,
        &mut digest,
    );
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{:02x}", byte));
    }
    out
}

pub async fn derive_frontend_password_digest_async(password: &str) -> Result<String, String> {
    let password = password.to_string();
    tokio::task::spawn_blocking(move || derive_frontend_password_digest(&password))
        .await
        .map_err(|error| format!("Frontend password digest task failed: {}", error))
}

pub async fn current_password_hash_config() -> Result<PasswordHashConfig, String> {
    let config_manager = crate::config::get_user_center_config_manager()
        .ok_or_else(|| "user_center config manager is not initialized".to_string())?;
    let config_arc = config_manager.get_config_arc();
    let config_read = config_arc.read().await;
    config_read.user_center.password_hash_config()
}

async fn hash_secret_with_config(
    secret: &str,
    config: &PasswordHashConfig,
) -> Result<PasswordHashRecord, String> {
    yh_password_hash::hash_password(secret, config)
        .await
        .map_err(|error| error.to_string())
}

async fn verify_secret_with_config(
    secret: &str,
    password_type: i16,
    password_hash: &str,
    config: &PasswordHashConfig,
) -> Result<PasswordVerifyResult, String> {
    let password_type = PasswordType::try_from(password_type).map_err(|error| error.to_string())?;
    yh_password_hash::verify_password(secret, password_type, password_hash, config)
        .await
        .map_err(|error| error.to_string())
}

pub async fn hash_frontend_password_digest(digest: &str) -> Result<PasswordHashRecord, String> {
    let digest = require_frontend_password_digest(digest)?;
    let config = current_password_hash_config().await?;
    hash_secret_with_config(digest, &config).await
}

pub async fn hash_frontend_password_digest_with_config(
    digest: &str,
    config: &PasswordHashConfig,
) -> Result<PasswordHashRecord, String> {
    let digest = require_frontend_password_digest(digest)?;
    hash_secret_with_config(digest, config).await
}

pub async fn hash_plain_account_password(password: &str) -> Result<PasswordHashRecord, String> {
    let digest = derive_frontend_password_digest_async(password).await?;
    hash_frontend_password_digest(&digest).await
}

pub async fn verify_frontend_password_digest(
    digest: &str,
    password_type: i16,
    password_hash: &str,
) -> Result<PasswordVerifyResult, String> {
    let config = current_password_hash_config().await?;
    verify_frontend_password_digest_with_config(digest, password_type, password_hash, &config).await
}

pub async fn verify_frontend_password_digest_with_config(
    digest: &str,
    password_type: i16,
    password_hash: &str,
    config: &PasswordHashConfig,
) -> Result<PasswordVerifyResult, String> {
    let digest = require_frontend_password_digest(digest)?;
    verify_secret_with_config(digest, password_type, password_hash, config).await
}

pub async fn hash_security_answer(answer: &str) -> Result<PasswordHashRecord, String> {
    let config = current_password_hash_config().await?;
    hash_security_answer_with_config(answer, &config).await
}

pub async fn hash_security_answer_with_config(
    answer: &str,
    config: &PasswordHashConfig,
) -> Result<PasswordHashRecord, String> {
    hash_secret_with_config(answer, config).await
}

pub async fn verify_security_answer(
    answer: &str,
    password_type: i16,
    password_hash: &str,
) -> Result<PasswordVerifyResult, String> {
    let config = current_password_hash_config().await?;
    verify_security_answer_with_config(answer, password_type, password_hash, &config).await
}

pub async fn verify_security_answer_with_config(
    answer: &str,
    password_type: i16,
    password_hash: &str,
    config: &PasswordHashConfig,
) -> Result<PasswordVerifyResult, String> {
    verify_secret_with_config(answer, password_type, password_hash, config).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontend_digest_format_is_strict() {
        assert!(is_frontend_password_digest(&"0123456789abcdef".repeat(4)));
        assert!(!is_frontend_password_digest("admin888"));
        assert!(!is_frontend_password_digest(&"a".repeat(63)));
        assert!(!is_frontend_password_digest(&"a".repeat(65)));
        assert!(!is_frontend_password_digest(&"A".repeat(64)));
        assert!(!is_frontend_password_digest(&"g".repeat(64)));
        assert!(require_frontend_password_digest("admin888").is_err());
    }

    #[test]
    fn derive_frontend_password_digest_matches_frontend_vector() {
        let digest = derive_frontend_password_digest("admin888");
        assert_eq!(digest.len(), 64);
        assert!(is_frontend_password_digest(&digest));
        assert_eq!(
            digest,
            "461414a23938c42e1960103d0479ff89afeafd2c2f41f328f8fbd92fcc88a2b5"
        );
        assert_ne!(digest, derive_frontend_password_digest("admin889"));
    }

    #[tokio::test]
    async fn hash_and_verify_frontend_digest() -> Result<(), String> {
        let config = PasswordHashConfig {
            default_password_type: PasswordType::Pbkdf2Sha256,
            auto_upgrade: false,
            argon2_mem_kib: 8192,
            argon2_time_cost: 1,
            argon2_parallelism: 1,
            bcrypt_cost: 4,
            pbkdf2_iterations: 1000,
        };
        let digest = derive_frontend_password_digest("correct horse battery staple");
        let record = hash_frontend_password_digest_with_config(&digest, &config).await?;
        let verified = verify_frontend_password_digest_with_config(
            &digest,
            record.password_type.storage_value(),
            &record.password_hash,
            &config,
        )
        .await?;
        assert!(verified.valid);
        let wrong = derive_frontend_password_digest("wrong password");
        let rejected = verify_frontend_password_digest_with_config(
            &wrong,
            record.password_type.storage_value(),
            &record.password_hash,
            &config,
        )
        .await?;
        assert!(!rejected.valid);
        assert!(
            hash_frontend_password_digest_with_config("plain-password", &config)
                .await
                .is_err()
        );
        assert!(
            verify_frontend_password_digest_with_config(
                "plain-password",
                record.password_type.storage_value(),
                &record.password_hash,
                &config,
            )
            .await
            .is_err()
        );
        Ok(())
    }

    #[tokio::test]
    async fn security_answer_is_not_a_frontend_digest() -> Result<(), String> {
        let config = PasswordHashConfig {
            default_password_type: PasswordType::Pbkdf2Sha256,
            auto_upgrade: false,
            argon2_mem_kib: 8192,
            argon2_time_cost: 1,
            argon2_parallelism: 1,
            bcrypt_cost: 4,
            pbkdf2_iterations: 1000,
        };
        let record = hash_security_answer_with_config("my first school", &config).await?;
        let verified = verify_security_answer_with_config(
            "my first school",
            record.password_type.storage_value(),
            &record.password_hash,
            &config,
        )
        .await?;
        assert!(verified.valid);
        Ok(())
    }
}
