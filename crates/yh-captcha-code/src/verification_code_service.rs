use crate::error::CaptchaError;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use chacha20poly1305::{
    ChaCha20Poly1305, Key, Nonce,
    aead::{Aead, AeadCore, KeyInit, OsRng},
};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::str::FromStr;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;
use yh_journal_log::{JournalType, LogEvent};
use yh_outbound_pusher::{DefaultMsgProvider, MsgTarget, SystemMsgProvider, VerificationMessage};

pub const DEFAULT_CODE_LENGTH: usize = 6;
pub const DEFAULT_EXPIRES_IN_SECS: u64 = 300;
pub const DEFAULT_VERIFY_TOKEN_EXPIRES_IN: u64 = 600;
pub const AEAD_NONCE_LEN: usize = 12;
pub const AEAD_KEY_LEN: usize = 32;
pub const MAX_TOKEN_LEN: usize = 4096;

const KEY_PREFIX: &str = "captcha";
fn get_ratelimit_key(dim: &str, id: &str) -> String {
    format!("{}:ratelimit:{}:{}", KEY_PREFIX, dim, id)
}
fn get_fail_lock_key(target: &str) -> String {
    format!("{}:lock:fail:{}", KEY_PREFIX, target)
}
fn get_ip_fail_lock_key(ip: &str) -> String {
    format!("{}:lock:fail:ip:{}", KEY_PREFIX, ip)
}
fn get_token_used_key(uid: &uuid::Uuid) -> String {
    format!("{}:token:used:{}", KEY_PREFIX, uid)
}
fn get_token_attempts_key(uid: &uuid::Uuid) -> String {
    format!("{}:token:attempts:{}", KEY_PREFIX, uid)
}
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct VerificationCodeInfo {

    pub uid: uuid::Uuid,

    pub code_hash: String,
    pub expires_at: u64,
    pub target: Arc<str>,
    pub user_id: Option<Arc<str>>,
    pub target_type: TargetType,

    pub client_ip: Arc<str>,

    pub client_id: Option<Arc<str>>,

    #[serde(default)]
    pub max_attempts: u8,
}
impl VerificationCodeInfo {

    pub(crate) fn hash_code(code: &str, salt: &uuid::Uuid) -> String {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();

        hasher.update(salt.as_bytes());
        hasher.update(code.to_lowercase().as_bytes());
        hex::encode(hasher.finalize())
    }
}
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, utoipa::ToSchema)]
pub enum TargetType {
    Phone,
    Email,
    Graphic,
}
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SendCaptchaCodeResult {
    pub token: String,
    #[schema(value_type = String)]
    pub target: Arc<str>,
    pub target_type: TargetType,
    pub code_length: usize,
}
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct VerifyCaptchaCodeResult {
    pub success: bool,
    pub message: String,
    #[schema(value_type = Option<String>)]
    pub biz_code: Option<Arc<str>>,
    pub token_invalidated: bool,
    #[schema(value_type = Option<String>)]
    pub user_id: Option<Arc<str>>,
    #[schema(value_type = Option<String>)]
    pub target: Option<Arc<str>>,
    pub target_type: Option<TargetType>,
}
const MIN_USAGE_TTL: u64 = 60;
const MAX_USAGE_TTL: u64 = 600;
const TTL_BUFFER: u64 = 60;
pub struct RateLimitService;
impl RateLimitService {
    #[inline]
    pub(crate) fn u64_to_i64_saturating(value: u64) -> i64 {
        if value > i64::MAX as u64 {
            i64::MAX
        } else {
            value as i64
        }
    }

    #[inline]
    pub(crate) fn i64_to_u8_saturating(value: i64) -> u8 {
        if value <= 0 {
            0
        } else if value >= i64::from(u8::MAX) {
            u8::MAX
        } else {
            value as u8
        }
    }


    pub async fn check_fixed_window(
        key: &str,
        window_secs: u64,
        max_requests: u64,
    ) -> Result<(), CaptchaError> {
        match yh_fast_kv_storage_hub::api::helpers::incr_ex(key, window_secs).await {
            Ok(count) => {
                if count > Self::u64_to_i64_saturating(max_requests) {
                    return Err(CaptchaError::RateLimit(
                        "ERR_RATE_LIMIT_EXCEEDED".to_string(),
                    ));
                }
                Ok(())
            }
            Err(e) => Err(CaptchaError::Cache(e)),
        }
    }


