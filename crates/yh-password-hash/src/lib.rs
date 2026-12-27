use std::sync::Arc;

mod formats;
#[cfg(test)]
mod tests;

use bcrypt::{hash as bcrypt_hash, verify as bcrypt_verify};
use formats::{parse_argon2_params, parse_bcrypt_cost, parse_pbkdf2};
use once_cell::sync::Lazy;
use subtle::ConstantTimeEq;
use sysinfo::System;
use thiserror::Error;
use tokio::{sync::Semaphore, task};
use yh_rust_crypto::crypto::{
    Sha256,
    argon2::{
        Algorithm, Argon2, ParamsBuilder, PasswordHasher, PasswordVerifier, Version,
        password_hash::{PasswordHash, SaltString},
    },
    base64::{Engine, engine::general_purpose::STANDARD_NO_PAD},
    pbkdf2::pbkdf2_hmac,
    rand::RngCore,
};

pub(crate) const PBKDF2_PREFIX: &str = "$pbkdf2-sha256$";
const PBKDF2_HASH_BYTES: usize = 32;
const RANDOM_SALT_BYTES: usize = 16;
const MIN_BCRYPT_COST: u32 = 4;
const MAX_BCRYPT_COST: u32 = 31;
const ARGON2_RESERVED_MEMORY_KIB: u64 = 8 * 1024;

static ARGON2_LIMITER: Lazy<Arc<Semaphore>> = Lazy::new(|| Arc::new(Semaphore::new(1)));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i16)]
pub enum PasswordType {
    Pbkdf2Sha256 = 1,
    Bcrypt = 2,
    Argon2id = 3,
}

impl PasswordType {
    pub fn storage_value(self) -> i16 {
        self as i16
    }

    pub fn infer_from_hash(hash: &str) -> Option<Self> {
        if hash.starts_with(PBKDF2_PREFIX) {
            return Some(Self::Pbkdf2Sha256);
        }
        if hash.starts_with("$2a$") || hash.starts_with("$2b$") || hash.starts_with("$2y$") {
            return Some(Self::Bcrypt);
        }
        if hash.starts_with("$argon2id$") {
            return Some(Self::Argon2id);
        }
        None
    }
}

impl TryFrom<i16> for PasswordType {
    type Error = PasswordHashError;

