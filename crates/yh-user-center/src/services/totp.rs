use crate::models::account_totp::{
    ActiveModel as TotpActiveModel, Entity as TotpEntity, Model as TotpModel,
};
use crate::models::users::Model as UserModel;
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use rand::RngCore;
use sea_orm::{ActiveModelTrait, DatabaseConnection, EntityTrait, Set, TransactionTrait};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use yh_rust_crypto::crypto::{Aead, Aes256Gcm, KeyInit, Nonce};

const PERIOD_SECONDS: i64 = 30;
const SECRET_BYTES: usize = 20;
const BACKUP_CODE_COUNT: usize = 10;
const SETUP_TOKEN_TTL_SECONDS: i64 = 600;
const SUDO_TTL_SECONDS: i64 = 300;
const FAILURE_WINDOW_SECONDS: i64 = 300;
const FAILURE_LIMIT: usize = 5;
const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TotpError {
    Required,
    Invalid,
    NotEnabled,
    AlreadyEnabled,
    InvalidPassword,
    TooManyAttempts,
    Internal(String),
}
impl std::fmt::Display for TotpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TotpError::Required => write!(f, "Authenticator code required"),
            TotpError::Invalid => write!(f, "Invalid authenticator or backup code"),
            TotpError::NotEnabled => write!(f, "Authenticator is not enabled"),
            TotpError::AlreadyEnabled => write!(f, "Authenticator is already enabled"),
            TotpError::InvalidPassword => write!(f, "Invalid password"),
            TotpError::TooManyAttempts => write!(f, "Too many failed attempts"),
            TotpError::Internal(message) => write!(f, "{}", message),
        }
    }
}
impl std::error::Error for TotpError {}

pub struct TotpBeginOutput {
    pub secret: String,
    pub otpauth_url: String,
    pub setup_token: String,
}