    pub async fn check_sliding_window(
        key_prefix: &str,
        window_secs: u64,
        max_requests: u64,
    ) -> Result<(), CaptchaError> {

        let now = VerificationCodeService::get_current_timestamp()?;

        let bucket_count = if let Some(mgr) = crate::config::get_captcha_code_config_manager() {
            mgr.with_config(|c| u64::from(c.get_sliding_window_buckets()))
                .await
                .min(12)
        } else {
            return Err(CaptchaError::Config(
                "captcha_code manager is not initialized".to_string(),
            ));
        };
        let bucket_secs = (window_secs / bucket_count).max(1);
        let current_bucket = now / bucket_secs;
        let current_key = format!("{}:bucket:{}", key_prefix, current_bucket);

        let count = yh_fast_kv_storage_hub::api::helpers::incr_ex(&current_key, window_secs + 10)
            .await
            .map_err(CaptchaError::Cache)?;

        let mut total_requests = count;
        let historical_bucket_count = match usize::try_from(bucket_count) {
            Ok(v) => v.saturating_sub(1),
            Err(_) => usize::MAX,
        };
        let mut keys_to_check = Vec::with_capacity(historical_bucket_count);
        for i in 1..bucket_count {
            keys_to_check.push(format!("{}:bucket:{}", key_prefix, current_bucket - i));
        }

        if let Ok(results) = yh_fast_kv_storage_hub::api::helpers::mget(&keys_to_check).await {
            for res_opt in results.into_iter().flatten() {
                let s = String::from_utf8_lossy(&res_opt);
                if let Ok(val) = s.parse::<i64>() {
                    total_requests += val;
                }
            }
        }
        if total_requests > Self::u64_to_i64_saturating(max_requests) {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "Sliding window limit triggered for {}: {}/{}",
                    key_prefix, total_requests, max_requests
                ),
            );
            return Err(CaptchaError::RateLimit(
                "ERR_RATE_LIMIT_EXCEEDED".to_string(),
            ));
        }
        Ok(())
    }
    async fn check_global_limit() -> Result<(), CaptchaError> {
        let max_global = if let Some(mgr) = crate::config::get_captcha_code_config_manager() {
            mgr.with_config(|c| c.get_max_requests_global_hour()).await
        } else {
            return Err(CaptchaError::Config(
                "captcha_code manager is not initialized".to_string(),
            ));
        };
        let key = format!("{}:ratelimit:global:hour", KEY_PREFIX);
        Self::check_sliding_window(&key, 3600, max_global).await
    }


    async fn check_suspicious_behavior(client_ip: &str) -> Result<(), CaptchaError> {
        let key = format!("{}:suspicious:ip:targets:{}", KEY_PREFIX, client_ip);
        let threshold = if let Some(mgr) = crate::config::get_captcha_code_config_manager() {
            mgr.with_config(|c| c.get_suspicious_targets_threshold())
                .await
        } else {
            return Err(CaptchaError::Config(
                "captcha_code manager is not initialized".to_string(),
            ));
        };

        match yh_fast_kv_storage_hub::api::helpers::incr_ex(&key, 3600).await {
            Ok(count) if count > Self::u64_to_i64_saturating(threshold) => {
                let err_msg = format!(
                    "Suspicious scanning behavior detected from IP [{}]: requesting too many different targets (count: {})",
                    client_ip, count
                );
                yh_console_log::yhlog("error", &err_msg);

                let blacklist_duration =
                    if let Some(mgr) = crate::config::get_captcha_code_config_manager() {
                        mgr.with_config(|c| c.get_ip_blacklist_duration()).await
                    } else {
                        return Err(CaptchaError::Config(
                            "captcha_code manager is not initialized".to_string(),
                        ));
                    };
                if let Some(guard) = yh_safeaccess_guard::get_global_service() {
                    guard
                        .add_to_list(
                            yh_safeaccess_guard::GuardListType::Blacklist,
                            yh_safeaccess_guard::SubjectType::Ip,
                            client_ip,
                            blacklist_duration,
                            Some("suspicious_scanning"),
                        )
                        .await;
                }

                if let Some(logger) = yh_journal_log::get_global_logger() {
                    logger
                        .log_event(LogEvent {
                            user_id: "SYSTEM".into(),
                            journal_type: JournalType::Security,
                            action: "CAPTCHA_SECURITY_AUTO_BLOCK".into(),
                            src: client_ip.into(),
                            dst: Some("IP_BLACKLIST".into()),
                            success: true,
                            error: Some(err_msg.into()),
                        })
                        .await;
                }
                return Err(CaptchaError::RateLimit(
                    "ERR_SUSPICIOUS_ACTIVITY".to_string(),
                ));
            }
            _ => {}
        }
        Ok(())
    }

    pub async fn check_resend_cooldown(target: &str) -> Result<(), CaptchaError> {
        let key = format!("{}:resend:cooldown:{}", KEY_PREFIX, target);
        if let Ok(exists) = yh_fast_kv_storage_hub::api::helpers::exists(&key).await
            && exists
        {
            return Err(CaptchaError::RateLimit(
                "ERR_RESEND_TOO_FREQUENT".to_string(),
            ));
        }
        Ok(())
    }
    pub async fn record_resend_cooldown(target: &str) {
        let cooldown = if let Some(mgr) = crate::config::get_captcha_code_config_manager() {
            mgr.with_config(|c| c.get_resend_cooldown()).await
        } else {
            yh_console_log::yhlog(
                "error",
                "captcha_code manager is not initialized during record_resend_cooldown",
            );
            return;
        };
        let key = format!("{}:resend:cooldown:{}", KEY_PREFIX, target);
        let _ = yh_fast_kv_storage_hub::api::helpers::set_json(&key, &true, Some(cooldown)).await;
    }

    pub async fn clear_resend_cooldown(target: &str) {
        let key = format!("{}:resend:cooldown:{}", KEY_PREFIX, target);
        let _ = yh_fast_kv_storage_hub::api::helpers::del(&key).await;
    }
    pub async fn check_verification_failure(
        target: &str,
        client_ip: Option<&str>,
        user_id: Option<&str>,
        client_id: Option<&str>,
    ) -> Result<(), CaptchaError> {
        let (max_failures_ip, max_failures) =
            if let Some(mgr) = crate::config::get_captcha_code_config_manager() {
                mgr.with_config(|c| {
                    (
                        c.get_max_verification_failures_ip(),
                        c.get_max_verification_failures(),
                    )
                })
                .await
            } else {
                return Err(CaptchaError::Config(
                    "captcha_code manager is not initialized".to_string(),
                ));
            };

        if let Some(guard) = yh_safeaccess_guard::get_global_service() {
            if let Some(ip) = client_ip
                && guard
                    .is_in_list(
                        yh_safeaccess_guard::GuardListType::Blacklist,
                        yh_safeaccess_guard::SubjectType::Ip,
                        ip,
                    )
                    .await
            {
                return Err(CaptchaError::Verification("ERR_IP_BLOCKED".to_string()));
            }
            if let Some(uid) = user_id
                && guard
                    .is_in_list(
                        yh_safeaccess_guard::GuardListType::Blacklist,
                        yh_safeaccess_guard::SubjectType::Uid,
                        uid,
                    )
                    .await
            {
                return Err(CaptchaError::Verification("ERR_USER_BLOCKED".to_string()));
            }
            if let Some(cid) = client_id
                && guard
                    .is_in_list(
                        yh_safeaccess_guard::GuardListType::Blacklist,
                        yh_safeaccess_guard::SubjectType::Cid,
                        cid,
                    )
                    .await
            {
                return Err(CaptchaError::Verification("ERR_DEVICE_BLOCKED".to_string()));
            }
            if guard
                .is_in_list(
                    yh_safeaccess_guard::GuardListType::Blacklist,
                    yh_safeaccess_guard::SubjectType::Target,
                    target,
                )
                .await
            {
                return Err(CaptchaError::Verification("ERR_TARGET_BLOCKED".to_string()));
            }
        }

        if let Some(ip) = client_ip {
            let ip_key = get_ip_fail_lock_key(ip);
            if let Ok(Some(fail_count)) =
                yh_fast_kv_storage_hub::api::helpers::get_json::<u64>(&ip_key).await
                && fail_count >= max_failures_ip
            {
                yh_console_log::yhlog(
                    "warn",
                    &format!("IP [{}] is temporarily locked due to too many failures", ip),
                );
                return Err(CaptchaError::Verification("ERR_IP_LOCKED".to_string()));
            }
        }

        let key = get_fail_lock_key(target);
        if let Ok(Some(fail_count)) =
            yh_fast_kv_storage_hub::api::helpers::get_json::<u64>(&key).await
            && fail_count >= max_failures
        {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "Target [{}] is temporarily locked due to too many failures",
                    target
                ),
            );
            return Err(CaptchaError::Verification("ERR_TARGET_LOCKED".to_string()));
        }
        Ok(())
    }
    pub async fn record_verification_failure(
        target: &str,
        client_ip: Option<&str>,
        user_id: Option<&str>,
        client_id: Option<&str>,
    ) {
        let (cooldown, blacklist_duration, thresholds) =
            if let Some(mgr) = crate::config::get_captcha_code_config_manager() {
                mgr.with_config(|c| {
                    (
                        c.get_verification_failure_cooldown(),
                        c.get_ip_blacklist_duration(),
                        (
                            c.get_ip_blacklist_threshold(),
                            c.get_ip_high_risk_threshold(),
                            c.get_user_id_blacklist_threshold(),
                            c.get_user_id_high_risk_threshold(),
                            c.get_client_id_blacklist_threshold(),
                            c.get_client_id_high_risk_threshold(),
                            c.get_target_blacklist_threshold(),
                            c.get_target_high_risk_threshold(),
                        ),
                    )
                })
                .await
            } else {
                yh_console_log::yhlog(
                    "error",
                    "captcha_code manager is not initialized during record_verification_failure",
                );
                return;
            };

        let key = get_fail_lock_key(target);
        if let Ok(count) = yh_fast_kv_storage_hub::api::helpers::incr_ex(&key, cooldown).await {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "Verification failure [Target: {}], count: {}",
                    target, count
                ),
            );
        }

        let subjects = vec![
            (
                yh_safeaccess_guard::SubjectType::Ip,
                client_ip,
                thresholds.0,
                thresholds.1,
            ),
            (
                yh_safeaccess_guard::SubjectType::Uid,
                user_id,
                thresholds.2,
                thresholds.3,
            ),
            (
                yh_safeaccess_guard::SubjectType::Cid,
                client_id,
                thresholds.4,
                thresholds.5,
            ),
            (
                yh_safeaccess_guard::SubjectType::Target,
                Some(target),
                thresholds.6,
                thresholds.7,
            ),
        ];
        for (s_type, val_opt, black_limit, high_limit) in subjects {
            if let Some(val) = val_opt {
                let s_key = format!("{}:fail:{}:{}", KEY_PREFIX, s_type, val);
                if let Ok(count) =
                    yh_fast_kv_storage_hub::api::helpers::incr_ex(&s_key, cooldown).await
                    && let Some(guard) = yh_safeaccess_guard::get_global_service()
                {
                    let (reason, block_type) = if count >= black_limit as i64 {
                        (Some("high_failure_rate"), Some("BLACKLIST"))
                    } else if count >= high_limit as i64 {
                        (Some("suspicious_failure_rate"), Some("HIGH_RISK"))
                    } else {
                        (None, None)
                    };
                    if let Some(r) = reason {
                        let list_type = if block_type == Some("BLACKLIST") {
                            yh_safeaccess_guard::GuardListType::Blacklist
                        } else {
                            yh_safeaccess_guard::GuardListType::HighRisk
                        };
                        guard
                            .add_to_list(list_type, s_type, val, blacklist_duration, Some(r))
                            .await;
                    }

                    if let Some(bt) = block_type
                        && let Some(logger) = yh_journal_log::get_global_logger()
                    {
                        logger
                            .log_event(LogEvent {
                                user_id: match user_id {
                                    Some(uid) => uid.into(),
                                    None => "GUEST".into(),
                                },
                                journal_type: JournalType::Security,
                                action: "CAPTCHA_VERIFY_AUTO_BLOCK".into(),
                                src: val.into(),
                                dst: Some(bt.into()),
                                success: true,
                                error: Some(
                                    format!(
                                        "Subject [{:?}] reached failure threshold: {}/{}",
                                        s_type, count, black_limit
                                    )
                                    .into(),
                                ),
                            })
                            .await;
                    }
                }
            }
        }
    }
    pub async fn clear_verification_failure(target: &str, client_ip: Option<&str>) {
        let key = get_fail_lock_key(target);
        let _ = yh_fast_kv_storage_hub::api::helpers::del(&key).await;
        if let Some(ip) = client_ip {
            let _ = yh_fast_kv_storage_hub::api::helpers::del(&get_ip_fail_lock_key(ip)).await;
        }
    }
    pub async fn check_rate_limit(
        user_id: Option<&str>,
        target: &str,
        client_ip: &str,
        client_id: Option<&str>,
    ) -> Result<(), CaptchaError> {
        let (
            limit_ip_cooldown,
            limit_ip_max,
            limit_client_cooldown,
            limit_client_max,
            limit_target_cooldown,
            limit_target_max,
            limit_user_cooldown,
            limit_user_max,
        ) = if let Some(mgr) = crate::config::get_captcha_code_config_manager() {
            mgr.with_config(|c| {
                let limit_ip = c.get_limit_ip();
                let limit_client = c.get_limit_client();
                let limit_target = c.get_limit_target();
                let limit_user = c.get_limit_user();
                (
                    limit_ip.cooldown,
                    limit_ip.max_requests,
                    limit_client.cooldown,
                    limit_client.max_requests,
                    limit_target.cooldown,
                    limit_target.max_requests,
                    limit_user.cooldown,
                    limit_user.max_requests,
                )
            })
            .await
        } else {
            return Err(CaptchaError::Config(
                "captcha_code manager is not initialized".to_string(),
            ));
        };

        Self::check_suspicious_behavior(client_ip).await?;

        let ip_key = get_ratelimit_key("ip", client_ip);
        if let Err(e) = Self::check_sliding_window(&ip_key, limit_ip_cooldown, limit_ip_max).await {
            yh_console_log::yhlog(
                "warn",
                &format!("IP Rate Limit triggered for [{}]: {}", client_ip, e),
            );
            return Err(e);
        }

        if let Some(cid) = client_id {
            let client_key = get_ratelimit_key("client", cid);
            if let Err(e) =
                Self::check_sliding_window(&client_key, limit_client_cooldown, limit_client_max)
                    .await
            {
                yh_console_log::yhlog(
                    "warn",
                    &format!("Client Rate Limit triggered for [{}]: {}", cid, e),
                );
                return Err(e);
            }
        }

        Self::check_global_limit().await?;


        let target_key = get_ratelimit_key("target", target);
        Self::check_sliding_window(&target_key, limit_target_cooldown, limit_target_max).await?;


        if let Some(uid) = user_id {
            let user_key = get_ratelimit_key("user", uid);
            Self::check_sliding_window(&user_key, limit_user_cooldown, limit_user_max).await?;
        }
        Ok(())
    }
}
pub struct VerificationCodeService;
impl VerificationCodeService {

