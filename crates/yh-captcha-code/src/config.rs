use once_cell::sync::OnceCell;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};


pub static CACHED_KEY: OnceCell<Arc<RwLock<Option<[u8; 32]>>>> = OnceCell::new();
pub async fn get_primary_key() -> Option<[u8; 32]> {
    if let Some(lock) = CACHED_KEY.get() {
        *lock.read().await
    } else {
        None
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc, Clone)]
pub struct CaptchaDifficultySettings {
    #[config(
        desc_zh = "验证码字符数量",
        desc_en = "Number of captcha characters",
        example = "4"
    )]
    pub code_length: usize,
    #[config(
        desc_zh = "干扰噪声强度，值0-1，越大干扰越强",
        desc_en = "Interference noise intensity, value 0-1, higher value means stronger interference",
        example = "0.2"
    )]
    pub interference_noise: f32,
    #[config(
        desc_zh = "干扰点数量，随机生成的干扰点",
        desc_en = "Number of interference dots, randomly generated noise dots",
        example = "50"
    )]
    pub interference_dots: u32,
    #[config(
        desc_zh = "干扰波形强度，值0-1，越大波形越明显",
        desc_en = "Interference wave intensity, value 0-1, higher value means more obvious wave",
        example = "1.0"
    )]
    pub interference_wave: f32,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc, Clone)]
pub struct RateLimitSettings {
    #[config(
        desc_zh = "限流冷却时间（秒），超过限制后需等待时间",
        desc_en = "Rate limit cooldown time (seconds), wait time after exceeding limit",
        example = "60"
    )]
    pub cooldown: u64,
    #[config(
        desc_zh = "限流时间窗口内允许的最大请求数",
        desc_en = "Maximum requests allowed within rate limit time window",
        example = "5"
    )]
    pub max_requests: u64,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc, Clone)]
pub struct CaptchaTurnstileConfig {
    #[config(
        desc_zh = "Cloudflare Turnstile Site Key（前端使用）",
        desc_en = "Cloudflare Turnstile site key (frontend usage)",
        example = "0x4AAAAAABBBBBBBBBBBBBB"
    )]
    pub site_key: Option<Arc<str>>,
    #[config(
        desc_zh = "Cloudflare Turnstile Secret Key（服务端校验）",
        desc_en = "Cloudflare Turnstile secret key (server-side verification)",
        example = "0x4AAAAAABBBBBBBBBBBBBBCCCCCCCCCCCCCC"
    )]
    pub secret_key: Option<Arc<str>>,
    #[config(
        desc_zh = "Cloudflare Turnstile 验证接口地址",
        desc_en = "Cloudflare Turnstile verification endpoint URL",
        example = "https://challenges.cloudflare.com/turnstile/v0/siteverify"
    )]
    pub verify_url: Option<Arc<str>>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc, Clone)]