#[derive(Default)]
struct TotpGuard {
    sudo_until: HashMap<i64, i64>,
    failures: HashMap<i64, Vec<i64>>,
}
fn guard() -> &'static Mutex<TotpGuard> {
    static GUARD: OnceLock<Mutex<TotpGuard>> = OnceLock::new();
    GUARD.get_or_init(|| Mutex::new(TotpGuard::default()))
}
fn now_unix() -> i64 {
    chrono::Utc::now().timestamp()
}
fn sudo_valid(user_id: i64, now: i64) -> bool {
    match guard().lock() {
        Ok(state) => state
            .sudo_until
            .get(&user_id)
            .is_some_and(|until| now < *until),
        Err(_) => false,
    }
}
fn grant_sudo(user_id: i64, now: i64) {
    if let Ok(mut state) = guard().lock() {
        if state.sudo_until.len() > 100_000 {
            state.sudo_until.clear();
        }
        state.sudo_until.insert(user_id, now + SUDO_TTL_SECONDS);
    }
}
fn drop_sudo(user_id: i64) {
    if let Ok(mut state) = guard().lock() {
        state.sudo_until.remove(&user_id);
    }
}
fn locked(user_id: i64, now: i64) -> bool {
    match guard().lock() {
        Ok(mut state) => {
            let kept: Vec<i64> = state
                .failures
                .get(&user_id)
                .map(|items| {
                    items
                        .iter()
                        .copied()
                        .filter(|at| now - *at < FAILURE_WINDOW_SECONDS)
                        .collect()
                })
                .unwrap_or_default();
            let is_locked = kept.len() >= FAILURE_LIMIT;
            if kept.is_empty() {
                state.failures.remove(&user_id);
            } else {
                state.failures.insert(user_id, kept);
            }
            is_locked
        }
        Err(_) => false,
    }
}
fn record_failure(user_id: i64, now: i64) {
    if let Ok(mut state) = guard().lock() {
        if state.failures.len() > 100_000 {
            state.failures.clear();
        }
        state.failures.entry(user_id).or_default().push(now);
    }
}
fn clear_failures(user_id: i64) {
    if let Ok(mut state) = guard().lock() {
        state.failures.remove(&user_id);
    }
}

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, word) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for (i, value) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&value.to_be_bytes());
    }
    out
}
fn hmac_sha1(key: &[u8], data: &[u8]) -> [u8; 20] {
    let mut key_block = [0u8; 64];
    if key.len() > 64 {
        key_block[..20].copy_from_slice(&sha1(key));
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut inner = Vec::with_capacity(64 + data.len());
    inner.extend(key_block.iter().map(|byte| byte ^ 0x36));
    inner.extend_from_slice(data);
    let inner_hash = sha1(&inner);
    let mut outer = Vec::with_capacity(64 + 20);
    outer.extend(key_block.iter().map(|byte| byte ^ 0x5c));
    outer.extend_from_slice(&inner_hash);
    sha1(&outer)
}
fn totp_code(secret: &[u8], step: i64) -> String {
    let mac = hmac_sha1(secret, &step.to_be_bytes());
    let offset = (mac[19] & 0x0f) as usize;
    let value = (u32::from(mac[offset]) & 0x7f) << 24
        | u32::from(mac[offset + 1]) << 16
        | u32::from(mac[offset + 2]) << 8
        | u32::from(mac[offset + 3]);
    format!("{:06}", value % 1_000_000)
}
fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..left.len() {
        diff |= left[i] ^ right[i];
    }
    diff == 0
}
fn verify_totp(secret: &[u8], code: &str, now: i64, last_step: i64) -> Option<i64> {
    let normalized: String = code.chars().filter(|ch| !ch.is_whitespace()).collect();
    let code = normalized.as_str();
    if code.len() != 6 || !code.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let step = now / PERIOD_SECONDS;
    for candidate in [step, step - 1, step + 1] {
        if candidate <= last_step {
            continue;
        }
        if constant_time_eq(totp_code(secret, candidate).as_bytes(), code.as_bytes()) {
            return Some(candidate);
        }
    }
    None
}
fn base32_encode(data: &[u8]) -> String {
    let mut out = String::new();
    for chunk in data.chunks(5) {
        let mut buffer = [0u8; 5];
        buffer[..chunk.len()].copy_from_slice(chunk);
        let bits = u64::from_be_bytes([
            0, 0, 0, buffer[0], buffer[1], buffer[2], buffer[3], buffer[4],
        ]);
        let chars = match chunk.len() {
            1 => 2,
            2 => 4,
            3 => 5,
            4 => 7,
            _ => 8,
        };
        for i in 0..chars {
            let shift = 35 - i * 5;
            out.push(BASE32_ALPHABET[((bits >> shift) & 31) as usize] as char);
        }
    }
    out
}
fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    rand::thread_rng().fill_bytes(&mut bytes);
    bytes
}
fn backup_code_hash(code: &str) -> String {
    let normalized: String = code
        .trim()
        .chars()
        .filter(|ch| *ch != '-')
        .collect::<String>()
        .to_uppercase();
    let mut input = Vec::with_capacity(24 + normalized.len());
    input.extend_from_slice(b"fileuni/backup-code/v1\0");
    input.extend_from_slice(normalized.as_bytes());
    let digest = yh_rust_crypto::crypto::sha256(&input);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{:02x}", byte));
    }
    out
}
fn generate_backup_codes() -> Vec<String> {
    (0..BACKUP_CODE_COUNT)
        .map(|_| {
            let text = base32_encode(&random_bytes::<5>());
            format!("{}-{}", &text[..4], &text[4..])
        })
        .collect()
}
fn backup_hashes_text(codes: &[String]) -> String {
    codes
        .iter()
        .map(|code| backup_code_hash(code))
        .collect::<Vec<_>>()
        .join(",")
}
fn backup_remaining(text: &str) -> usize {
    if text.is_empty() {
        0
    } else {
        text.matches(',').count() + 1
    }
}
fn consume_backup_hash(text: &str, code: &str) -> Option<String> {
    if text.is_empty() {
        return None;
    }
    let target = backup_code_hash(code);
    let hashes: Vec<&str> = text.split(',').collect();
    for (index, hash) in hashes.iter().enumerate() {
        if constant_time_eq(hash.as_bytes(), target.as_bytes()) {
            let rest: Vec<&str> = hashes
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != index)
                .map(|(_, hash)| *hash)
                .collect();
            return Some(rest.join(","));
        }
    }
    None
}
fn percent_encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{:02X}", byte));
        }
    }
    out
}

