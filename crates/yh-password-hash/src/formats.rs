use yh_rust_crypto::crypto::base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};

use crate::PasswordHashError;

#[derive(Debug)]
pub(crate) struct ParsedPbkdf2Hash {
    pub(crate) iterations: u32,
    pub(crate) salt: Vec<u8>,
    pub(crate) hash: Vec<u8>,
}

#[derive(Debug)]
pub(crate) struct ParsedArgon2Hash {
    pub(crate) memory_cost_kib: u32,
    pub(crate) time_cost: u32,
    pub(crate) parallelism: u32,
}

pub(crate) fn parse_bcrypt_cost(password_hash: &str) -> Result<u32, PasswordHashError> {
    let mut parts = password_hash.split('$');
    let _ = parts.next();
    let Some(version) = parts.next() else {
        return Err(PasswordHashError::InvalidHashFormat(
            "Missing bcrypt version".to_string(),
        ));
    };
    if !matches!(version, "2a" | "2b" | "2y") {
        return Err(PasswordHashError::InvalidHashFormat(
            "Unsupported bcrypt version".to_string(),
        ));
    }
    let Some(cost) = parts.next() else {
        return Err(PasswordHashError::InvalidHashFormat(
            "Missing bcrypt cost".to_string(),
        ));
    };
    cost.parse::<u32>()
        .map_err(|error| PasswordHashError::InvalidHashFormat(error.to_string()))
}

pub(crate) fn parse_argon2_params(
    password_hash: &str,
) -> Result<ParsedArgon2Hash, PasswordHashError> {
    let parts: Vec<&str> = password_hash.split('$').collect();
    if parts.len() < 5 || parts.get(1) != Some(&"argon2id") {
        return Err(PasswordHashError::InvalidHashFormat(
            "Invalid Argon2id PHC string".to_string(),
        ));
    }

    let params_part = if parts.get(2).is_some_and(|part| part.starts_with("v=")) {
        *parts.get(3).ok_or_else(|| {
            PasswordHashError::InvalidHashFormat("Missing Argon2 params".to_string())
        })?
    } else {
        *parts.get(2).ok_or_else(|| {
            PasswordHashError::InvalidHashFormat("Missing Argon2 params".to_string())
        })?
    };

    let mut memory_cost_kib = None;
    let mut time_cost = None;
    let mut parallelism = None;
    for part in params_part.split(',') {
        if let Some(value) = part.strip_prefix("m=") {
            memory_cost_kib = Some(parse_decimal(value)?);
        } else if let Some(value) = part.strip_prefix("t=") {
            time_cost = Some(parse_decimal(value)?);
        } else if let Some(value) = part.strip_prefix("p=") {
            parallelism = Some(parse_decimal(value)?);
        }
    }

    Ok(ParsedArgon2Hash {
        memory_cost_kib: memory_cost_kib.ok_or_else(|| {
            PasswordHashError::InvalidHashFormat("Missing Argon2 memory cost".to_string())
        })?,
        time_cost: time_cost.ok_or_else(|| {
            PasswordHashError::InvalidHashFormat("Missing Argon2 time cost".to_string())
        })?,
        parallelism: parallelism.ok_or_else(|| {
            PasswordHashError::InvalidHashFormat("Missing Argon2 parallelism".to_string())
        })?,
    })
}


pub(crate) fn parse_pbkdf2(password_hash: &str) -> Result<ParsedPbkdf2Hash, PasswordHashError> {
    let parts: Vec<&str> = password_hash.split('$').collect();
    if parts.len() != 5 || parts.get(1) != Some(&"pbkdf2-sha256") {
        return Err(PasswordHashError::InvalidHashFormat(
            "Invalid PBKDF2-SHA256 hash format".to_string(),
        ));
    }

    let iterations = parts[2]
        .strip_prefix("i=")
        .ok_or_else(|| {
            PasswordHashError::InvalidHashFormat("Missing PBKDF2 iteration prefix".to_string())
        })?
        .parse::<u32>()
        .map_err(|error| PasswordHashError::InvalidHashFormat(error.to_string()))?;
    let salt = STANDARD_NO_PAD
        .decode(parts[3])
        .map_err(|error| PasswordHashError::InvalidHashFormat(error.to_string()))?;
    let hash = STANDARD_NO_PAD
        .decode(parts[4])
        .map_err(|error| PasswordHashError::InvalidHashFormat(error.to_string()))?;
    if hash.is_empty() {
        return Err(PasswordHashError::InvalidHashFormat(
            "PBKDF2 hash payload is empty".to_string(),
        ));
    }

    Ok(ParsedPbkdf2Hash {
        iterations,
        salt,
        hash,
    })
}

fn parse_decimal(value: &str) -> Result<u32, PasswordHashError> {
    value
        .parse::<u32>()
        .map_err(|error| PasswordHashError::InvalidHashFormat(error.to_string()))
}
