use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::ToSchema;
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};

#[derive(Debug, Serialize, Deserialize, PartialEq, ToSchema, ConfigDoc)]
pub struct SafeAccessGuardConfig {
    #[config(
        desc_zh = "启用安全风控系统，提供访问频率检测和IP封禁功能",
        desc_en = "Enable security risk assessment system, provides access frequency detection and IP blocking functionality",
        example = "true"
    )]
    pub enable_risk_assessment: Option<bool>,
    #[config(
        desc_zh = "是否记录IP地址访问历史，用于风控分析和统计",
        desc_en = "Whether to record IP address access history for risk analysis and statistics",
        example = "true"
    )]
    pub record_access_history: Option<bool>,
    #[config(
        desc_zh = "自动封禁阈值，风险评分达到此值时自动封禁IP",
        desc_en = "Auto block threshold, IP is automatically blocked when risk score reaches this value",
        example = "100"
    )]
    pub auto_block_threshold: Option<u32>,
    #[config(
        desc_zh = "访问历史记录保留时长（秒），超出将被清理",
        desc_en = "Access history retention duration (seconds), records beyond this will be cleaned",
        example = "86400"
    )]
    pub history_retention_secs: Option<u64>,
    #[config(
        desc_zh = "历史记录清理间隔时间（秒），定期清理过期记录",
        desc_en = "History record cleanup interval (seconds), periodically cleans expired records",
        example = "3600"
    )]
    pub cleanup_interval_secs: Option<u64>,
    #[config(
        desc_zh = "布隆过滤器误报率，值0-1，越小越准确但内存占用越大",
        desc_en = "Bloom filter false positive rate, value 0-1, smaller value means more accurate but more memory",
        example = "0.01"
    )]
    pub bloom_filter_fp_rate: Option<f64>,
    #[config(
        desc_zh = "布隆过滤器容量，预估的元素数量。低性能设备建议10000-50000以减少内存占用，32MB内存设备建议10000",
        desc_en = "Bloom filter capacity, estimated number of elements. Low-performance devices: recommend 10000-50000 to reduce memory usage, 32MB RAM: recommend 10000",
        example = "1000000"
    )]
    pub bloom_filter_capacity: Option<usize>,
    #[config(
        desc_zh = "IP地址封禁时长（秒），自动封禁后解封时间",
        desc_en = "IP address block duration (seconds), unblock time after automatic blocking",
        example = "3600"
    )]
    pub ip_block_duration_secs: Option<u64>,
    #[config(
        desc_zh = "暴力破解检测阈值，失败次数超出此值触发暴力破解防护",
        desc_en = "Brute force detection threshold, triggers brute force protection when failures exceed this value",
        example = "10"
    )]
    pub brute_force_threshold: Option<u32>,
    #[config(
        desc_zh = "暴力破解锁定时长（秒），触发暴力破解后的锁定时间",
        desc_en = "Brute force lockout duration (seconds), lock time after triggering brute force",
        example = "1800"
    )]
    pub brute_force_lockout_secs: Option<u64>,
    #[config(
        desc_zh = "验证码触发阈值，失败次数达到此值时要求验证码",
        desc_en = "Captcha trigger threshold, requires captcha when failures reach this value",
        example = "3"
    )]
    pub captcha_threshold: Option<u32>,
    #[config(
        desc_zh = "失败计数器过期时间（秒），失败记录的存活时间",
        desc_en = "Failure counter expiration time (seconds), survival time of failure records",
        example = "3600"
    )]
    pub fail_counter_ttl_secs: Option<u64>,
    #[config(
        desc_zh = "安全报警阈值，风险评分达到此值时发送报警",
        desc_en = "Security alert threshold, sends alert when risk score reaches this value",
        example = "5"
    )]
    pub alert_threshold: Option<u32>,
}
impl SafeAccessGuardConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_bool!(
            self.enable_risk_assessment,
            s,
            "enable_risk_assessment",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.record_access_history,
            s,
            "record_access_history",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.auto_block_threshold,
            s,
            "auto_block_threshold",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.history_retention_secs,
            s,
            "history_retention_secs",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.cleanup_interval_secs,
            s,
            "cleanup_interval_secs",
            errors
        );
        yh_config_infra::config_collect_range!(
            self.bloom_filter_fp_rate,
            s,
            "bloom_filter_fp_rate",
            0.0,
            1.0,
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.bloom_filter_capacity,
            s,
            "bloom_filter_capacity",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.ip_block_duration_secs,
            s,
            "ip_block_duration_secs",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.brute_force_threshold,
            s,
            "brute_force_threshold",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.brute_force_lockout_secs,
            s,
            "brute_force_lockout_secs",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.captcha_threshold,
            s,
            "captcha_threshold",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.fail_counter_ttl_secs,
            s,
            "fail_counter_ttl_secs",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.alert_threshold,
            s,
            "alert_threshold",
            errors
        );
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct SafeAccessGuardAppConfig {
    #[config(
        desc_zh = "安全风控与防刷配置",
        desc_en = "Security risk control and anti-abuse configuration"
    )]
    pub safeaccess_guard: SafeAccessGuardConfig,
}