async fn encryption_key() -> Result<[u8; 32], TotpError> {
    let access_key = crate::config::get_access_key().await.ok_or_else(|| {
        TotpError::Internal("user_center.access_token_secret is not ready".to_string())
    })?;
    let mut input = Vec::with_capacity(20 + access_key.len());
    input.extend_from_slice(b"fileuni/totp/v1\0");
    input.extend_from_slice(&access_key);
    Ok(yh_rust_crypto::crypto::sha256(&input))
}
fn seal(key: &[u8; 32], plain: &[u8]) -> Result<Vec<u8>, TotpError> {
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|_| TotpError::Internal("Authenticator encryption failed".to_string()))?;
    let nonce_bytes = random_bytes::<12>();
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce_bytes), plain)
        .map_err(|_| TotpError::Internal("Authenticator encryption failed".to_string()))?;
    let mut out = Vec::with_capacity(nonce_bytes.len() + ciphertext.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}
fn open(key: &[u8; 32], sealed: &[u8]) -> Result<Vec<u8>, TotpError> {
    if sealed.len() <= 12 {
        return Err(TotpError::Invalid);
    }
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|_| TotpError::Internal("Authenticator decryption failed".to_string()))?;
    cipher
        .decrypt(Nonce::from_slice(&sealed[..12]), &sealed[12..])
        .map_err(|_| TotpError::Invalid)
}
fn seal_secret(key: &[u8; 32], user_id: i64, secret: &[u8]) -> Result<String, TotpError> {
    let mut plain = Vec::with_capacity(8 + secret.len());
    plain.extend_from_slice(&user_id.to_be_bytes());
    plain.extend_from_slice(secret);
    Ok(STANDARD.encode(seal(key, &plain)?))
}
fn open_secret(key: &[u8; 32], user_id: i64, stored: &str) -> Result<Vec<u8>, TotpError> {
    let sealed = STANDARD
        .decode(stored)
        .map_err(|_| TotpError::Internal("Stored authenticator secret is corrupted".to_string()))?;
    let plain = open(key, &sealed).map_err(|_| {
        TotpError::Internal("Stored authenticator secret cannot be decrypted".to_string())
    })?;
    if plain.len() != 8 + SECRET_BYTES || plain[..8] != user_id.to_be_bytes() {
        return Err(TotpError::Internal(
            "Stored authenticator secret is corrupted".to_string(),
        ));
    }
    Ok(plain[8..].to_vec())
}
fn setup_token(key: &[u8; 32], user_id: i64, secret: &[u8], now: i64) -> Result<String, TotpError> {
    let mut plain = Vec::with_capacity(16 + secret.len());
    plain.extend_from_slice(&user_id.to_be_bytes());
    plain.extend_from_slice(&(now + SETUP_TOKEN_TTL_SECONDS).to_be_bytes());
    plain.extend_from_slice(secret);
    Ok(URL_SAFE_NO_PAD.encode(seal(key, &plain)?))
}
fn open_setup_token(
    key: &[u8; 32],
    token: &str,
    user_id: i64,
    now: i64,
) -> Result<Vec<u8>, TotpError> {
    let sealed = URL_SAFE_NO_PAD
        .decode(token.trim())
        .map_err(|_| TotpError::Invalid)?;
    let plain = open(key, &sealed)?;
    if plain.len() != 16 + SECRET_BYTES {
        return Err(TotpError::Invalid);
    }
    let token_user = i64::from_be_bytes(plain[..8].try_into().map_err(|_| TotpError::Invalid)?);
    let expires = i64::from_be_bytes(plain[8..16].try_into().map_err(|_| TotpError::Invalid)?);
    if token_user != user_id || now > expires {
        return Err(TotpError::Invalid);
    }
    Ok(plain[16..].to_vec())
}

async fn find_totp(db: &DatabaseConnection, user_id: i64) -> Result<Option<TotpModel>, TotpError> {
    TotpEntity::find_by_id(user_id)
        .one(db)
        .await
        .map_err(|error| TotpError::Internal(error.to_string()))
}