    fn try_from(value: i16) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Pbkdf2Sha256),
            2 => Ok(Self::Bcrypt),
            3 => Ok(Self::Argon2id),
            _ => Err(PasswordHashError::UnknownPasswordType(value)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PasswordHashConfig {
    pub default_password_type: PasswordType,
    pub auto_upgrade: bool,
    pub argon2_mem_kib: u32,
    pub argon2_time_cost: u32,
    pub argon2_parallelism: u32,
    pub bcrypt_cost: u32,
    pub pbkdf2_iterations: u32,
}

impl PasswordHashConfig {


    pub fn validate(&self) -> Result<(), PasswordHashError> {
        if self.argon2_mem_kib == 0 {
            return Err(PasswordHashError::InvalidConfig(
                "Argon2 memory cost must be greater than 0 KiB".to_string(),
            ));
        }
        if self.argon2_time_cost == 0 {
            return Err(PasswordHashError::InvalidConfig(
                "Argon2 time cost must be greater than 0".to_string(),
            ));
        }
        if self.argon2_parallelism == 0 {
            return Err(PasswordHashError::InvalidConfig(
                "Argon2 parallelism must be greater than 0".to_string(),
            ));
        }
        if !(MIN_BCRYPT_COST..=MAX_BCRYPT_COST).contains(&self.bcrypt_cost) {
            return Err(PasswordHashError::InvalidConfig(format!(
                "Bcrypt cost must be between {MIN_BCRYPT_COST} and {MAX_BCRYPT_COST}"
            )));
        }
        if self.pbkdf2_iterations == 0 {
            return Err(PasswordHashError::InvalidConfig(
                "PBKDF2 iterations must be greater than 0".to_string(),
            ));
        }

        let total_kib = total_memory_kib();
        if total_kib > 0 {
            let reserved_kib = total_kib.saturating_div(4).max(ARGON2_RESERVED_MEMORY_KIB);
            let max_argon2_job_kib = total_kib.saturating_sub(reserved_kib);
            if u64::from(self.argon2_mem_kib) > max_argon2_job_kib {
                return Err(PasswordHashError::InvalidConfig(format!(
                    "Argon2 memory cost {} KiB exceeds safe host budget {} KiB",
                    self.argon2_mem_kib, max_argon2_job_kib
                )));
            }
        }

        let _ = configured_argon2(self)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordHashRecord {
    pub password_type: PasswordType,
    pub password_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordVerifyResult {
    pub valid: bool,
    pub password_type: PasswordType,
    pub needs_rehash: bool,
}

#[derive(Debug, Error)]
pub enum PasswordHashError {
    #[error("Unknown password type: {0}")]
    UnknownPasswordType(i16),
    #[error("Invalid password hash config: {0}")]
    InvalidConfig(String),
    #[error("Invalid password hash format: {0}")]
    InvalidHashFormat(String),
    #[error("Password hashing task failed: {0}")]
    BlockingTask(String),
}


pub async fn hash_password(
    password: &str,
    config: &PasswordHashConfig,
) -> Result<PasswordHashRecord, PasswordHashError> {
    hash_password_with_type(password, config.default_password_type, config).await
}


pub async fn hash_password_with_type(
    password: &str,
    password_type: PasswordType,
    config: &PasswordHashConfig,
) -> Result<PasswordHashRecord, PasswordHashError> {
    config.validate()?;
    let password = password.to_string();
    let config = config.clone();

    let password_hash = match password_type {
        PasswordType::Pbkdf2Sha256 => {
            spawn_hash(password_type, move || {
                hash_pbkdf2(&password, config.pbkdf2_iterations)
            })
            .await?
        }
        PasswordType::Bcrypt => {
            spawn_hash(password_type, move || {
                hash_bcrypt(&password, config.bcrypt_cost)
            })
            .await?
        }
        PasswordType::Argon2id => {
            spawn_hash(password_type, move || hash_argon2(&password, &config)).await?
        }
    };

    Ok(PasswordHashRecord {
        password_type,
        password_hash,
    })
}


pub async fn verify_password(
    password: &str,
    password_type: PasswordType,
    password_hash: &str,
    config: &PasswordHashConfig,
) -> Result<PasswordVerifyResult, PasswordHashError> {
    config.validate()?;
    let password = password.to_string();
    let password_hash = password_hash.to_string();
    let config = config.clone();

    let valid = match password_type {
        PasswordType::Pbkdf2Sha256 => {
            let password_hash = password_hash.clone();
            let password = password.clone();
            spawn_hash(password_type, move || {
                verify_pbkdf2(&password, &password_hash)
            })
            .await?
        }
        PasswordType::Bcrypt => {
            let password_hash = password_hash.clone();
            let password = password.clone();
            spawn_hash(password_type, move || {
                verify_bcrypt(&password, &password_hash)
            })
            .await?
        }
        PasswordType::Argon2id => {
            let password_hash = password_hash.clone();
            let password = password.clone();
            spawn_hash(password_type, move || {
                verify_argon2(&password, &password_hash)
            })
            .await?
        }
    };

    let needs_rehash = valid && password_needs_rehash(password_type, &password_hash, &config)?;
    Ok(PasswordVerifyResult {
        valid,
        password_type,
        needs_rehash,
    })
}


pub async fn verify_password_inferred(
    password: &str,
    password_hash: &str,
    config: &PasswordHashConfig,
) -> Result<PasswordVerifyResult, PasswordHashError> {
    let Some(password_type) = PasswordType::infer_from_hash(password_hash) else {
        return Err(PasswordHashError::InvalidHashFormat(
            "Unable to infer password type from hash prefix".to_string(),
        ));
    };

    verify_password(password, password_type, password_hash, config).await
}


async fn spawn_hash<R, F>(password_type: PasswordType, job: F) -> Result<R, PasswordHashError>
where
    R: Send + 'static,
    F: FnOnce() -> Result<R, PasswordHashError> + Send + 'static,
{
    let _permit = if matches!(password_type, PasswordType::Argon2id) {
        Some(
            Arc::clone(&ARGON2_LIMITER)
                .acquire_owned()
                .await
                .map_err(|_| {
                    PasswordHashError::InvalidConfig("Argon2 limiter is unavailable".to_string())
                })?,
        )
    } else {
        None
    };

    task::spawn_blocking(job)
        .await
        .map_err(|error| PasswordHashError::BlockingTask(error.to_string()))?
}


fn hash_pbkdf2(password: &str, iterations: u32) -> Result<String, PasswordHashError> {
    let salt = random_salt();
    let salt_text = STANDARD_NO_PAD.encode(salt);
    let mut hash = [0_u8; PBKDF2_HASH_BYTES];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, iterations, &mut hash);
    let hash_text = STANDARD_NO_PAD.encode(hash);
    Ok(format!(
        "{PBKDF2_PREFIX}i={iterations}${salt_text}${hash_text}"
    ))
}

fn verify_pbkdf2(password: &str, password_hash: &str) -> Result<bool, PasswordHashError> {
    let parsed = parse_pbkdf2(password_hash)?;
    let mut expected = vec![0_u8; parsed.hash.len()];
    pbkdf2_hmac::<Sha256>(
        password.as_bytes(),
        &parsed.salt,
        parsed.iterations,
        &mut expected,
    );
    Ok(expected.ct_eq(&parsed.hash).into())
}

fn hash_bcrypt(password: &str, cost: u32) -> Result<String, PasswordHashError> {
    bcrypt_hash(password, cost).map_err(|error| PasswordHashError::InvalidConfig(error.to_string()))
}

fn verify_bcrypt(password: &str, password_hash: &str) -> Result<bool, PasswordHashError> {
    bcrypt_verify(password, password_hash)
        .map_err(|error| PasswordHashError::InvalidHashFormat(error.to_string()))
}

fn hash_argon2(password: &str, config: &PasswordHashConfig) -> Result<String, PasswordHashError> {
    let argon2 = configured_argon2(config)?;
    let salt = SaltString::encode_b64(&random_salt())
        .map_err(|error| PasswordHashError::InvalidConfig(error.to_string()))?;
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| PasswordHashError::InvalidConfig(error.to_string()))
}

fn verify_argon2(password: &str, password_hash: &str) -> Result<bool, PasswordHashError> {
    let parsed = PasswordHash::new(password_hash)
        .map_err(|error| PasswordHashError::InvalidHashFormat(error.to_string()))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}


fn configured_argon2(config: &PasswordHashConfig) -> Result<Argon2<'static>, PasswordHashError> {
    let mut builder = ParamsBuilder::new();
    builder.m_cost(config.argon2_mem_kib);
    builder.t_cost(config.argon2_time_cost);
    builder.p_cost(config.argon2_parallelism);
    let params = builder
        .build()
        .map_err(|error| PasswordHashError::InvalidConfig(error.to_string()))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

fn password_needs_rehash(
    password_type: PasswordType,
    password_hash: &str,
    config: &PasswordHashConfig,
) -> Result<bool, PasswordHashError> {
    if password_type != config.default_password_type {
        return Ok(true);
    }

    match password_type {
        PasswordType::Pbkdf2Sha256 => {
            let parsed = parse_pbkdf2(password_hash)?;
            Ok(parsed.iterations != config.pbkdf2_iterations)
        }
        PasswordType::Bcrypt => Ok(parse_bcrypt_cost(password_hash)? != config.bcrypt_cost),
        PasswordType::Argon2id => {
            let parsed = parse_argon2_params(password_hash)?;
            Ok(parsed.memory_cost_kib != config.argon2_mem_kib
                || parsed.time_cost != config.argon2_time_cost
                || parsed.parallelism != config.argon2_parallelism)
        }
    }
}

fn random_salt() -> [u8; RANDOM_SALT_BYTES] {
    let mut salt = [0_u8; RANDOM_SALT_BYTES];
    yh_rust_crypto::crypto::rand::thread_rng().fill_bytes(&mut salt);
    salt
}

fn total_memory_kib() -> u64 {
    let mut system = System::new_all();
    system.refresh_memory();
    system.total_memory() / 1024
}