impl ConfigApp for SafeAccessGuardAppConfig {
    fn get_section_name() -> &'static str {
        "safeaccess_guard"
    }
}

impl SafeAccessGuardAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.safeaccess_guard
            .validate(Self::get_section_name(), errors);
    }
}

pub struct SafeAccessGuardConfigManager {
    pub inner: BaseConfigManager<SafeAccessGuardAppConfig>,
}

#[derive(Debug, Clone, Copy)]
pub struct SafeAccessPreAuthConfig {
    pub ip_block_duration_secs: u64,
    pub brute_force_threshold: u32,
    pub brute_force_lockout_secs: u64,
    pub captcha_threshold: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct SafeAccessReportConfig {
    pub fail_counter_ttl_secs: u64,
    pub alert_threshold: u32,
    pub brute_force_threshold: u32,
    pub ip_block_duration_secs: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct SafeAccessBloomConfig {
    pub bloom_filter_fp_rate: f64,
    pub bloom_filter_capacity: usize,
}

impl SafeAccessGuardConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(Self { inner })
    }
    pub fn get_config_arc(&self) -> Arc<tokio::sync::RwLock<Arc<SafeAccessGuardAppConfig>>> {
        self.inner.get_config_arc()
    }
    pub async fn get_ip_block_duration_secs(&self) -> u64 {
        self.inner
            .get_field(|cfg| {
                *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.ip_block_duration_secs,
                    "safeaccess_guard",
                    "ip_block_duration_secs"
                )
            })
            .await
    }
    pub async fn get_brute_force_threshold(&self) -> u32 {
        self.inner
            .get_field(|cfg| {
                *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.brute_force_threshold,
                    "safeaccess_guard",
                    "brute_force_threshold"
                )
            })
            .await
    }
    pub async fn get_brute_force_lockout_secs(&self) -> u64 {
        self.inner
            .get_field(|cfg| {
                *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.brute_force_lockout_secs,
                    "safeaccess_guard",
                    "brute_force_lockout_secs"
                )
            })
            .await
    }
    pub async fn get_captcha_threshold(&self) -> u32 {
        self.inner
            .get_field(|cfg| {
                *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.captcha_threshold,
                    "safeaccess_guard",
                    "captcha_threshold"
                )
            })
            .await
    }
    pub async fn get_fail_counter_ttl_secs(&self) -> u64 {
        self.inner
            .get_field(|cfg| {
                *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.fail_counter_ttl_secs,
                    "safeaccess_guard",
                    "fail_counter_ttl_secs"
                )
            })
            .await
    }
    pub async fn get_alert_threshold(&self) -> u32 {
        self.inner
            .get_field(|cfg| {
                *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.alert_threshold,
                    "safeaccess_guard",
                    "alert_threshold"
                )
            })
            .await
    }
    pub async fn get_bloom_filter_fp_rate(&self) -> f64 {
        self.inner
            .get_field(|cfg| {
                *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.bloom_filter_fp_rate,
                    "safeaccess_guard",
                    "bloom_filter_fp_rate"
                )
            })
            .await
    }
    pub async fn get_bloom_filter_capacity(&self) -> usize {
        self.inner
            .get_field(|cfg| {
                *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.bloom_filter_capacity,
                    "safeaccess_guard",
                    "bloom_filter_capacity"
                )
            })
            .await
    }
    pub async fn get_config(&self) -> Arc<SafeAccessGuardConfig> {
        self.inner
            .with_config(|cfg| {
                Arc::new(SafeAccessGuardConfig {
                    enable_risk_assessment: Some(*yh_config_infra::config_require!(
                        cfg.safeaccess_guard.enable_risk_assessment,
                        "safeaccess_guard",
                        "enable_risk_assessment"
                    )),
                    record_access_history: Some(*yh_config_infra::config_require!(
                        cfg.safeaccess_guard.record_access_history,
                        "safeaccess_guard",
                        "record_access_history"
                    )),
                    auto_block_threshold: Some(*yh_config_infra::config_require!(
                        cfg.safeaccess_guard.auto_block_threshold,
                        "safeaccess_guard",
                        "auto_block_threshold"
                    )),
                    history_retention_secs: Some(*yh_config_infra::config_require!(
                        cfg.safeaccess_guard.history_retention_secs,
                        "safeaccess_guard",
                        "history_retention_secs"
                    )),
                    cleanup_interval_secs: Some(*yh_config_infra::config_require!(
                        cfg.safeaccess_guard.cleanup_interval_secs,
                        "safeaccess_guard",
                        "cleanup_interval_secs"
                    )),
                    bloom_filter_fp_rate: Some(*yh_config_infra::config_require!(
                        cfg.safeaccess_guard.bloom_filter_fp_rate,
                        "safeaccess_guard",
                        "bloom_filter_fp_rate"
                    )),
                    bloom_filter_capacity: Some(*yh_config_infra::config_require!(
                        cfg.safeaccess_guard.bloom_filter_capacity,
                        "safeaccess_guard",
                        "bloom_filter_capacity"
                    )),
                    ip_block_duration_secs: Some(*yh_config_infra::config_require!(
                        cfg.safeaccess_guard.ip_block_duration_secs,
                        "safeaccess_guard",
                        "ip_block_duration_secs"
                    )),
                    brute_force_threshold: Some(*yh_config_infra::config_require!(
                        cfg.safeaccess_guard.brute_force_threshold,
                        "safeaccess_guard",
                        "brute_force_threshold"
                    )),
                    brute_force_lockout_secs: Some(*yh_config_infra::config_require!(
                        cfg.safeaccess_guard.brute_force_lockout_secs,
                        "safeaccess_guard",
                        "brute_force_lockout_secs"
                    )),
                    captcha_threshold: Some(*yh_config_infra::config_require!(
                        cfg.safeaccess_guard.captcha_threshold,
                        "safeaccess_guard",
                        "captcha_threshold"
                    )),
                    fail_counter_ttl_secs: Some(*yh_config_infra::config_require!(
                        cfg.safeaccess_guard.fail_counter_ttl_secs,
                        "safeaccess_guard",
                        "fail_counter_ttl_secs"
                    )),
                    alert_threshold: Some(*yh_config_infra::config_require!(
                        cfg.safeaccess_guard.alert_threshold,
                        "safeaccess_guard",
                        "alert_threshold"
                    )),
                })
            })
            .await
    }
    pub async fn get_pre_auth_config(&self) -> SafeAccessPreAuthConfig {
        self.inner
            .with_config(|cfg| SafeAccessPreAuthConfig {
                ip_block_duration_secs: *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.ip_block_duration_secs,
                    "safeaccess_guard",
                    "ip_block_duration_secs"
                ),
                brute_force_threshold: *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.brute_force_threshold,
                    "safeaccess_guard",
                    "brute_force_threshold"
                ),
                brute_force_lockout_secs: *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.brute_force_lockout_secs,
                    "safeaccess_guard",
                    "brute_force_lockout_secs"
                ),
                captcha_threshold: *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.captcha_threshold,
                    "safeaccess_guard",
                    "captcha_threshold"
                ),
            })
            .await
    }
    pub async fn get_report_config(&self) -> SafeAccessReportConfig {
        self.inner
            .with_config(|cfg| SafeAccessReportConfig {
                fail_counter_ttl_secs: *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.fail_counter_ttl_secs,
                    "safeaccess_guard",
                    "fail_counter_ttl_secs"
                ),
                alert_threshold: *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.alert_threshold,
                    "safeaccess_guard",
                    "alert_threshold"
                ),
                brute_force_threshold: *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.brute_force_threshold,
                    "safeaccess_guard",
                    "brute_force_threshold"
                ),
                ip_block_duration_secs: *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.ip_block_duration_secs,
                    "safeaccess_guard",
                    "ip_block_duration_secs"
                ),
            })
            .await
    }
    pub async fn get_bloom_config(&self) -> SafeAccessBloomConfig {
        self.inner
            .with_config(|cfg| SafeAccessBloomConfig {
                bloom_filter_fp_rate: *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.bloom_filter_fp_rate,
                    "safeaccess_guard",
                    "bloom_filter_fp_rate"
                ),
                bloom_filter_capacity: *yh_config_infra::config_require!(
                    cfg.safeaccess_guard.bloom_filter_capacity,
                    "safeaccess_guard",
                    "bloom_filter_capacity"
                ),
            })
            .await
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
    SafeAccessGuardConfigManager,
    SafeAccessGuardAppConfig,
    SAFE_ACCESS_GUARD_CONFIG_MANAGER,
    init_safeaccess_guard_config,
    get_safeaccess_guard_config_manager
);

