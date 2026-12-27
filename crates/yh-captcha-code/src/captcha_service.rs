use crate::config::get_captcha_code_config_manager;
use crate::error::CaptchaError;
use crate::verification_code_service::{
    DEFAULT_CODE_LENGTH, RateLimitService, TargetType, VerificationCodeInfo,
    VerificationCodeService, VerifyCaptchaCodeResult,
};
use captcha::Captcha;
use captcha::filters::{Dots, Noise, Wave};
use once_cell::sync::Lazy;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use tokio::sync::Mutex as TokioMutex;
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema, Clone, Copy, PartialEq)]
pub enum CaptchaDifficulty {
    Easy,
    Medium,
    Hard,
}
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema, Clone)]
pub struct GraphicCaptcha {
    pub token: String,
    pub image_base64: String,
    pub captcha_type: String,
    pub turnstile_site_key: Option<String>,
}
#[derive(Debug, Clone, Default)]
pub struct CaptchaRiskContext<'a> {
    pub user_id: Option<&'a str>,
    pub target: Option<&'a str>,
}

struct PreGeneratedCaptcha {
    code: String,
    image_base64: String,
}
pub struct CaptchaService;


struct CaptchaPool {
    easy: TokioMutex<VecDeque<PreGeneratedCaptcha>>,
    medium: TokioMutex<VecDeque<PreGeneratedCaptcha>>,
    hard: TokioMutex<VecDeque<PreGeneratedCaptcha>>,
}
static POOL: Lazy<CaptchaPool> = Lazy::new(|| CaptchaPool {
    easy: TokioMutex::new(VecDeque::with_capacity(50)),
    medium: TokioMutex::new(VecDeque::with_capacity(50)),
    hard: TokioMutex::new(VecDeque::with_capacity(50)),
});
static FILLER_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static GEN_SEMAPHORE: Lazy<tokio::sync::Semaphore> = Lazy::new(|| tokio::sync::Semaphore::new(8));
const EMERGENCY_FILL_THRESHOLD_RATIO: usize = 4;
const PREWARM_RATIO: usize = 2;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CaptchaProvider {
    Builtin,
    Turnstile,
}
impl CaptchaProvider {
    fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "builtin" => Some(Self::Builtin),
            "turnstile" => Some(Self::Turnstile),
            _ => None,
        }
    }
}
#[derive(Debug, Deserialize)]
struct TurnstileVerifyResponse {
    success: bool,
    #[serde(rename = "error-codes", default)]
    error_codes: Vec<String>,
}
impl CaptchaService {
    async fn get_provider() -> Result<CaptchaProvider, CaptchaError> {
        let mgr = get_captcha_code_config_manager()
            .ok_or_else(|| CaptchaError::Config("Service configuration unavailable".to_string()))?;
        let provider = mgr
            .with_config(|c| c.get_captcha_provider().to_string())
            .await;
        CaptchaProvider::parse(&provider).ok_or_else(|| {
            CaptchaError::Config(format!("Unsupported captcha provider: {}", provider))
        })
    }
    fn difficulty_rank(difficulty: CaptchaDifficulty) -> u8 {
        match difficulty {
            CaptchaDifficulty::Easy => 0,
            CaptchaDifficulty::Medium => 1,
            CaptchaDifficulty::Hard => 2,
        }
    }
    fn difficulty_from_risk(risk: yh_safeaccess_guard::RiskLevel) -> CaptchaDifficulty {
        match risk {
            yh_safeaccess_guard::RiskLevel::Critical | yh_safeaccess_guard::RiskLevel::High => {
                CaptchaDifficulty::Hard
            }
            yh_safeaccess_guard::RiskLevel::Medium => CaptchaDifficulty::Medium,
            yh_safeaccess_guard::RiskLevel::Low => CaptchaDifficulty::Easy,
        }
    }
    fn max_difficulty(left: CaptchaDifficulty, right: CaptchaDifficulty) -> CaptchaDifficulty {
        if Self::difficulty_rank(left) >= Self::difficulty_rank(right) {
            left
        } else {
            right
        }
    }