pub struct CaptchaCodeConfig {
    #[config(
        desc_zh = "验证码提供器，支持 builtin 或 turnstile",
        desc_en = "Captcha provider, supports builtin or turnstile",
        example = "builtin"
    )]
    pub captcha_provider: Option<Arc<str>>,
    #[config(
        desc_zh = "默认验证码字符数量",
        desc_en = "Default number of captcha characters",
        example = "4"
    )]
    pub code_length: Option<usize>,
    #[config(
        desc_zh = "验证码有效期（秒），超时后验证失效",
        desc_en = "Captcha validity period (seconds), verification fails after expiration",
        example = "300"
    )]
    pub expires_in: Option<u64>,
    #[config(
        desc_zh = "简单难度验证码配置",
        desc_en = "Easy difficulty captcha configuration"
    )]
    pub difficulty_easy: Option<CaptchaDifficultySettings>,
    #[config(
        desc_zh = "中等难度验证码配置",
        desc_en = "Medium difficulty captcha configuration"
    )]
    pub difficulty_medium: Option<CaptchaDifficultySettings>,
    #[config(
        desc_zh = "困难难度验证码配置",
        desc_en = "Hard difficulty captcha configuration"
    )]
    pub difficulty_hard: Option<CaptchaDifficultySettings>,
    #[config(
        desc_zh = "验证码Token签名密钥，用于验证Token有效性",
        desc_en = "Captcha token signing key for verifying token validity",
        example = "CHANGE_ME_TO_A_SECURE_STRING_32_BYTES"
    )]
    pub secret_key: Option<Arc<str>>,
    #[config(
        desc_zh = "目标限流配置，对手机号/邮箱等目标限流",
        desc_en = "Target rate limit configuration, rate limits for phone/email targets"
    )]
    pub limit_target: Option<RateLimitSettings>,
    #[config(
        desc_zh = "IP地址限流配置",
        desc_en = "IP address rate limit configuration"
    )]
    pub limit_ip: Option<RateLimitSettings>,
    #[config(
        desc_zh = "客户端ID限流配置",
        desc_en = "Client ID rate limit configuration"
    )]
    pub limit_client: Option<RateLimitSettings>,
    #[config(
        desc_zh = "用户ID限流配置",
        desc_en = "User ID rate limit configuration"
    )]
    pub limit_user: Option<RateLimitSettings>,
    #[config(
        desc_zh = "单个目标最大验证失败次数，超出后触发冷却",
        desc_en = "Maximum verification failures per target, triggers cooldown when exceeded",
        example = "5"
    )]
    pub max_verification_failures: Option<u64>,
    #[config(
        desc_zh = "单个IP地址最大验证失败次数，超出后触发冷却",
        desc_en = "Maximum verification failures per IP address, triggers cooldown when exceeded",
        example = "30"
    )]
    pub max_verification_failures_ip: Option<u64>,
    #[config(
        desc_zh = "验证失败冷却时间（秒），超出失败限制后的等待时间",
        desc_en = "Verification failure cooldown time (seconds), wait time after exceeding failure limit",
        example = "300"
    )]
    pub verification_failure_cooldown: Option<u64>,
    #[config(
        desc_zh = "全局每小时最大验证码请求数，超出后拒绝请求",
        desc_en = "Global maximum captcha requests per hour, requests rejected when exceeded",
        example = "10000"
    )]
    pub max_requests_global_hour: Option<u64>,
    #[config(
        desc_zh = "IP地址黑名单阈值，失败次数超出此值加入黑名单",
        desc_en = "IP address blacklist threshold, added to blacklist when failures exceed this value",
        example = "50"
    )]
    pub ip_blacklist_threshold: Option<u64>,
    #[config(
        desc_zh = "IP地址高风险阈值，失败次数接近此值时标记为高风险",
        desc_en = "IP address high risk threshold, marked as high risk when failures approach this value",
        example = "30"
    )]
    pub ip_high_risk_threshold: Option<u64>,
    #[config(
        desc_zh = "用户ID黑名单阈值，失败次数超出此值加入黑名单",
        desc_en = "User ID blacklist threshold, added to blacklist when failures exceed this value",
        example = "20"
    )]
    pub user_id_blacklist_threshold: Option<u64>,
    #[config(
        desc_zh = "用户ID高风险阈值，失败次数接近此值时标记为高风险",
        desc_en = "User ID high risk threshold, marked as high risk when failures approach this value",
        example = "10"
    )]
    pub user_id_high_risk_threshold: Option<u64>,
    #[config(
        desc_zh = "客户端ID黑名单阈值，失败次数超出此值加入黑名单",
        desc_en = "Client ID blacklist threshold, added to blacklist when failures exceed this value",
        example = "30"
    )]
    pub client_id_blacklist_threshold: Option<u64>,
    #[config(
        desc_zh = "客户端ID高风险阈值，失败次数接近此值时标记为高风险",
        desc_en = "Client ID high risk threshold, marked as high risk when failures approach this value",
        example = "15"
    )]
    pub client_id_high_risk_threshold: Option<u64>,
    #[config(
        desc_zh = "手机号/邮箱目标黑名单阈值，失败次数超出此值加入黑名单",
        desc_en = "Phone/email target blacklist threshold, added to blacklist when failures exceed this value",
        example = "25"
    )]
    pub target_blacklist_threshold: Option<u64>,
    #[config(
        desc_zh = "手机号/邮箱目标高风险阈值，失败次数接近此值时标记为高风险",
        desc_en = "Phone/email target high risk threshold, marked as high risk when failures approach this value",
        example = "12"
    )]
    pub target_high_risk_threshold: Option<u64>,
    #[config(
        desc_zh = "可疑目标阈值，多个目标失败时标记为可疑",
        desc_en = "Suspicious targets threshold, marked as suspicious when multiple targets fail",
        example = "5"
    )]
    pub suspicious_targets_threshold: Option<u64>,
    #[config(
        desc_zh = "IP地址黑名单持续时间（秒）",
        desc_en = "IP address blacklist duration (seconds)",
        example = "86400"
    )]
    pub ip_blacklist_duration: Option<u64>,
    #[config(
        desc_zh = "图形验证码缓存池大小，预生成验证码数量",
        desc_en = "Graphic captcha cache pool size, number of pre-generated captchas",
        example = "100"
    )]
    pub graphic_cache_size: Option<usize>,
    #[config(
        desc_zh = "低内存档位时的图形验证码缓存池大小",
        desc_en = "Graphic captcha cache pool size for low_memory hardware profile",
        example = "20"
    )]
    pub graphic_cache_size_low_memory: Option<usize>,
    #[config(
        desc_zh = "高吞吐档位时的图形验证码缓存池大小",
        desc_en = "Graphic captcha cache pool size for throughput hardware profile",
        example = "300"
    )]
    pub graphic_cache_size_throughput: Option<usize>,
    #[config(
        desc_zh = "图形验证码生成并发数",
        desc_en = "Graphic captcha generation concurrency",
        example = "4"
    )]
    pub graphic_gen_concurrency: Option<usize>,
    #[config(
        desc_zh = "验证码生成最大并发数，包括所有类型",
        desc_en = "Maximum captcha generation concurrency, includes all types",
        example = "8"
    )]
    pub max_gen_concurrency: Option<usize>,
    #[config(
        desc_zh = "Token解密超时时间（毫秒）",
        desc_en = "Token decryption timeout (milliseconds)",
        example = "100"
    )]
    pub token_decrypt_timeout_ms: Option<u64>,
    #[config(
        desc_zh = "验证码池检查间隔（秒），检查并补充预生成验证码",
        desc_en = "Captcha pool check interval (seconds), checks and replenishes pre-generated captchas",
        example = "1"
    )]
    pub pool_check_interval_secs: Option<u64>,
    #[config(
        desc_zh = "滑动窗口分桶数量，用于精确限流",
        desc_en = "Number of sliding window buckets for precise rate limiting",
        example = "6"
    )]
    pub sliding_window_buckets: Option<u32>,
    #[config(
        desc_zh = "批量验证最大请求数，单次验证请求最大支持数量",
        desc_en = "Maximum batch verification requests, maximum number supported per verification request",
        example = "20"
    )]
    pub max_batch_size: Option<usize>,
    #[config(
        desc_zh = "紧急填充并发倍数，缓存不足时的并发填充倍数",
        desc_en = "Emergency fill concurrency multiplier, concurrent fill multiplier when cache is low",
        example = "2"
    )]
    pub emergency_fill_multiplier: Option<u32>,
    #[config(
        desc_zh = "图形验证码字符池，随机从中选择字符",
        desc_en = "Graphic captcha character pool, characters randomly selected from",
        example = "\"ABCDEFGHJKLMNPQRSTUVWXYZ23456789\""
    )]
    pub char_pool_graphic: Option<Arc<str>>,
    #[config(
        desc_zh = "文本验证码字符池，随机从中选择字符",
        desc_en = "Text captcha character pool, characters randomly selected from",
        example = "\"0123456789\""
    )]
    pub char_pool_text: Option<Arc<str>>,
    #[config(
        desc_zh = "图形验证码最大尝试次数，超出后失效",
        desc_en = "Maximum attempts for graphic captcha, becomes invalid after exceeding",
        example = "3"
    )]
    pub max_attempts_graphic: Option<u8>,
    #[config(
        desc_zh = "验证码重发冷却时间（秒）",
        desc_en = "Captcha resend cooldown time (seconds)",
        example = "60"
    )]
    pub resend_cooldown: Option<u64>,
    #[config(
        desc_zh = "Cloudflare Turnstile 配置",
        desc_en = "Cloudflare Turnstile configuration"
    )]
    pub cf_turnstile: Option<CaptchaTurnstileConfig>,
}

