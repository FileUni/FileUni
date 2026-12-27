use crate::{
    PBKDF2_PREFIX, PasswordHashConfig, PasswordHashError, PasswordType, hash_password,
    verify_password, verify_password_inferred,
};

fn config(default_password_type: PasswordType) -> PasswordHashConfig {
    PasswordHashConfig {
        default_password_type,
        auto_upgrade: true,
        argon2_mem_kib: 8 * 1024,
        argon2_time_cost: 2,
        argon2_parallelism: 1,
        bcrypt_cost: 4,
        pbkdf2_iterations: 10_000,
    }
}

#[tokio::test]
async fn pbkdf2_roundtrip_works() {
    let config = config(PasswordType::Pbkdf2Sha256);
    let record = hash_password("secret", &config).await.expect("hash");
    assert_eq!(record.password_type, PasswordType::Pbkdf2Sha256);
    assert!(record.password_hash.starts_with(PBKDF2_PREFIX));

    let verified = verify_password(
        "secret",
        record.password_type,
        &record.password_hash,
        &config,
    )
    .await
    .expect("verify");
    assert!(verified.valid);
    assert!(!verified.needs_rehash);
}

#[tokio::test]
async fn bcrypt_roundtrip_works() {
    let config = config(PasswordType::Bcrypt);
    let record = hash_password("secret", &config).await.expect("hash");
    assert_eq!(record.password_type, PasswordType::Bcrypt);
    assert!(record.password_hash.starts_with("$2"));

    let verified = verify_password(
        "secret",
        record.password_type,
        &record.password_hash,
        &config,
    )
    .await
    .expect("verify");
    assert!(verified.valid);
    assert!(!verified.needs_rehash);
}

#[tokio::test]
async fn argon2_roundtrip_works() {
    let config = config(PasswordType::Argon2id);
    let record = hash_password("secret", &config).await.expect("hash");
    assert_eq!(record.password_type, PasswordType::Argon2id);
    assert!(record.password_hash.starts_with("$argon2id$"));

    let verified = verify_password(
        "secret",
        record.password_type,
        &record.password_hash,
        &config,
    )
    .await
    .expect("verify");
    assert!(verified.valid);
    assert!(!verified.needs_rehash);
}

#[tokio::test]
async fn verify_inferred_supports_secret_hashes() {
    let config = config(PasswordType::Bcrypt);
    let record = hash_password("secret", &config).await.expect("hash");
    let verified = verify_password_inferred("secret", &record.password_hash, &config)
        .await
        .expect("verify");
    assert!(verified.valid);
    assert_eq!(verified.password_type, PasswordType::Bcrypt);
}

#[tokio::test]
async fn rehash_detects_parameter_changes() {
    let old_config = config(PasswordType::Pbkdf2Sha256);
    let record = hash_password("secret", &old_config).await.expect("hash");

    let mut new_config = config(PasswordType::Pbkdf2Sha256);
    new_config.pbkdf2_iterations = 20_000;
    let verified = verify_password(
        "secret",
        record.password_type,
        &record.password_hash,
        &new_config,
    )
    .await
    .expect("verify");
    assert!(verified.valid);
    assert!(verified.needs_rehash);
}

#[tokio::test]
async fn argon2_rehash_detects_parameter_changes() {
    let old_config = config(PasswordType::Argon2id);
    let record = hash_password("secret", &old_config).await.expect("hash");

    let mut mem_changed = old_config.clone();
    mem_changed.argon2_mem_kib = 16 * 1024;
    let verified = verify_password(
        "secret",
        record.password_type,
        &record.password_hash,
        &mem_changed,
    )
    .await
    .expect("verify");
    assert!(verified.valid);
    assert!(verified.needs_rehash);

    let mut time_changed = old_config.clone();
    time_changed.argon2_time_cost = 3;
    let verified = verify_password(
        "secret",
        record.password_type,
        &record.password_hash,
        &time_changed,
    )
    .await
    .expect("verify");
    assert!(verified.valid);
    assert!(verified.needs_rehash);

    let mut parallelism_changed = old_config;
    parallelism_changed.argon2_parallelism = 2;
    let verified = verify_password(
        "secret",
        record.password_type,
        &record.password_hash,
        &parallelism_changed,
    )
    .await
    .expect("verify");
    assert!(verified.valid);
    assert!(verified.needs_rehash);
}

#[tokio::test]
async fn verify_rejects_unknown_password_type() {
    let config = config(PasswordType::Bcrypt);
    let error = verify_password("secret", PasswordType::Bcrypt, "$broken$hash", &config)
        .await
        .expect_err("invalid hash should fail");
    assert!(matches!(error, PasswordHashError::InvalidHashFormat(_)));
}

#[tokio::test]
async fn verify_inferred_rejects_unknown_hash_prefix() {
    let config = config(PasswordType::Bcrypt);
    let error = verify_password_inferred("secret", "not-a-known-hash", &config)
        .await
        .expect_err("unknown prefix should fail");
    assert!(matches!(error, PasswordHashError::InvalidHashFormat(_)));
}

#[tokio::test]
async fn pbkdf2_verify_rejects_invalid_format() {
    let config = config(PasswordType::Pbkdf2Sha256);
    let error = verify_password(
        "secret",
        PasswordType::Pbkdf2Sha256,
        "$pbkdf2-sha256$i=abc$salt$hash",
        &config,
    )
    .await
    .expect_err("invalid pbkdf2 string should fail");
    assert!(matches!(error, PasswordHashError::InvalidHashFormat(_)));
}

#[tokio::test]
async fn bcrypt_verify_rejects_invalid_format() {
    let config = config(PasswordType::Bcrypt);
    let error = verify_password("secret", PasswordType::Bcrypt, "$2z$10$bad", &config)
        .await
        .expect_err("invalid bcrypt string should fail");
    assert!(matches!(error, PasswordHashError::InvalidHashFormat(_)));
}

#[tokio::test]
async fn argon2_verify_rejects_invalid_format() {
    let config = config(PasswordType::Argon2id);
    let error = verify_password(
        "secret",
        PasswordType::Argon2id,
        "$argon2id$v=19$m=abc,t=3,p=1$salt$hash",
        &config,
    )
    .await
    .expect_err("invalid argon2 string should fail");
    assert!(matches!(error, PasswordHashError::InvalidHashFormat(_)));
}

#[tokio::test]
async fn validate_rejects_invalid_bcrypt_cost() {
    let mut config = config(PasswordType::Bcrypt);
    config.bcrypt_cost = 32;
    let error = hash_password("secret", &config)
        .await
        .expect_err("invalid bcrypt cost should fail");
    assert!(matches!(error, PasswordHashError::InvalidConfig(_)));
}

#[tokio::test]
async fn validate_rejects_zero_pbkdf2_iterations() {
    let mut config = config(PasswordType::Pbkdf2Sha256);
    config.pbkdf2_iterations = 0;
    let error = hash_password("secret", &config)
        .await
        .expect_err("zero pbkdf2 iterations should fail");
    assert!(matches!(error, PasswordHashError::InvalidConfig(_)));
}

#[tokio::test]
async fn validate_rejects_zero_argon2_parallelism() {
    let mut config = config(PasswordType::Argon2id);
    config.argon2_parallelism = 0;
    let error = hash_password("secret", &config)
        .await
        .expect_err("zero argon2 parallelism should fail");
    assert!(matches!(error, PasswordHashError::InvalidConfig(_)));
}