pub struct TotpConsumption {
    user_id: i64,
    last_step: i64,
    backup_hashes: String,
}
pub struct TotpService;
impl TotpService {
    pub async fn status(db: &DatabaseConnection, user_id: i64) -> Result<(bool, usize), TotpError> {
        match find_totp(db, user_id).await? {
            Some(row) => Ok((true, backup_remaining(&row.backup_hashes))),
            None => Ok((false, 0)),
        }
    }
    pub async fn is_enabled(db: &DatabaseConnection, user_id: i64) -> Result<bool, TotpError> {
        Ok(find_totp(db, user_id).await?.is_some())
    }
    pub async fn begin(
        db: &DatabaseConnection,
        user: &UserModel,
        password: &str,
    ) -> Result<TotpBeginOutput, TotpError> {
        if Self::is_enabled(db, user.id).await? {
            return Err(TotpError::AlreadyEnabled);
        }
        let verification = crate::password_policy::verify_frontend_password_digest(
            password,
            user.password_type,
            &user.password_hash,
        )
        .await
        .map_err(TotpError::Internal)?;
        if !verification.valid {
            return Err(TotpError::InvalidPassword);
        }
        let key = encryption_key().await?;
        let secret = random_bytes::<SECRET_BYTES>();
        let secret_text = base32_encode(&secret);
        let label = percent_encode(&format!("FileUni:{}", user.username));
        Ok(TotpBeginOutput {
            otpauth_url: format!(
                "otpauth://totp/{}?secret={}&issuer=FileUni&algorithm=SHA1&digits=6&period=30",
                label, secret_text
            ),
            secret: secret_text,
            setup_token: setup_token(&key, user.id, &secret, now_unix())?,
        })
    }
    pub async fn confirm(
        db: &DatabaseConnection,
        user_id: i64,
        token: &str,
        code: &str,
    ) -> Result<Vec<String>, TotpError> {
        if Self::is_enabled(db, user_id).await? {
            return Err(TotpError::AlreadyEnabled);
        }
        let now = now_unix();
        if locked(user_id, now) {
            return Err(TotpError::TooManyAttempts);
        }
        let key = encryption_key().await?;
        let secret = match open_setup_token(&key, token, user_id, now) {
            Ok(secret) => secret,
            Err(error) => {
                record_failure(user_id, now);
                return Err(error);
            }
        };
        let Some(step) = verify_totp(&secret, code, now, 0) else {
            record_failure(user_id, now);
            return Err(TotpError::Invalid);
        };
        let codes = generate_backup_codes();
        let timestamp: sea_orm::prelude::DateTimeWithTimeZone = chrono::Utc::now().into();
        let active = TotpActiveModel {
            user_id: Set(user_id),
            secret_enc: Set(seal_secret(&key, user_id, &secret)?),
            backup_hashes: Set(backup_hashes_text(&codes)),
            last_step: Set(step),
            created_at: Set(timestamp),
            updated_at: Set(timestamp),
        };
        active.insert(db).await.map_err(|error| {
            if error.to_string().to_lowercase().contains("unique")
                || error.to_string().to_lowercase().contains("duplicate")
            {
                TotpError::AlreadyEnabled
            } else {
                TotpError::Internal(error.to_string())
            }
        })?;
        clear_failures(user_id);
        drop_sudo(user_id);
        Ok(codes)
    }
    async fn verify_stored(
        db: &DatabaseConnection,
        user_id: i64,
        code: &str,
    ) -> Result<TotpConsumption, TotpError> {
        let now = now_unix();
        if locked(user_id, now) {
            return Err(TotpError::TooManyAttempts);
        }
        let code = code.trim();
        if code.is_empty() {
            return Err(TotpError::Required);
        }
        let key = encryption_key().await?;
        let txn = db
            .begin()
            .await
            .map_err(|error| TotpError::Internal(error.to_string()))?;
        let row = TotpEntity::find_by_id(user_id)
            .one(&txn)
            .await
            .map_err(|error| TotpError::Internal(error.to_string()))?
            .ok_or(TotpError::NotEnabled)?;
        let secret = open_secret(&key, user_id, &row.secret_enc)?;
        let consumption = TotpConsumption {
            user_id,
            last_step: row.last_step,
            backup_hashes: row.backup_hashes.clone(),
        };
        let timestamp: sea_orm::prelude::DateTimeWithTimeZone = chrono::Utc::now().into();
        let mut active: TotpActiveModel = row.clone().into();
        if let Some(step) = verify_totp(&secret, code, now, row.last_step) {
            active.last_step = Set(step);
        } else if let Some(rest) = consume_backup_hash(&row.backup_hashes, code) {
            active.backup_hashes = Set(rest);
        } else {
            record_failure(user_id, now);
            return Err(TotpError::Invalid);
        }
        active.updated_at = Set(timestamp);
        active
            .update(&txn)
            .await
            .map_err(|error| TotpError::Internal(error.to_string()))?;
        txn.commit()
            .await
            .map_err(|error| TotpError::Internal(error.to_string()))?;
        clear_failures(user_id);
        Ok(consumption)
    }
    pub async fn restore_consumption(
        db: &DatabaseConnection,
        consumption: TotpConsumption,
    ) -> Result<(), TotpError> {
        let Some(row) = find_totp(db, consumption.user_id).await? else {
            return Ok(());
        };
        let mut active: TotpActiveModel = row.into();
        active.last_step = Set(consumption.last_step);
        active.backup_hashes = Set(consumption.backup_hashes);
        active.updated_at = Set(chrono::Utc::now().into());
        active
            .update(db)
            .await
            .map_err(|error| TotpError::Internal(error.to_string()))?;
        drop_sudo(consumption.user_id);
        Ok(())
    }
    pub async fn verify_session_access(
        db: &DatabaseConnection,
        user_id: i64,
        code: Option<&str>,
    ) -> Result<(), TotpError> {
        let Some(row) = find_totp(db, user_id).await? else {
            return Ok(());
        };
        let now = now_unix();
        if locked(user_id, now) {
            return Err(TotpError::TooManyAttempts);
        }
        let code = code.map(str::trim).filter(|value| !value.is_empty());
        let Some(code) = code else {
            return Err(TotpError::Required);
        };
        let key = encryption_key().await?;
        let secret = open_secret(&key, user_id, &row.secret_enc)?;
        if verify_totp(&secret, code, now, row.last_step).is_some()
            || consume_backup_hash(&row.backup_hashes, code).is_some()
        {
            clear_failures(user_id);
            return Ok(());
        }
        record_failure(user_id, now);
        Err(TotpError::Invalid)
    }
    pub async fn verify_login(
        db: &DatabaseConnection,
        user_id: i64,
        code: Option<&str>,
    ) -> Result<Option<TotpConsumption>, TotpError> {
        if !Self::is_enabled(db, user_id).await? {
            return Ok(None);
        }
        let code = code.map(str::trim).filter(|value| !value.is_empty());
        let Some(code) = code else {
            if locked(user_id, now_unix()) {
                return Err(TotpError::TooManyAttempts);
            }
            return Err(TotpError::Required);
        };
        let consumption = Self::verify_stored(db, user_id, code).await?;
        grant_sudo(user_id, now_unix());
        Ok(Some(consumption))
    }
    pub async fn disable(
        db: &DatabaseConnection,
        user_id: i64,
        code: &str,
    ) -> Result<(), TotpError> {
        if !Self::is_enabled(db, user_id).await? {
            return Err(TotpError::NotEnabled);
        }
        Self::verify_stored(db, user_id, code).await?;
        Self::remove(db, user_id).await
    }
    pub async fn regenerate(
        db: &DatabaseConnection,
        user_id: i64,
        code: &str,
    ) -> Result<Vec<String>, TotpError> {
        if !Self::is_enabled(db, user_id).await? {
            return Err(TotpError::NotEnabled);
        }
        Self::verify_stored(db, user_id, code).await?;
        let row = find_totp(db, user_id).await?.ok_or(TotpError::NotEnabled)?;
        let codes = generate_backup_codes();
        let mut active: TotpActiveModel = row.into();
        active.backup_hashes = Set(backup_hashes_text(&codes));
        active.updated_at = Set(chrono::Utc::now().into());
        active
            .update(db)
            .await
            .map_err(|error| TotpError::Internal(error.to_string()))?;
        grant_sudo(user_id, now_unix());
        Ok(codes)
    }
    pub async fn remove(db: &DatabaseConnection, user_id: i64) -> Result<(), TotpError> {
        TotpEntity::delete_by_id(user_id)
            .exec(db)
            .await
            .map_err(|error| TotpError::Internal(error.to_string()))?;
        drop_sudo(user_id);
        clear_failures(user_id);
        Ok(())
    }
    pub async fn admin_reset(
        db: &DatabaseConnection,
        operator_id: i64,
        operator_code: Option<&str>,
        target_user_id: i64,
    ) -> Result<bool, TotpError> {
        if Self::is_enabled(db, operator_id).await? && !sudo_valid(operator_id, now_unix()) {
            let code = operator_code
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or(TotpError::Required)?;
            Self::verify_stored(db, operator_id, code).await?;
            grant_sudo(operator_id, now_unix());
        }
        let was_enabled = Self::is_enabled(db, target_user_id).await?;
        Self::remove(db, target_user_id).await?;
        Ok(was_enabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sha1_and_hmac_vectors() {
        let digest = sha1(b"abc");
        let hex: String = digest.iter().map(|byte| format!("{:02x}", byte)).collect();
        assert_eq!(hex, "a9993e364706816aba3e25717850c26c9cd0d89d");
        let mac = hmac_sha1(&[0x0b; 20], b"Hi There");
        let hex: String = mac.iter().map(|byte| format!("{:02x}", byte)).collect();
        assert_eq!(hex, "b617318655057264e28bc0b6fb378c8ef146be00");
    }
    #[test]
    fn totp_rfc4226_vectors() {
        let secret = b"12345678901234567890";
        let expected = [
            "755224", "287082", "359152", "969429", "338314", "254676", "287922", "162583",
            "399871", "520489",
        ];
        for (step, code) in expected.iter().enumerate() {
            assert_eq!(totp_code(secret, step as i64), *code);
        }
    }
    #[test]
    fn verify_window_and_replay() {
        let secret = b"12345678901234567890";
        let now = 30 * 100 + 5;
        assert_eq!(
            verify_totp(secret, &totp_code(secret, 99), now, 0),
            Some(99)
        );
        assert_eq!(
            verify_totp(secret, &totp_code(secret, 101), now, 0),
            Some(101)
        );
        assert_eq!(verify_totp(secret, &totp_code(secret, 100), now, 100), None);
        assert_eq!(verify_totp(secret, "12345", now, 0), None);
        assert_eq!(verify_totp(secret, "abcdef", now, 0), None);
    }
    #[test]
    fn base32_and_backup_codes() {
        assert_eq!(
            base32_encode(b"12345678901234567890"),
            "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"
        );
        assert_eq!(base32_encode(&[0u8; 5]), "AAAAAAAA");
        let codes = generate_backup_codes();
        assert_eq!(codes.len(), 10);
        let text = backup_hashes_text(&codes);
        assert_eq!(backup_remaining(&text), 10);
        let rest = consume_backup_hash(&text, &codes[0].to_lowercase().replace('-', ""));
        assert_eq!(rest.map(|value| backup_remaining(&value)), Some(9));
        assert_eq!(consume_backup_hash(&text, "ZZZZ-ZZZZ"), None);
    }
    #[test]
    fn seal_and_setup_token_roundtrip() -> Result<(), TotpError> {
        let key = [7u8; 32];
        let secret = [9u8; SECRET_BYTES];
        let stored = seal_secret(&key, 42, &secret)?;
        assert_eq!(open_secret(&key, 42, &stored)?, secret.to_vec());
        assert!(open_secret(&key, 43, &stored).is_err());
        let token = setup_token(&key, 42, &secret, 1_000)?;
        assert_eq!(open_setup_token(&key, &token, 42, 1_100)?, secret.to_vec());
        assert_eq!(
            open_setup_token(&key, &token, 43, 1_100),
            Err(TotpError::Invalid)
        );
        assert_eq!(
            open_setup_token(&key, &token, 42, 1_601),
            Err(TotpError::Invalid)
        );
        Ok(())
    }
}