pub async fn get_safeaccess_guard_config() -> Option<Arc<SafeAccessGuardConfig>> {
    if let Some(manager) = get_safeaccess_guard_config_manager() {
        Some(manager.get_config().await)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_config() -> SafeAccessGuardAppConfig {
        SafeAccessGuardAppConfig {
            safeaccess_guard: SafeAccessGuardConfig {
                enable_risk_assessment: Some(true),
                record_access_history: Some(true),
                auto_block_threshold: Some(100),
                history_retention_secs: Some(86400),
                cleanup_interval_secs: Some(3600),
                bloom_filter_fp_rate: Some(0.01),
                bloom_filter_capacity: Some(100000),
                ip_block_duration_secs: Some(3600),
                brute_force_threshold: Some(10),
                brute_force_lockout_secs: Some(1800),
                captcha_threshold: Some(3),
                fail_counter_ttl_secs: Some(3600),
                alert_threshold: Some(5),
            },
        }
    }

    #[test]
    fn validate_accepts_valid_safeaccess_values() {
        let cfg = valid_config();
        let mut errors = Vec::new();
        cfg.validate(&mut errors);
        assert!(errors.is_empty());
    }

    #[test]
    fn validate_rejects_out_of_range_bloom_filter_rate() {
        let mut cfg = valid_config();
        cfg.safeaccess_guard.bloom_filter_fp_rate = Some(1.5);
        let mut errors = Vec::new();
        cfg.validate(&mut errors);
        assert!(!errors.is_empty());
        assert!(errors.join("|").contains("bloom_filter_fp_rate"));
    }

    #[test]
    fn validate_rejects_zero_thresholds() {
        let mut cfg = valid_config();
        cfg.safeaccess_guard.auto_block_threshold = Some(0);
        cfg.safeaccess_guard.captcha_threshold = Some(0);
        let mut errors = Vec::new();
        cfg.validate(&mut errors);
        let merged = errors.join("|");
        assert!(merged.contains("auto_block_threshold"));
        assert!(merged.contains("captcha_threshold"));
    }
}