    pub fn normalize_ip(ip: &str) -> String {
        if let Ok(parsed) = IpAddr::from_str(ip.trim()) {
            parsed.to_string().to_lowercase()
        } else {
            ip.trim().to_lowercase()
        }
    }

    pub fn normalize_target(target: &str, target_type: &TargetType) -> String {
        match target_type {
            TargetType::Email => target.trim().to_lowercase(),
            TargetType::Phone => {

                if let Ok(phone) = phonenumber::parse(None, target) {
                    phone.format().mode(phonenumber::Mode::E164).to_string()
                } else {

                    target
                        .chars()
                        .filter(|c| c.is_ascii_digit() || *c == '+')
                        .collect()
                }
            }
            TargetType::Graphic => Self::normalize_ip(target),
        }
    }

    pub(crate) fn get_current_timestamp() -> Result<u64, CaptchaError> {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .map_err(|e| {
                yh_console_log::yhlog(
                    "error",
                    &format!("CRITICAL: System clock rewind detected: {}", e),
                );
                CaptchaError::Internal(
                    "System time error. Please contact administrator.".to_string(),
                )
            })
    }
    async fn generate_code() -> Result<Arc<str>, CaptchaError> {
        let pool = if let Some(mgr) = crate::config::get_captcha_code_config_manager() {
            mgr.with_config(|c| c.get_char_pool_text().to_string())
                .await
        } else {
            yh_console_log::yhlog(
                "error",
                "CRITICAL: Captcha configuration manager missing during code generation",
            );
            return Err(CaptchaError::Config(
                "Service configuration unavailable".into(),
            ));
        };
        let safe_length = DEFAULT_CODE_LENGTH;
        let mut rng = rand::rng();
        let pool_chars: Vec<char> = pool.chars().collect();
        if pool_chars.is_empty() {
            return Err(CaptchaError::Config(
                "Text captcha character pool is empty".into(),
            ));
        }
        let first_char_pool: Vec<char> =
            pool_chars.iter().copied().filter(|ch| *ch != '0').collect();
        if first_char_pool.is_empty() {
            return Err(CaptchaError::Config(
                "Text captcha character pool cannot satisfy first-character constraints".into(),
            ));
        }
        let mut code = String::with_capacity(safe_length);

        let first_idx = rng.random_range(0..first_char_pool.len());
        let first_char = first_char_pool.get(first_idx).copied().ok_or_else(|| {
            CaptchaError::Internal("Failed to select first captcha character".to_string())
        })?;
        code.push(first_char);
        for _ in 1..safe_length {
            let idx = rng.random_range(0..pool_chars.len());
            let ch = pool_chars.get(idx).copied().ok_or_else(|| {
                CaptchaError::Internal("Failed to select captcha character".to_string())
            })?;
            code.push(ch);
        }
        Ok(code.into())
    }
    pub(crate) async fn encode_code_info(
        info: &VerificationCodeInfo,
    ) -> Result<String, CaptchaError> {
        let json_data = serde_json::to_vec(info)?;
        let key_bytes = crate::config::get_primary_key()
            .await
            .ok_or_else(|| CaptchaError::Config("Primary encryption key not found".to_string()))?;
        let key = Key::from_slice(&key_bytes);
        let cipher = ChaCha20Poly1305::new(key);
        let nonce = ChaCha20Poly1305::generate_nonce(&mut OsRng);
        let ciphertext = cipher
            .encrypt(&nonce, json_data.as_ref())
            .map_err(|e| CaptchaError::Encryption(e.to_string()))?;
        let mut combined = Vec::with_capacity(AEAD_NONCE_LEN + ciphertext.len());
        combined.extend_from_slice(&nonce);
        combined.extend_from_slice(&ciphertext);
        Ok(BASE64.encode(&combined))
    }
    pub(crate) async fn decode_code_info(
        encoded_data: &str,
        context_ip: Option<&str>,
    ) -> Result<VerificationCodeInfo, CaptchaError> {

        if encoded_data.len() > MAX_TOKEN_LEN {
            let ip_for_log = context_ip.unwrap_or("unknown");
            yh_console_log::yhlog(
                "error",
                &format!(
                    "Security: Rejected oversized token ({} bytes). IP: {}",
                    encoded_data.len(),
                    ip_for_log
                ),
            );
            return Err(CaptchaError::Encryption("Invalid token size".to_string()));
        }
        let timeout_ms = if let Some(mgr) = crate::config::get_captcha_code_config_manager() {
            mgr.with_config(|c| c.get_token_decrypt_timeout_ms()).await
        } else {
            return Err(CaptchaError::Config(
                "captcha_code manager is not initialized".to_string(),
            ));
        };
        let future = async {
            let encrypted_data = BASE64
                .decode(encoded_data)
                .map_err(|e| CaptchaError::Encryption(e.to_string()))?;
            if encrypted_data.len() < AEAD_NONCE_LEN {
                return Err(CaptchaError::Encryption("Invalid data length".to_string()));
            }
            let (nonce_bytes, ciphertext) = encrypted_data.split_at(AEAD_NONCE_LEN);
            let nonce = Nonce::from_slice(nonce_bytes);
            let key_bytes = crate::config::get_primary_key().await.ok_or_else(|| {
                CaptchaError::Config("Primary encryption key not found".to_string())
            })?;
            let key = Key::from_slice(&key_bytes);
            let cipher = ChaCha20Poly1305::new(key);
            let plaintext = cipher.decrypt(nonce, ciphertext).map_err(|e| {
                CaptchaError::Encryption(format!(
                    "Decryption failed: {}. Key may have been changed.",
                    e
                ))
            })?;
            Ok(serde_json::from_slice::<VerificationCodeInfo>(&plaintext)?)
        };
        match tokio::time::timeout(std::time::Duration::from_millis(timeout_ms), future).await {
            Ok(res) => res,
            Err(_) => {
                let ip_for_log = context_ip.unwrap_or("unknown");
                yh_console_log::yhlog(
                    "error",
                    &format!(
                        "Security: Token decryption timed out (possible DoS attempt). IP: {}",
                        ip_for_log
                    ),
                );
                Err(CaptchaError::Encryption("DECRYPTION_TIMEOUT".into()))
            }
        }
    }
    pub async fn generate_verification_token(
        user_id: Option<Arc<str>>,
        target: &str,
        target_type: TargetType,
        client_ip: &str,
        client_id: Option<&str>,
    ) -> Result<String, CaptchaError> {
        let normalized_target = Self::normalize_target(target, &target_type);

        let current_time = Self::get_current_timestamp()?;
        let uid = uuid::Uuid::now_v7();
        let info = VerificationCodeInfo {
            uid,
            code_hash: VerificationCodeInfo::hash_code("VERIFIED_SESS", &uid),
            expires_at: current_time + DEFAULT_VERIFY_TOKEN_EXPIRES_IN,
            target: normalized_target.into(),
            user_id,
            target_type,
            client_ip: client_ip.into(),
            client_id: client_id.map(|id| id.into()),
            max_attempts: 1,
        };
        Self::encode_code_info(&info).await
    }
    pub async fn invalidate_token(token: &str, client_ip: Option<&str>) {

        if let Ok(info) = Self::decode_code_info(token, client_ip).await {
            let usage_key = get_token_used_key(&info.uid);

            let _ =
                yh_fast_kv_storage_hub::api::helpers::set_json(&usage_key, &true, Some(600)).await;
            RateLimitService::clear_resend_cooldown(&info.target).await;
        }
    }
    pub async fn verify_token(
        token: &str,
        client_ip: Option<&str>,
        client_id: Option<&str>,
    ) -> VerifyCaptchaCodeResult {
        Self::verify_captcha_code(token, "VERIFIED_SESS", client_ip, client_id).await
    }