impl CaptchaCodeConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_not_empty!(
            self.captcha_provider,
            s,
            "captcha_provider",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(self.code_length, s, "code_length", errors);
        yh_config_infra::config_collect_gt_zero!(self.expires_in, s, "expires_in", errors);
        yh_config_infra::config_collect_secret_key!(self.secret_key, s, "secret_key", 16, errors);
        yh_config_infra::config_collect_not_empty!(
            self.char_pool_graphic,
            s,
            "char_pool_graphic",
            errors
        );
        yh_config_infra::config_collect_not_empty!(
            self.char_pool_text,
            s,
            "char_pool_text",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.resend_cooldown,
            s,
            "resend_cooldown",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.graphic_cache_size,
            s,
            "graphic_cache_size",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.graphic_cache_size_low_memory,
            s,
            "graphic_cache_size_low_memory",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.graphic_cache_size_throughput,
            s,
            "graphic_cache_size_throughput",
            errors
        );

        if let Some(d) = &self.difficulty_easy {
            yh_config_infra::config_collect_gt_zero!(
                Some(d.code_length),
                s,
                "difficulty_easy.code_length",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                Some(d.interference_dots),
                s,
                "difficulty_easy.interference_dots",
                errors
            );
            yh_config_infra::config_collect_range!(
                Some(d.interference_noise),
                s,
                "difficulty_easy.interference_noise",
                0.0,
                1.0,
                errors
            );
            yh_config_infra::config_collect_range!(
                Some(d.interference_wave),
                s,
                "difficulty_easy.interference_wave",
                0.0,
                f32::MAX,
                errors
            );
        } else {
            errors.push(format!("[{}] difficulty_easy is required (section)", s));
        }
        if let Some(d) = &self.difficulty_medium {
            yh_config_infra::config_collect_gt_zero!(
                Some(d.code_length),
                s,
                "difficulty_medium.code_length",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                Some(d.interference_dots),
                s,
                "difficulty_medium.interference_dots",
                errors
            );
            yh_config_infra::config_collect_range!(
                Some(d.interference_noise),
                s,
                "difficulty_medium.interference_noise",
                0.0,
                1.0,
                errors
            );
            yh_config_infra::config_collect_range!(
                Some(d.interference_wave),
                s,
                "difficulty_medium.interference_wave",
                0.0,
                f32::MAX,
                errors
            );
        } else {
            errors.push(format!("[{}] difficulty_medium is required (section)", s));
        }
        if let Some(d) = &self.difficulty_hard {
            yh_config_infra::config_collect_gt_zero!(
                Some(d.code_length),
                s,
                "difficulty_hard.code_length",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                Some(d.interference_dots),
                s,
                "difficulty_hard.interference_dots",
                errors
            );
            yh_config_infra::config_collect_range!(
                Some(d.interference_noise),
                s,
                "difficulty_hard.interference_noise",
                0.0,
                1.0,
                errors
            );
            yh_config_infra::config_collect_range!(
                Some(d.interference_wave),
                s,
                "difficulty_hard.interference_wave",
                0.0,
                f32::MAX,
                errors
            );
        } else {
            errors.push(format!("[{}] difficulty_hard is required (section)", s));
        }
        if let Some(limit) = &self.limit_target {
            yh_config_infra::config_collect_gt_zero!(
                Some(limit.cooldown),
                s,
                "limit_target.cooldown",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                Some(limit.max_requests),
                s,
                "limit_target.max_requests",
                errors
            );
        } else {
            errors.push(format!("[{}] limit_target is required (section)", s));
        }
        if let Some(limit) = &self.limit_ip {
            yh_config_infra::config_collect_gt_zero!(
                Some(limit.cooldown),
                s,
                "limit_ip.cooldown",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                Some(limit.max_requests),
                s,
                "limit_ip.max_requests",
                errors
            );
        } else {
            errors.push(format!("[{}] limit_ip is required (section)", s));
        }
        if let Some(limit) = &self.limit_client {
            yh_config_infra::config_collect_gt_zero!(
                Some(limit.cooldown),
                s,
                "limit_client.cooldown",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                Some(limit.max_requests),
                s,
                "limit_client.max_requests",
                errors
            );
        } else {
            errors.push(format!("[{}] limit_client is required (section)", s));
        }
        if let Some(limit) = &self.limit_user {
            yh_config_infra::config_collect_gt_zero!(
                Some(limit.cooldown),
                s,
                "limit_user.cooldown",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                Some(limit.max_requests),
                s,
                "limit_user.max_requests",
                errors
            );
        } else {
            errors.push(format!("[{}] limit_user is required (section)", s));
        }
        yh_config_infra::config_collect_gt_zero!(
            self.max_verification_failures,
            s,
            "max_verification_failures",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.max_verification_failures_ip,
            s,
            "max_verification_failures_ip",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.verification_failure_cooldown,
            s,
            "verification_failure_cooldown",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.max_requests_global_hour,
            s,
            "max_requests_global_hour",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.ip_blacklist_threshold,
            s,
            "ip_blacklist_threshold",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.ip_high_risk_threshold,
            s,
            "ip_high_risk_threshold",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.user_id_blacklist_threshold,
            s,
            "user_id_blacklist_threshold",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.user_id_high_risk_threshold,
            s,
            "user_id_high_risk_threshold",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.client_id_blacklist_threshold,
            s,
            "client_id_blacklist_threshold",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.client_id_high_risk_threshold,
            s,
            "client_id_high_risk_threshold",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.target_blacklist_threshold,
            s,
            "target_blacklist_threshold",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.target_high_risk_threshold,
            s,
            "target_high_risk_threshold",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.suspicious_targets_threshold,
            s,
            "suspicious_targets_threshold",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.ip_blacklist_duration,
            s,
            "ip_blacklist_duration",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.graphic_cache_size,
            s,
            "graphic_cache_size",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.graphic_gen_concurrency,
            s,
            "graphic_gen_concurrency",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.max_gen_concurrency,
            s,
            "max_gen_concurrency",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.token_decrypt_timeout_ms,
            s,
            "token_decrypt_timeout_ms",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.pool_check_interval_secs,
            s,
            "pool_check_interval_secs",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.sliding_window_buckets,
            s,
            "sliding_window_buckets",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(self.max_batch_size, s, "max_batch_size", errors);
        yh_config_infra::config_collect_gt_zero!(
            self.emergency_fill_multiplier,
            s,
            "emergency_fill_multiplier",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.max_attempts_graphic,
            s,
            "max_attempts_graphic",
            errors
        );

        if let Some(provider) = &self.captcha_provider {
            let normalized = provider.trim().to_ascii_lowercase();
            if normalized != "builtin" && normalized != "turnstile" {
                errors.push(format!(
                    "[{}] captcha_provider must be one of: builtin, turnstile",
                    s
                ));
            }
            if normalized == "turnstile" {
                if let Some(turnstile) = &self.cf_turnstile {
                    yh_config_infra::config_collect_not_empty!(
                        turnstile.site_key,
                        s,
                        "cf_turnstile.site_key",
                        errors
                    );
                    yh_config_infra::config_collect_not_empty!(
                        turnstile.secret_key,
                        s,
                        "cf_turnstile.secret_key",
                        errors
                    );
                    yh_config_infra::config_collect_not_empty!(
                        turnstile.verify_url,
                        s,
                        "cf_turnstile.verify_url",
                        errors
                    );
                } else {
                    errors.push(format!(
                        "[{}] cf_turnstile is required (section) when captcha_provider=turnstile",
                        s
                    ));
                }
            }
        }
    }
    pub fn get_difficulty_easy(&self) -> &CaptchaDifficultySettings {
        yh_config_infra::config_require!(self.difficulty_easy, "captcha_code", "difficulty_easy")
    }
    pub fn get_difficulty_medium(&self) -> &CaptchaDifficultySettings {
        yh_config_infra::config_require!(
            self.difficulty_medium,
            "captcha_code",
            "difficulty_medium"
        )
    }
    pub fn get_difficulty_hard(&self) -> &CaptchaDifficultySettings {
        yh_config_infra::config_require!(self.difficulty_hard, "captcha_code", "difficulty_hard")
    }
    pub fn get_limit_target(&self) -> &RateLimitSettings {
        yh_config_infra::config_require!(self.limit_target, "captcha_code", "limit_target")
    }
    pub fn get_limit_ip(&self) -> &RateLimitSettings {
        yh_config_infra::config_require!(self.limit_ip, "captcha_code", "limit_ip")
    }
    pub fn get_limit_client(&self) -> &RateLimitSettings {
        yh_config_infra::config_require!(self.limit_client, "captcha_code", "limit_client")
    }
    pub fn get_limit_user(&self) -> &RateLimitSettings {
        yh_config_infra::config_require!(self.limit_user, "captcha_code", "limit_user")
    }
    pub fn get_code_length(&self) -> usize {
        yh_config_infra::config_require_clone!(self.code_length, "captcha_code", "code_length")
    }
    pub fn get_captcha_provider(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.captcha_provider,
            "captcha_code",
            "captcha_provider"
        )
    }
    pub fn get_expires_in(&self) -> u64 {
        yh_config_infra::config_require_clone!(self.expires_in, "captcha_code", "expires_in")
    }
    pub fn get_max_attempts_graphic(&self) -> u8 {
        yh_config_infra::config_require_clone!(
            self.max_attempts_graphic,
            "captcha_code",
            "max_attempts_graphic"
        )
    }
    pub fn get_graphic_cache_size(&self) -> usize {
        match yh_config_infra::utils::current_hardware_profile() {
            "low_memory" => yh_config_infra::config_require_clone!(
                self.graphic_cache_size_low_memory,
                "captcha_code",
                "graphic_cache_size_low_memory"
            ),
            "throughput" => yh_config_infra::config_require_clone!(
                self.graphic_cache_size_throughput,
                "captcha_code",
                "graphic_cache_size_throughput"
            ),
            _ => yh_config_infra::config_require_clone!(
                self.graphic_cache_size,
                "captcha_code",
                "graphic_cache_size"
            ),
        }
    }
    pub fn get_graphic_gen_concurrency(&self) -> usize {
        yh_config_infra::config_require_clone!(
            self.graphic_gen_concurrency,
            "captcha_code",
            "graphic_gen_concurrency"
        )
    }
    pub fn get_pool_check_interval_secs(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.pool_check_interval_secs,
            "captcha_code",
            "pool_check_interval_secs"
        )
    }
    pub fn get_emergency_fill_multiplier(&self) -> u32 {
        yh_config_infra::config_require_clone!(
            self.emergency_fill_multiplier,
            "captcha_code",
            "emergency_fill_multiplier"
        )
    }
    pub fn get_max_gen_concurrency(&self) -> usize {
        yh_config_infra::config_require_clone!(
            self.max_gen_concurrency,
            "captcha_code",
            "max_gen_concurrency"
        )
    }
    pub fn get_char_pool_graphic(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.char_pool_graphic,
            "captcha_code",
            "char_pool_graphic"
        )
    }
    pub fn get_char_pool_text(&self) -> &str {
        yh_config_infra::config_require_str!(self.char_pool_text, "captcha_code", "char_pool_text")
    }
    pub fn get_sliding_window_buckets(&self) -> u32 {
        yh_config_infra::config_require_clone!(
            self.sliding_window_buckets,
            "captcha_code",
            "sliding_window_buckets"
        )
    }
    pub fn get_max_requests_global_hour(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.max_requests_global_hour,
            "captcha_code",
            "max_requests_global_hour"
        )
    }
    pub fn get_suspicious_targets_threshold(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.suspicious_targets_threshold,
            "captcha_code",
            "suspicious_targets_threshold"
        )
    }
    pub fn get_ip_blacklist_duration(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.ip_blacklist_duration,
            "captcha_code",
            "ip_blacklist_duration"
        )
    }
    pub fn get_resend_cooldown(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.resend_cooldown,
            "captcha_code",
            "resend_cooldown"
        )
    }
    pub fn get_max_verification_failures(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.max_verification_failures,
            "captcha_code",
            "max_verification_failures"
        )
    }
    pub fn get_max_verification_failures_ip(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.max_verification_failures_ip,
            "captcha_code",
            "max_verification_failures_ip"
        )
    }
    pub fn get_verification_failure_cooldown(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.verification_failure_cooldown,
            "captcha_code",
            "verification_failure_cooldown"
        )
    }
    pub fn get_ip_blacklist_threshold(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.ip_blacklist_threshold,
            "captcha_code",
            "ip_blacklist_threshold"
        )
    }
    pub fn get_ip_high_risk_threshold(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.ip_high_risk_threshold,
            "captcha_code",
            "ip_high_risk_threshold"
        )
    }
    pub fn get_user_id_blacklist_threshold(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.user_id_blacklist_threshold,
            "captcha_code",
            "user_id_blacklist_threshold"
        )
    }
    pub fn get_user_id_high_risk_threshold(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.user_id_high_risk_threshold,
            "captcha_code",
            "user_id_high_risk_threshold"
        )
    }
    pub fn get_client_id_blacklist_threshold(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.client_id_blacklist_threshold,
            "captcha_code",
            "client_id_blacklist_threshold"
        )
    }
    pub fn get_client_id_high_risk_threshold(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.client_id_high_risk_threshold,
            "captcha_code",
            "client_id_high_risk_threshold"
        )
    }
    pub fn get_target_blacklist_threshold(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.target_blacklist_threshold,
            "captcha_code",
            "target_blacklist_threshold"
        )
    }
    pub fn get_target_high_risk_threshold(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.target_high_risk_threshold,
            "captcha_code",
            "target_high_risk_threshold"
        )
    }
    pub fn get_token_decrypt_timeout_ms(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.token_decrypt_timeout_ms,
            "captcha_code",
            "token_decrypt_timeout_ms"
        )
    }
    pub fn get_max_batch_size(&self) -> usize {
        yh_config_infra::config_require_clone!(
            self.max_batch_size,
            "captcha_code",
            "max_batch_size"
        )
    }
    pub fn get_cf_turnstile_site_key(&self) -> &str {
        let turnstile =
            yh_config_infra::config_require!(self.cf_turnstile, "captcha_code", "cf_turnstile");
        yh_config_infra::config_require_str!(
            turnstile.site_key,
            "captcha_code",
            "cf_turnstile.site_key"
        )
    }
    pub fn get_cf_turnstile_secret_key(&self) -> &str {
        let turnstile =
            yh_config_infra::config_require!(self.cf_turnstile, "captcha_code", "cf_turnstile");
        yh_config_infra::config_require_str!(
            turnstile.secret_key,
            "captcha_code",
            "cf_turnstile.secret_key"
        )
    }
    pub fn get_cf_turnstile_verify_url(&self) -> &str {
        let turnstile =
            yh_config_infra::config_require!(self.cf_turnstile, "captcha_code", "cf_turnstile");
        yh_config_infra::config_require_str!(
            turnstile.verify_url,
            "captcha_code",
            "cf_turnstile.verify_url"
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct CaptchaCodeAppConfig {
    #[config(
        desc_zh = "验证码服务核心配置",
        desc_en = "Captcha service core configuration"
    )]
    pub captcha_code: CaptchaCodeConfig,
}