    async fn ensure_filler_started() {
        if FILLER_STARTED
            .compare_exchange(
                false,
                true,
                std::sync::atomic::Ordering::SeqCst,
                std::sync::atomic::Ordering::SeqCst,
            )
            .is_ok()
        {
            tokio::spawn(async move {
                yh_console_log::yhlog(
                    "info",
                    "Starting captcha pre-generation filler task (Perpetual Service)",
                );
                let mut consecutive_errors = 0;
                let max_consecutive_errors = 10;
                loop {
                    let loop_result = tokio::time::timeout(std::time::Duration::from_secs(30), async {
                        let (cache_size, concurrency, interval) = if let Some(mgr) = get_captcha_code_config_manager() {
                            consecutive_errors = 0;
                            mgr.with_config(|c| (c.get_graphic_cache_size(), c.get_graphic_gen_concurrency(), c.get_pool_check_interval_secs())).await
                        } else {
                            consecutive_errors += 1;
                            let log_level = if consecutive_errors >= 3 { "error" } else { "warn" };
                            if consecutive_errors >= max_consecutive_errors {
                                yh_console_log::yhlog("error", "Captcha filler task ABORTED: Config manager missing for too long");
                                return Err("Config manager missing");
                            }
                            yh_console_log::yhlog(log_level, &format!("Captcha filler task: Config manager missing, retry {}/{}", consecutive_errors, max_consecutive_errors));
                            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                            return Ok(());
                        };
                        for difficulty in [CaptchaDifficulty::Easy, CaptchaDifficulty::Medium, CaptchaDifficulty::Hard] {
                            let current_count = match difficulty {
                                CaptchaDifficulty::Easy => POOL.easy.lock().await.len(),
                                CaptchaDifficulty::Medium => POOL.medium.lock().await.len(),
                                CaptchaDifficulty::Hard => POOL.hard.lock().await.len(),
                            };
                            if current_count < cache_size {

                                let multiplier = if let Some(mgr) = get_captcha_code_config_manager() {
                                    mgr.with_config(|c| c.get_emergency_fill_multiplier()).await
                                } else {
                                    return Err("Config manager missing");
                                };

                                let emergency_threshold = cache_size / EMERGENCY_FILL_THRESHOLD_RATIO;

                                let multiplier_usize = match usize::try_from(multiplier) {
                                    Ok(v) => v,
                                    Err(_) => usize::MAX,
                                };
                                let effective_concurrency = if current_count < emergency_threshold {
                                    yh_console_log::yhlog("warn", &format!("Captcha pool [{:?}] CRITICALLY LOW ({}), triggering emergency fill", difficulty, current_count));
                                    concurrency.saturating_mul(multiplier_usize)
                                } else {
                                    concurrency
                                };
                                let to_fill = std::cmp::min(effective_concurrency, cache_size - current_count);
                                if to_fill == 0 {
                                    continue;
                                }
                                let mut tasks = Vec::new();
                                for _ in 0..to_fill {
                                    tasks.push(Self::generate_raw_image(difficulty));
                                }
                                let results: Vec<Result<PreGeneratedCaptcha, CaptchaError>> = futures::future::join_all(tasks).await;
                                let mut q = match difficulty {
                                    CaptchaDifficulty::Easy => POOL.easy.lock().await,
                                    CaptchaDifficulty::Medium => POOL.medium.lock().await,
                                    CaptchaDifficulty::Hard => POOL.hard.lock().await,
                                };

                                let space_left = cache_size.saturating_sub(q.len());
                                for res in results.into_iter().flatten().take(space_left) {
                                    q.push_back(res);
                                }
                            }
                        }
                        tokio::time::sleep(std::time::Duration::from_secs(interval)).await;
                        Ok(())
                    })
                    .await;
                    if let Ok(Err(_)) = loop_result {
                        break;
                    }
                    if loop_result.is_err() {
                        yh_console_log::yhlog(
                            "error",
                            "Captcha filler loop timeout, restarting...",
                        );
                    }
                }
                FILLER_STARTED.store(false, std::sync::atomic::Ordering::SeqCst);
            });
        }
    }
    async fn generate_raw_image(
        difficulty: CaptchaDifficulty,
    ) -> Result<PreGeneratedCaptcha, CaptchaError> {

        let _permit = GEN_SEMAPHORE
            .acquire()
            .await
            .map_err(|e| CaptchaError::Internal(e.to_string()))?;

        let (_max_gen, pool, noise_level, dots_count, wave_amplitude) =
            if let Some(mgr) = get_captcha_code_config_manager() {
                mgr.with_config(|c| {
                    let settings = match difficulty {
                        CaptchaDifficulty::Easy => c.get_difficulty_easy(),
                        CaptchaDifficulty::Medium => c.get_difficulty_medium(),
                        CaptchaDifficulty::Hard => c.get_difficulty_hard(),
                    };
                    (
                        c.get_max_gen_concurrency(),
                        c.get_char_pool_graphic().to_string(),
                        settings.interference_noise,
                        settings.interference_dots,
                        settings.interference_wave,
                    )
                })
                .await
            } else {
                yh_console_log::yhlog(
                    "error",
                    "CRITICAL: Config manager missing during generate_raw_image",
                );
                return Err(CaptchaError::Internal(
                    "Service configuration unavailable".into(),
                ));
            };
        let safe_length = DEFAULT_CODE_LENGTH;

        let (view_width, view_height, dot_min_radius, dot_max_radius) = match difficulty {
            CaptchaDifficulty::Easy => (152_u32, 58_u32, 1_u32, 2_u32),
            CaptchaDifficulty::Medium => (168_u32, 60_u32, 1_u32, 3_u32),
            CaptchaDifficulty::Hard => (184_u32, 64_u32, 2_u32, 4_u32),
        };
        let (code, image) = tokio::task::spawn_blocking(move || {
            let mut captcha = Captcha::new();
            let pool_chars: Vec<char> = pool.chars().collect();
            if !pool_chars.is_empty() {
                let first_char_pool: Vec<char> =
                    pool_chars.iter().copied().filter(|ch| *ch != '0').collect();
                if first_char_pool.is_empty() {
                    return (String::new(), None);
                }

                captcha.set_chars(&first_char_pool);
                captcha.add_char();
                captcha.set_chars(&pool_chars);
                for _ in 1..safe_length {
                    captcha.add_char();
                }
            } else {
                return (String::new(), None);
            }
            captcha.apply_filter(Noise::new(noise_level));
            captcha.apply_filter(Wave::new(wave_amplitude as f64, 12.0).horizontal());
            captcha.apply_filter(Wave::new(wave_amplitude as f64, 12.0).vertical());
            captcha.view(view_width, view_height);
            captcha.apply_filter(
                Dots::new(dots_count)
                    .min_radius(dot_min_radius)
                    .max_radius(dot_max_radius),
            );
            let code = captcha.chars_as_string().to_lowercase();
            let image = captcha.as_base64();
            (code, image)
        })
        .await
        .map_err(|e| CaptchaError::BlockingTask(e.to_string()))?;
        if code.len() != DEFAULT_CODE_LENGTH {
            return Err(CaptchaError::Config(
                "Graphic captcha character pool cannot satisfy first-character constraints"
                    .to_string(),
            ));
        }
        let image = image.ok_or_else(|| {
            CaptchaError::Internal("Failed to generate captcha image".to_string())
        })?;
        Ok(PreGeneratedCaptcha {
            code,
            image_base64: format!("data:image/png;base64,{}", image),
        })
    }
    pub async fn create_graphic_captcha(
        client_ip: &str,
        client_id: Option<&str>,
        old_token: Option<&str>,
    ) -> Result<GraphicCaptcha, CaptchaError> {
        Self::create_graphic_captcha_with_context(
            client_ip,
            client_id,
            old_token,
            CaptchaRiskContext::default(),
            None,
        )
        .await
    }
    pub async fn create_graphic_captcha_with_context(
        client_ip: &str,
        client_id: Option<&str>,
        old_token: Option<&str>,
        risk_context: CaptchaRiskContext<'_>,
        min_difficulty: Option<CaptchaDifficulty>,
    ) -> Result<GraphicCaptcha, CaptchaError> {
        match Self::get_provider().await? {
            CaptchaProvider::Builtin => {}
            CaptchaProvider::Turnstile => {
                let mgr = get_captcha_code_config_manager().ok_or_else(|| {
                    CaptchaError::Config("Service configuration unavailable".to_string())
                })?;
                let site_key = mgr
                    .with_config(|c| c.get_cf_turnstile_site_key().to_string())
                    .await;
                return Ok(GraphicCaptcha {
                    token: String::new(),
                    image_base64: String::new(),
                    captcha_type: "turnstile".to_string(),
                    turnstile_site_key: Some(site_key),
                });
            }
        }
        Self::ensure_filler_started().await;

        if let Some(token) = old_token {
            VerificationCodeService::invalidate_token(token, Some(client_ip)).await;
        }
        let raw_identifier = match client_id {
            Some(cid) => cid,
            None => client_ip,
        };
        let identifier =
            VerificationCodeService::normalize_target(raw_identifier, &TargetType::Graphic);
        let rate_limit_key = format!("ratelimit:captcha:gen:{}", identifier);
        if (RateLimitService::check_sliding_window(&rate_limit_key, 60, 10).await).is_err() {
            return Err(CaptchaError::RateLimit(
                "ERR_CAPTCHA_REFRESH_TOO_FREQUENT".to_string(),
            ));
        }

        let mut difficulty = if let Some(guard) = yh_safeaccess_guard::get_global_service() {
            let mut selected = Self::difficulty_from_risk(
                guard
                    .check_access_risk(yh_safeaccess_guard::SubjectType::Ip, client_ip)
                    .await,
            );
            if let Some(cid) = client_id {
                let cid_diff = Self::difficulty_from_risk(
                    guard
                        .check_access_risk(yh_safeaccess_guard::SubjectType::Cid, cid)
                        .await,
                );
                selected = Self::max_difficulty(selected, cid_diff);
            }
            if let Some(uid) = risk_context.user_id {
                let uid_diff = Self::difficulty_from_risk(
                    guard
                        .check_access_risk(yh_safeaccess_guard::SubjectType::Uid, uid)
                        .await,
                );
                selected = Self::max_difficulty(selected, uid_diff);
            }
            if let Some(target) = risk_context.target {
                let target_diff = Self::difficulty_from_risk(
                    guard
                        .check_access_risk(yh_safeaccess_guard::SubjectType::Target, target)
                        .await,
                );
                selected = Self::max_difficulty(selected, target_diff);
            }
            selected
        } else {
            yh_console_log::yhlog(
                "error",
                "SafeAccess guard service missing, refusing to generate captcha policy",
            );
            return Err(CaptchaError::Config(
                "SafeAccess guard service unavailable".to_string(),
            ));
        };

        if let Some(min_level) = min_difficulty {
            difficulty = Self::max_difficulty(difficulty, min_level);
        }

        let pre_gen_opt = {
            let mut q = match difficulty {
                CaptchaDifficulty::Easy => POOL.easy.lock().await,
                CaptchaDifficulty::Medium => POOL.medium.lock().await,
                CaptchaDifficulty::Hard => POOL.hard.lock().await,
            };
            q.pop_front()
        };
        let max_attempts = if let Some(mgr) = get_captcha_code_config_manager() {
            mgr.with_config(|c| c.get_max_attempts_graphic()).await
        } else {
            return Err(CaptchaError::Config(
                "Service configuration unavailable".into(),
            ));
        };
        let pre_gen = pre_gen_opt.ok_or_else(|| {
            yh_console_log::yhlog(
                "error",
                &format!(
                    "Captcha pool [{:?}] EXHAUSTED. Real-time generation blocked to prevent DoS.",
                    difficulty
                ),
            );
            CaptchaError::Internal("ERR_CAPTCHA_POOL_EXHAUSTED".into())
        })?;
        let expires_in = if let Some(mgr) = get_captcha_code_config_manager() {
            mgr.with_config(|c| c.get_expires_in()).await
        } else {
            return Err(CaptchaError::Config(
                "Service configuration unavailable".into(),
            ));
        };

        let current_time = VerificationCodeService::get_current_timestamp()?;
        let uid = uuid::Uuid::now_v7();
        let info = VerificationCodeInfo {
            uid,
            code_hash: VerificationCodeInfo::hash_code(&pre_gen.code, &uid),
            expires_at: current_time + expires_in,
            target: identifier.into(),
            user_id: None,
            target_type: TargetType::Graphic,
            client_ip: client_ip.into(),
            client_id: client_id.map(|id| id.into()),
            max_attempts,
        };
        let token = VerificationCodeService::encode_code_info(&info).await?;
        Ok(GraphicCaptcha {
            token,
            image_base64: pre_gen.image_base64,
            captcha_type: format!("image:{:?}", difficulty),
            turnstile_site_key: None,
        })
    }
    pub async fn verify_graphic_captcha(
        token: &str,
        input_code: &str,
        client_ip: Option<&str>,
        client_id: Option<&str>,
    ) -> VerifyCaptchaCodeResult {
        Self::verify_captcha_challenge(token, Some(input_code), client_ip, client_id).await
    }
    pub async fn verify_captcha_challenge(
        captcha_token: &str,
        captcha_code: Option<&str>,
        client_ip: Option<&str>,
        client_id: Option<&str>,
    ) -> VerifyCaptchaCodeResult {
        if captcha_token.trim().is_empty() {
            return VerifyCaptchaCodeResult {
                success: false,
                message: "Captcha token required".to_string(),
                biz_code: Some("INVALID_CAPTCHA".into()),
                token_invalidated: false,
                user_id: None,
                target: None,
                target_type: None,
            };
        }
        match Self::get_provider().await {
            Ok(CaptchaProvider::Builtin) => {
                let code = match captcha_code {
                    Some(value) if !value.trim().is_empty() => value,
                    _ => {
                        return VerifyCaptchaCodeResult {
                            success: false,
                            message: "Captcha code required".to_string(),
                            biz_code: Some("INVALID_CAPTCHA".into()),
                            token_invalidated: false,
                            user_id: None,
                            target: None,
                            target_type: None,
                        };
                    }
                };
                VerificationCodeService::verify_captcha_code(
                    captcha_token,
                    code,
                    client_ip,
                    client_id,
                )
                .await
            }
            Ok(CaptchaProvider::Turnstile) => {
                Self::verify_turnstile_token(captcha_token, client_ip).await
            }
            Err(e) => VerifyCaptchaCodeResult {
                success: false,
                message: e.to_string(),
                biz_code: Some("INTERNAL_CONFIG_ERROR".into()),
                token_invalidated: false,
                user_id: None,
                target: None,
                target_type: None,
            },
        }
    }
    async fn verify_turnstile_token(
        captcha_token: &str,
        client_ip: Option<&str>,
    ) -> VerifyCaptchaCodeResult {
        let mgr = match get_captcha_code_config_manager() {
            Some(value) => value,
            None => {
                return VerifyCaptchaCodeResult {
                    success: false,
                    message: "Service configuration unavailable".to_string(),
                    biz_code: Some("INTERNAL_CONFIG_ERROR".into()),
                    token_invalidated: false,
                    user_id: None,
                    target: None,
                    target_type: None,
                };
            }
        };
        let (verify_url, secret_key) = mgr
            .with_config(|c| {
                (
                    c.get_cf_turnstile_verify_url().to_string(),
                    c.get_cf_turnstile_secret_key().to_string(),
                )
            })
            .await;
        #[cfg(test)]
        {
            if verify_url == "mock://turnstile-success" {
                return VerifyCaptchaCodeResult {
                    success: true,
                    message: "Captcha verified".to_string(),
                    biz_code: None,
                    token_invalidated: true,
                    user_id: None,
                    target: None,
                    target_type: None,
                };
            }
            if verify_url == "mock://turnstile-failure" {
                return VerifyCaptchaCodeResult {
                    success: false,
                    message: "Turnstile verification failed: invalid-input-response".to_string(),
                    biz_code: Some("INVALID_CAPTCHA".into()),
                    token_invalidated: false,
                    user_id: None,
                    target: None,
                    target_type: None,
                };
            }
        }
        let client = match Client::builder()
            .timeout(std::time::Duration::from_secs(8))
            .build()
        {
            Ok(value) => value,
            Err(e) => {
                return VerifyCaptchaCodeResult {
                    success: false,
                    message: format!("Turnstile client init failed: {}", e),
                    biz_code: Some("INTERNAL_ERROR".into()),
                    token_invalidated: false,
                    user_id: None,
                    target: None,
                    target_type: None,
                };
            }
        };
        let mut form: Vec<(&str, String)> = vec![
            ("secret", secret_key),
            ("response", captcha_token.to_string()),
        ];
        if let Some(ip) = client_ip
            && !ip.trim().is_empty()
        {
            form.push(("remoteip", ip.to_string()));
        }
        let response = match client.post(&verify_url).form(&form).send().await {
            Ok(value) => value,
            Err(e) => {
                return VerifyCaptchaCodeResult {
                    success: false,
                    message: format!("Turnstile verify request failed: {}", e),
                    biz_code: Some("INVALID_CAPTCHA".into()),
                    token_invalidated: false,
                    user_id: None,
                    target: None,
                    target_type: None,
                };
            }
        };
        let parsed = match response.json::<TurnstileVerifyResponse>().await {
            Ok(value) => value,
            Err(e) => {
                return VerifyCaptchaCodeResult {
                    success: false,
                    message: format!("Turnstile verify response parse failed: {}", e),
                    biz_code: Some("INVALID_CAPTCHA".into()),
                    token_invalidated: false,
                    user_id: None,
                    target: None,
                    target_type: None,
                };
            }
        };
        if parsed.success {
            return VerifyCaptchaCodeResult {
                success: true,
                message: "Captcha verified".to_string(),
                biz_code: None,
                token_invalidated: true,
                user_id: None,
                target: None,
                target_type: None,
            };
        }
        let error_msg = if parsed.error_codes.is_empty() {
            "Turnstile verification failed".to_string()
        } else {
            format!(
                "Turnstile verification failed: {}",
                parsed.error_codes.join(",")
            )
        };
        VerifyCaptchaCodeResult {
            success: false,
            message: error_msg,
            biz_code: Some("INVALID_CAPTCHA".into()),
            token_invalidated: false,
            user_id: None,
            target: None,
            target_type: None,
        }
    }