    pub async fn verify_captcha_code_batch(
        items: Vec<(String, String)>,
        client_ip: Option<&str>,
        client_id: Option<&str>,
    ) -> Vec<VerifyCaptchaCodeResult> {
        use futures::StreamExt;
        let max_batch = if let Some(mgr) = crate::config::get_captcha_code_config_manager() {
            mgr.with_config(|c| c.get_max_batch_size()).await
        } else {
            yh_console_log::yhlog(
                "error",
                "captcha_code manager is not initialized during batch verify",
            );
            return vec![];
        };

        if items.len() > max_batch {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "Batch verification rejected: size {} exceeds limit {}",
                    items.len(),
                    max_batch
                ),
            );
            return vec![];
        }

        if let Some(ip) = client_ip {
            let batch_limit_key = format!("{}:ratelimit:batch:{}", KEY_PREFIX, ip);
            if RateLimitService::check_fixed_window(&batch_limit_key, 60, 5)
                .await
                .is_err()
            {
                yh_console_log::yhlog(
                    "warn",
                    &format!("Batch verification rate limit triggered for IP [{}]", ip),
                );
                return vec![];
            }
        }

        futures::stream::iter(items)
            .map(|(token, code)| async move {
                Self::verify_captcha_code(&token, &code, client_ip, client_id).await
            })
            .buffer_unordered(10)
            .collect::<Vec<_>>()
            .await
    }
    pub async fn send_captcha_code(
        user_id: Option<Arc<str>>,
        target: &str,
        target_type: TargetType,
        client_ip: &str,
        client_id: Option<&str>,
        scene: Option<&str>,
    ) -> Result<SendCaptchaCodeResult, CaptchaError> {
        let normalized_target = Self::normalize_target(target, &target_type);

        RateLimitService::check_rate_limit(
            user_id.as_deref(),
            &normalized_target,
            client_ip,
            client_id,
        )
        .await?;

        RateLimitService::check_resend_cooldown(&normalized_target).await?;
        let code = Self::generate_code().await?;

        let current_time = Self::get_current_timestamp()?;
        let expires_in = if let Some(mgr) = crate::config::get_captcha_code_config_manager() {
            mgr.with_config(|c| c.get_expires_in()).await
        } else {
            return Err(CaptchaError::Config(
                "captcha_code manager is not initialized".to_string(),
            ));
        };
        let uid = uuid::Uuid::now_v7();
        let target_arc: Arc<str> = normalized_target.into();
        let info = VerificationCodeInfo {
            uid,
            code_hash: VerificationCodeInfo::hash_code(code.as_ref(), &uid),
            expires_at: current_time + expires_in,
            target: target_arc,
            user_id,
            target_type,
            client_ip: client_ip.into(),
            client_id: client_id.map(|id| id.into()),
            max_attempts: 1,
        };
        let token = Self::encode_code_info(&info).await?;
        let msg_target = match target_type {
            TargetType::Email => MsgTarget::Email(info.target.to_string()),
            TargetType::Phone => MsgTarget::Phone(info.target.to_string()),
            TargetType::Graphic => {
                return Err(CaptchaError::InvalidTarget(
                    "Graphic type not supported for message sending".to_string(),
                ));
            }
        };
        let message = VerificationMessage {
            target: msg_target,
            code: Arc::from(code.as_ref()),
            scene: Arc::from(scene.unwrap_or("verification_code")),
            user_id: info.user_id.clone(),
            client_ip: Some(Arc::from(client_ip)),
            client_id: client_id.map(Arc::from),
            expires_in_secs: expires_in,
        };
        DefaultMsgProvider
            .send_verification_code(&message)
            .await
            .map_err(CaptchaError::MessageSend)?;

        RateLimitService::record_resend_cooldown(info.target.as_ref()).await;
        Ok(SendCaptchaCodeResult {
            token,
            target: info.target,
            target_type,
            code_length: code.len(),
        })
    }
    pub async fn verify_captcha_code(
        token: &str,
        input_code: &str,
        client_ip: Option<&str>,
        client_id: Option<&str>,
    ) -> VerifyCaptchaCodeResult {
        let info = match Self::decode_code_info(token, client_ip).await {
            Ok(info) => info,
            Err(e) => {
                let biz_code = e.biz_code();

                if let CaptchaError::Encryption(ref msg) = e
                    && msg == "DECRYPTION_TIMEOUT"
                {
                    RateLimitService::record_verification_failure(
                        "SECURITY:DECRYPTION_TIMEOUT",
                        client_ip,
                        None,
                        client_id,
                    )
                    .await;
                }
                return VerifyCaptchaCodeResult {
                    success: false,
                    message: format!("Invalid security token: {}", e),
                    biz_code: Some(Arc::from(biz_code)),
                    token_invalidated: true,
                    user_id: None,
                    target: None,
                    target_type: None,
                };
            }
        };
        let usage_key = get_token_used_key(&info.uid);
        let is_used = match yh_fast_kv_storage_hub::api::helpers::get_json::<bool>(&usage_key).await
        {
            Ok(Some(used)) => used,
            Ok(None) => false,
            Err(e) => {
                yh_console_log::yhlog("warn", &format!("Failed to read token usage state: {}", e));
                false
            }
        };
        if is_used {
            return VerifyCaptchaCodeResult {
                success: false,
                message: "ERR_TOKEN_USED".to_string(),
                biz_code: Some(Arc::from("TOKEN_USED")),
                token_invalidated: true,
                user_id: None,
                target: Some(info.target),
                target_type: Some(info.target_type),
            };
        }

        if let Some(ip) = client_ip {
            let normalized_ip = Self::normalize_ip(ip);
            if info.client_ip.to_lowercase() != normalized_ip {
                return VerifyCaptchaCodeResult {
                    success: false,
                    message: "ERR_IP_MISMATCH".to_string(),
                    biz_code: Some(Arc::from("IP_MISMATCH")),
                    token_invalidated: true,
                    user_id: None,
                    target: Some(info.target),
                    target_type: Some(info.target_type),
                };
            }
        }
        if let Some(token_cid) = info.client_id.as_ref()
            && let Some(current_cid) = client_id
            && token_cid.as_ref() != current_cid
        {
            return VerifyCaptchaCodeResult {
                success: false,
                message: "ERR_DEVICE_MISMATCH".to_string(),
                biz_code: Some(Arc::from("DEVICE_MISMATCH")),
                token_invalidated: true,
                user_id: None,
                target: Some(info.target),
                target_type: Some(info.target_type),
            };
        }
        if let Err(e) = RateLimitService::check_verification_failure(
            &info.target,
            client_ip,
            info.user_id.as_deref(),
            info.client_id.as_deref(),
        )
        .await
        {
            return VerifyCaptchaCodeResult {
                success: false,
                message: e.to_string(),
                biz_code: Some(Arc::from(e.biz_code())),
                token_invalidated: true,
                user_id: None,
                target: Some(info.target),
                target_type: Some(info.target_type),
            };
        }

        let current_time = match Self::get_current_timestamp() {
            Ok(t) => t,
            Err(_) => {
                return VerifyCaptchaCodeResult {
                    success: false,
                    message: "System time error. Please try again later.".to_string(),
                    biz_code: Some(Arc::from("INTERNAL_ERROR")),
                    token_invalidated: true,
                    user_id: None,
                    target: Some(info.target),
                    target_type: Some(info.target_type),
                };
            }
        };
        if current_time > info.expires_at {
            return VerifyCaptchaCodeResult {
                success: false,
                message: "ERR_TOKEN_EXPIRED".to_string(),
                biz_code: Some(Arc::from("TOKEN_EXPIRED")),
                token_invalidated: true,
                user_id: None,
                target: Some(info.target),
                target_type: Some(info.target_type),
            };
        }


        if info.expires_at.saturating_sub(current_time) > 3600 * 24 {
            return VerifyCaptchaCodeResult {
                success: false,
                message: "ERR_INVALID_LIFETIME".to_string(),
                biz_code: Some(Arc::from("INVALID_TOKEN")),
                token_invalidated: true,
                user_id: None,
                target: Some(info.target),
                target_type: Some(info.target_type),
            };
        }

        let usage_ttl = (info.expires_at.saturating_sub(current_time) + TTL_BUFFER)
            .clamp(MIN_USAGE_TTL, MAX_USAGE_TTL);
        let input_hash = VerificationCodeInfo::hash_code(input_code, &info.uid);

        if input_hash
            .as_bytes()
            .ct_eq(info.code_hash.as_bytes())
            .into()
        {

            match yh_fast_kv_storage_hub::api::helpers::set_json_nx(
                &usage_key,
                &true,
                Some(usage_ttl),
            )
            .await
            {
                Ok(true) => {
                    RateLimitService::clear_verification_failure(&info.target, client_ip).await;
                    let _ = yh_fast_kv_storage_hub::api::helpers::del(&get_token_attempts_key(
                        &info.uid,
                    ))
                    .await;
                    VerifyCaptchaCodeResult {
                        success: true,
                        message: "OK".to_string(),
                        biz_code: None,
                        token_invalidated: true,
                        user_id: info.user_id,
                        target: Some(info.target),
                        target_type: Some(info.target_type),
                    }
                }
                _ => VerifyCaptchaCodeResult {
                    success: false,
                    message: "ERR_TOKEN_CONCURRENT_USE".to_string(),
                    biz_code: Some(Arc::from("TOKEN_CONCURRENT_USE")),
                    token_invalidated: true,
                    user_id: None,
                    target: Some(info.target),
                    target_type: Some(info.target_type),
                },
            }
        } else {
            RateLimitService::record_verification_failure(
                &info.target,
                client_ip,
                info.user_id.as_deref(),
                info.client_id.as_deref(),
            )
            .await;
            let mut should_invalidate = true;
            let max_attempts = info.max_attempts;
            if max_attempts > 1 {
                let attempts_key = get_token_attempts_key(&info.uid);
                if let Ok(current_attempts) =
                    yh_fast_kv_storage_hub::api::helpers::incr(&attempts_key).await
                {
                    if current_attempts == 1 {
                        let _ =
                            yh_fast_kv_storage_hub::api::helpers::expire(&attempts_key, usage_ttl)
                                .await;
                    }
                    if RateLimitService::i64_to_u8_saturating(current_attempts) < max_attempts {
                        should_invalidate = false;
                        yh_console_log::yhlog(
                            "info",
                            &format!(
                                "Verification failed, attempts: {}/{}",
                                current_attempts, max_attempts
                            ),
                        );
                    } else {
                        yh_console_log::yhlog(
                            "warn",
                            &format!(
                                "Max attempts reached ({}), invalidating token",
                                max_attempts
                            ),
                        );
                    }
                }
            }
            if should_invalidate {
                let _ = yh_fast_kv_storage_hub::api::helpers::set_json_nx(
                    &usage_key,
                    &true,
                    Some(usage_ttl),
                )
                .await;
                let _ =
                    yh_fast_kv_storage_hub::api::helpers::del(&get_token_attempts_key(&info.uid))
                        .await;
            }
            VerifyCaptchaCodeResult {
                success: false,
                message: if should_invalidate {
                    "ERR_INVALID_CODE".to_string()
                } else {
                    "ERR_INVALID_CODE_RETRY".to_string()
                },
                biz_code: Some(Arc::from("INVALID_CAPTCHA")),
                token_invalidated: should_invalidate,
                user_id: None,
                target: Some(info.target),
                target_type: Some(info.target_type),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;


    #[test]
    fn test_normalize_ip_ipv4() {
        assert_eq!(
            VerificationCodeService::normalize_ip("192.168.1.1"),
            "192.168.1.1"
        );
    }

    #[test]
    fn test_normalize_ip_ipv4_with_whitespace() {
        assert_eq!(
            VerificationCodeService::normalize_ip("  192.168.1.1  "),
            "192.168.1.1"
        );
    }

    #[test]
    fn test_normalize_ip_ipv6() {
        let result =
            VerificationCodeService::normalize_ip("2001:0db8:85a3:0000:0000:8a2e:0370:7334");
        assert!(result.contains(':'));
    }

    #[test]
    fn test_normalize_ip_ipv6_uppercase() {
        let result = VerificationCodeService::normalize_ip("2001:0DB8:85A3::8A2E:0370:7334");
        assert!(result.to_lowercase() == result);
    }

    #[test]
    fn test_normalize_ip_invalid_returns_as_is() {

        let result = VerificationCodeService::normalize_ip("  INVALID_IP  ");
        assert_eq!(result, "invalid_ip");
    }


    #[test]
    fn test_normalize_target_email() {
        let result =
            VerificationCodeService::normalize_target("  TEST@EXAMPLE.COM  ", &TargetType::Email);
        assert_eq!(result, "test@example.com");
    }

    #[test]
    fn test_normalize_target_email_preserves_plus() {
        let result =
            VerificationCodeService::normalize_target("User+Tag@Example.COM", &TargetType::Email);
        assert_eq!(result, "user+tag@example.com");
    }

    #[test]
    fn test_normalize_target_phone() {

        let result = VerificationCodeService::normalize_target("13812345678", &TargetType::Phone);
        assert!(result.chars().all(|c| c.is_ascii_digit() || c == '+'));
    }

    #[test]
    fn test_normalize_target_phone_with_spaces() {
        let result =
            VerificationCodeService::normalize_target("  138 1234 5678  ", &TargetType::Phone);
        assert!(result.chars().all(|c| c.is_ascii_digit() || c == '+'));
    }

    #[test]
    fn test_normalize_target_phone_international() {
        let result = VerificationCodeService::normalize_target("+12125551234", &TargetType::Phone);
        assert!(result.starts_with('+'));
    }

    #[test]
    fn test_normalize_target_graphic_uses_ip() {

        let result = VerificationCodeService::normalize_target("192.168.1.1", &TargetType::Graphic);
        assert_eq!(result, "192.168.1.1");
    }


    #[test]
    fn test_hash_code_produces_consistent_hash() {
        let uid = Uuid::now_v7();
        let hash1 = VerificationCodeInfo::hash_code("123456", &uid);
        let hash2 = VerificationCodeInfo::hash_code("123456", &uid);
        assert_eq!(hash1, hash2);
    }

    #[test]
    fn test_hash_code_different_codes() {
        let uid = Uuid::now_v7();
        let hash1 = VerificationCodeInfo::hash_code("123456", &uid);
        let hash2 = VerificationCodeInfo::hash_code("654321", &uid);
        assert_ne!(hash1, hash2);
    }

    #[test]
    fn test_hash_code_different_salts() {
        let uid1 = Uuid::now_v7();
        let uid2 = Uuid::now_v7();
        let hash1 = VerificationCodeInfo::hash_code("123456", &uid1);
        let hash2 = VerificationCodeInfo::hash_code("123456", &uid2);

        assert_ne!(hash1, hash2);
    }

    #[test]
    fn test_hash_code_is_sha256_hex() {
        let uid = Uuid::now_v7();
        let hash = VerificationCodeInfo::hash_code("123456", &uid);

        assert_eq!(hash.len(), 64);
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn test_hash_code_case_insensitive() {
        let uid = Uuid::now_v7();
        let hash1 = VerificationCodeInfo::hash_code("ABC", &uid);
        let hash2 = VerificationCodeInfo::hash_code("abc", &uid);

        assert_eq!(hash1, hash2);
    }

    #[test]
    fn test_hash_code_empty_code() {
        let uid = Uuid::now_v7();
        let hash = VerificationCodeInfo::hash_code("", &uid);
        assert_eq!(hash.len(), 64);
    }


    #[test]
    fn test_get_current_timestamp_returns_valid() {
        let result = VerificationCodeService::get_current_timestamp();
        assert!(result.is_ok());
        let ts = match result {
            Ok(v) => v,
            Err(e) => panic!("get_current_timestamp should succeed: {}", e),
        };

        assert!(ts > 1577836800);
    }
}