impl ConfigApp for CaptchaCodeAppConfig {
    fn get_section_name() -> &'static str {
        "captcha_code"
    }
}

impl CaptchaCodeAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.captcha_code.validate(Self::get_section_name(), errors);
    }
}

pub struct CaptchaCodeConfigManager {
    pub inner: BaseConfigManager<CaptchaCodeAppConfig>,
}

impl CaptchaCodeConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(CaptchaCodeConfigManager { inner })
    }
    pub fn get_config_arc(&self) -> Arc<RwLock<Arc<CaptchaCodeAppConfig>>> {
        self.inner.get_config_arc()
    }
    pub async fn with_config<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&CaptchaCodeConfig) -> R,
    {
        self.inner.with_config(|c| f(&c.captcha_code)).await
    }
    pub async fn normalize_secrets(&self) -> Result<(), Box<dyn std::error::Error>> {
        let config_arc = self.inner.get_config_arc();
        let mut writer = config_arc.write().await;
        let config_mut = Arc::make_mut(&mut writer);
        if config_mut
            .captcha_code
            .secret_key
            .as_ref()
            .is_some_and(|s| s.as_ref() != "<REDACTED>")
        {
            let key = yh_config_infra::utils::normalize_and_hash_secret(
                &mut config_mut.captcha_code.secret_key,
            )?;
            let lock = CACHED_KEY.get_or_init(|| Arc::new(RwLock::new(None)));
            *lock.write().await = Some(key);
        }
        Ok(())
    }
    pub async fn validate(&self) -> Result<(), String> {
        self.inner
            .with_config(|cfg| {
                let mut errors = Vec::new();
                cfg.validate(&mut errors);
                if errors.is_empty() {
                    Ok(())
                } else {
                    Err(errors.join(", "))
                }
            })
            .await
    }
}