    pub async fn prewarm_pool() {
        Self::ensure_filler_started().await;
        yh_console_log::yhlog("info", "Captcha pool pre-warming started...");
        let start = std::time::Instant::now();
        let mgr = match get_captcha_code_config_manager() {
            Some(m) => m,
            None => {
                yh_console_log::yhlog(
                    "error",
                    "Captcha pool pre-warm ABORTED: Config manager not ready",
                );
                return;
            }
        };
        for difficulty in [
            CaptchaDifficulty::Easy,
            CaptchaDifficulty::Medium,
            CaptchaDifficulty::Hard,
        ] {
            let cache_size = mgr.with_config(|c| c.get_graphic_cache_size()).await;
            let mut tasks = Vec::new();
            for _ in 0..(cache_size / PREWARM_RATIO) {

                tasks.push(Self::generate_raw_image(difficulty));
            }
            let results: Vec<Result<PreGeneratedCaptcha, CaptchaError>> =
                futures::future::join_all(tasks).await;
            let mut q = match difficulty {
                CaptchaDifficulty::Easy => POOL.easy.lock().await,
                CaptchaDifficulty::Medium => POOL.medium.lock().await,
                CaptchaDifficulty::Hard => POOL.hard.lock().await,
            };
            for res in results.into_iter().flatten() {
                q.push_back(res);
            }
        }
        yh_console_log::yhlog(
            "info",
            &format!(
                "Captcha pool pre-warm finished in {}ms",
                start.elapsed().as_millis()
            ),
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{get_captcha_code_config_manager, init_captcha_code_config};
    use once_cell::sync::Lazy;
    use std::sync::Arc;
    use tokio::sync::Mutex as TokioMutex;
    static TURNSTILE_TEST_MUTEX: Lazy<TokioMutex<()>> = Lazy::new(|| TokioMutex::new(()));
    async fn ensure_turnstile_test_config(verify_url: &str) {
        if get_captcha_code_config_manager().is_none() {
            let tmp_dir = std::env::temp_dir();
            let config_path = tmp_dir
                .join("captcha_turnstile_test.toml")
                .to_string_lossy()
                .to_string();
            let toml_str = format!(
                "[captcha_code]\nsecret_key=\"turnstile-test-secret-key-at-least-32-bytes\"\ncaptcha_provider=\"turnstile\"\n[captcha_code.cf_turnstile]\nsite_key=\"test-site-key\"\nsecret_key=\"test-secret-key\"\nverify_url=\"{}\"\n",
                verify_url
            );
            let _ = std::fs::write(&config_path, toml_str);
            let _ = init_captcha_code_config(&config_path).await;
        }
        if let Some(manager) = get_captcha_code_config_manager() {
            let arc = manager.get_config_arc();
            let mut guard = arc.write().await;
            let cfg_mut = Arc::make_mut(&mut guard);
            cfg_mut.captcha_code.captcha_provider = Some("turnstile".into());
            cfg_mut.captcha_code.cf_turnstile = Some(crate::config::CaptchaTurnstileConfig {
                site_key: Some("test-site-key".into()),
                secret_key: Some("test-secret-key".into()),
                verify_url: Some(verify_url.to_string().into()),
            });
        }
    }


    #[test]
    fn test_difficulty_enum() {
        assert_ne!(CaptchaDifficulty::Easy, CaptchaDifficulty::Hard);
    }
    #[tokio::test]
    async fn test_turnstile_verify_success() {
        let _guard = TURNSTILE_TEST_MUTEX.lock().await;
        ensure_turnstile_test_config("mock://turnstile-success").await;
        let result = CaptchaService::verify_captcha_challenge(
            "test-turnstile-token",
            None,
            Some("127.0.0.1"),
            None,
        )
        .await;
        assert!(result.success);
        assert!(result.biz_code.is_none());
        assert!(result.token_invalidated);
    }
    #[tokio::test]
    async fn test_turnstile_verify_failure() {
        let _guard = TURNSTILE_TEST_MUTEX.lock().await;
        ensure_turnstile_test_config("mock://turnstile-failure").await;
        let result = CaptchaService::verify_captcha_challenge(
            "bad-turnstile-token",
            None,
            Some("127.0.0.1"),
            None,
        )
        .await;
        assert!(!result.success);
        assert_eq!(result.biz_code.as_deref(), Some("INVALID_CAPTCHA"));
        assert!(result.message.contains("invalid-input-response"));
    }
    #[tokio::test]
    async fn test_turnstile_create_captcha_payload() {
        let _guard = TURNSTILE_TEST_MUTEX.lock().await;
        ensure_turnstile_test_config("mock://turnstile-success").await;
        let result_res = CaptchaService::create_graphic_captcha_with_context(
            "127.0.0.1",
            None,
            None,
            CaptchaRiskContext::default(),
            None,
        )
        .await;
        assert!(
            result_res.is_ok(),
            "turnstile captcha payload should be created: {:?}",
            result_res.err()
        );
        let Some(result) = result_res.ok() else {
            return;
        };
        assert_eq!(result.captcha_type, "turnstile");
        assert_eq!(result.token, "");
        assert_eq!(result.image_base64, "");
        assert_eq!(result.turnstile_site_key.as_deref(), Some("test-site-key"));
    }
}