impl_config_manager_boilerplate!(
    CaptchaCodeConfigManager,
    CaptchaCodeAppConfig,
    CAPTCHA_CODE_CONFIG_MANAGER,
    init_captcha_code_config,
    get_captcha_code_config_manager
);

pub async fn update_captcha_code_cached_key() -> Result<(), String> {
    if let Some(m) = get_captcha_code_config_manager() {
        m.normalize_secrets().await.map_err(|e| e.to_string())?;
        Ok(())
    } else {
        Err("Captcha config manager not initialized".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_captcha_config_validation() {
        let mut cfg = CaptchaCodeAppConfig {
            captcha_code: CaptchaCodeConfig {
                captcha_provider: None,
                code_length: None,
                expires_in: None,
                difficulty_easy: None,
                difficulty_medium: None,
                difficulty_hard: None,
                secret_key: None,
                limit_target: None,
                limit_ip: None,
                limit_client: None,
                limit_user: None,
                max_verification_failures: None,
                max_verification_failures_ip: None,
                verification_failure_cooldown: None,
                max_requests_global_hour: None,
                ip_blacklist_threshold: None,
                ip_high_risk_threshold: None,
                user_id_blacklist_threshold: None,
                user_id_high_risk_threshold: None,
                client_id_blacklist_threshold: None,
                client_id_high_risk_threshold: None,
                target_blacklist_threshold: None,
                target_high_risk_threshold: None,
                suspicious_targets_threshold: None,
                ip_blacklist_duration: None,
                graphic_cache_size: None,
                graphic_cache_size_low_memory: None,
                graphic_cache_size_throughput: None,
                graphic_gen_concurrency: None,
                max_gen_concurrency: None,
                token_decrypt_timeout_ms: None,
                pool_check_interval_secs: None,
                sliding_window_buckets: None,
                max_batch_size: None,
                emergency_fill_multiplier: None,
                char_pool_graphic: None,
                char_pool_text: None,
                max_attempts_graphic: None,
                resend_cooldown: None,
                cf_turnstile: None,
            },
        };


        let mut errors = Vec::new();
        cfg.validate(&mut errors);
        assert!(!errors.is_empty(), "All-None config should produce errors");


        cfg.captcha_code.code_length = Some(4);
        cfg.captcha_code.expires_in = Some(300);
        cfg.captcha_code.secret_key = Some("very-long-secret-key-at-least-32-bytes-long".into());
        let mut errors = Vec::new();
        cfg.validate(&mut errors);

    }
}
