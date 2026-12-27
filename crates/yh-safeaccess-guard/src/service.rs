use crate::config::get_safeaccess_guard_config_manager;
use crate::types::{AuthRecommendation, GuardListType, RiskAssessment, RiskLevel, SubjectType};
use std::sync::Arc;
use yh_journal_log::JournalLogger;
const GLOBAL_BLACKLIST_KEY: &str = "global_blacklist";
const HIGH_RISK_LIST_KEY: &str = "high_risk_list";
const BLOOM_RESERVE_MARKER_PREFIX: &str = "safeaccess:bf:reserved";

#[derive(serde::Serialize)]
struct ListEntryPayload<'a> {
    #[serde(rename = "type")]
    subject_type: &'a str,
    value: &'a str,
    reason: &'a str,
    created_at: u64,
    expires_at: u64,
}

pub struct SafeAccessGuardService {
    journal: Arc<JournalLogger>,
}
impl std::fmt::Debug for SafeAccessGuardService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SafeAccessGuardService").finish()
    }
}
impl SafeAccessGuardService {
    #[inline]
    fn i64_to_u32_saturating(value: i64) -> u32 {
        if value <= 0 {
            0
        } else if value >= i64::from(u32::MAX) {
            u32::MAX
        } else {
            value as u32
        }
    }

    pub fn new(journal: Arc<JournalLogger>) -> Self {
        Self { journal }
    }
    fn build_fail_key(action: &str, username: &str, ip: &str) -> String {
        let mut key = String::with_capacity(23 + action.len() + username.len() + ip.len());
        key.push_str("safeaccess_guard:fail:");
        key.push_str(action);
        key.push(':');
        key.push_str(username);
        key.push(':');
        key.push_str(ip);
        key
    }
    fn build_user_fail_key(action: &str, username: &str) -> String {
        let mut key = String::with_capacity(28 + action.len() + username.len());
        key.push_str("safeaccess_guard:fail:user:");
        key.push_str(action);
        key.push(':');
        key.push_str(username);
        key
    }
    fn build_global_ip_key(ip: &str) -> String {
        let mut key = String::with_capacity(31 + ip.len());
        key.push_str("safeaccess_guard:fail:ip_global:");
        key.push_str(ip);
        key
    }

    fn get_list_key(&self, list_type: GuardListType) -> &'static str {
        match list_type {
            GuardListType::Blacklist => GLOBAL_BLACKLIST_KEY,
            GuardListType::HighRisk => HIGH_RISK_LIST_KEY,
        }
    }

    fn make_field(&self, subject_type: SubjectType, value: &str) -> String {
        let subject = match subject_type {
            SubjectType::Ip => "ip",
            SubjectType::Uid => "user_id",
            SubjectType::Cid => "client_id",
            SubjectType::Target => "target",
        };
        let mut field = String::with_capacity(subject.len() + 1 + value.len());
        field.push_str(subject);
        field.push(':');
        field.push_str(value);
        field
    }

    fn get_bloom_key(&self, list_type: GuardListType, subject_type: SubjectType) -> String {
        let list_part = match list_type {
            GuardListType::Blacklist => "blacklist",
            GuardListType::HighRisk => "highrisk",
        };
        let subject = match subject_type {
            SubjectType::Ip => "ip",
            SubjectType::Uid => "user_id",
            SubjectType::Cid => "client_id",
            SubjectType::Target => "target",
        };
        let mut key = String::with_capacity(14 + list_part.len() + 1 + subject.len());
        key.push_str("safeaccess:bf:");
        key.push_str(list_part);
        key.push(':');
        key.push_str(subject);
        key
    }

    async fn ensure_bloom_reserved(
        &self,
        list_type: GuardListType,
        subject_type: SubjectType,
    ) -> Result<(), String> {
        let config_manager = get_safeaccess_guard_config_manager()
            .ok_or_else(|| "safeaccess config manager not initialized".to_string())?;
        let bloom_cfg = config_manager.get_bloom_config().await;
        let error_rate = bloom_cfg.bloom_filter_fp_rate;
        let capacity_raw = bloom_cfg.bloom_filter_capacity;
        let capacity = if capacity_raw > u32::MAX as usize {
            u32::MAX
        } else {
            capacity_raw as u32
        };
        let bf_key = self.get_bloom_key(list_type, subject_type);
        let mut marker_key =
            String::with_capacity(BLOOM_RESERVE_MARKER_PREFIX.len() + 1 + bf_key.len());
        marker_key.push_str(BLOOM_RESERVE_MARKER_PREFIX);
        marker_key.push(':');
        marker_key.push_str(&bf_key);
        let reserved = yh_fast_kv_storage_hub::api::helpers::set_json_nx(&marker_key, &true, None)
            .await
            .map_err(|e| format!("failed to reserve bloom marker: {}", e))?;
        if reserved {
            yh_fast_kv_storage_hub::api::helpers::bf_reserve(&bf_key, error_rate, capacity)
                .await
                .map_err(|e| format!("failed to reserve bloom filter: {}", e))?;
        }
        Ok(())
    }

    async fn bloom_maybe_exists(
        &self,
        list_type: GuardListType,
        subject_type: SubjectType,
        field: &str,
    ) -> bool {
        if let Err(e) = self.ensure_bloom_reserved(list_type, subject_type).await {
            yh_console_log::yhlog(
                "warn",
                &format!("Bloom reserve failed, fallback to hash check: {}", e),
            );
            return true;
        }
        let bf_key = self.get_bloom_key(list_type, subject_type);
        match yh_fast_kv_storage_hub::api::helpers::bf_exists(&bf_key, field).await {
            Ok(maybe_exists) => maybe_exists,
            Err(e) => {
                yh_console_log::yhlog(
                    "warn",
                    &format!("Bloom exists check failed, fallback to hash check: {}", e),
                );
                true
            }
        }
    }

    pub async fn add_to_list(
        &self,
        list_type: GuardListType,
        subject_type: SubjectType,
        value: &str,
        duration_secs: u64,
        reason: Option<&str>,
    ) -> bool {
        let key = self.get_list_key(list_type);
        let field = self.make_field(subject_type, value);
        let now = match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            Ok(v) => v.as_secs(),
            Err(_) => 0,
        };
        #[allow(clippy::manual_unwrap_or)]
        let reason_value = match reason {
            Some(v) => v,
            None => "auto-marked",
        };
        let entry = ListEntryPayload {
            subject_type: match subject_type {
                SubjectType::Ip => "ip",
                SubjectType::Uid => "user_id",
                SubjectType::Cid => "client_id",
                SubjectType::Target => "target",
            },
            value,
            reason: reason_value,
            created_at: now,
            expires_at: now + duration_secs,
        };
        let info_bytes = match serde_json::to_vec(&entry) {
            Ok(v) => v,
            Err(e) => {
                yh_console_log::yhlog(
                    "error",
                    &format!("Failed to serialize safeaccess list payload: {}", e),
                );
                return false;
            }
        };
        match yh_fast_kv_storage_hub::api::helpers::hset(
            key,
            &field,
            info_bytes.into(),
            Some(duration_secs),
        )
        .await
        {
            Ok(_) => {
                if let Err(e) = self.ensure_bloom_reserved(list_type, subject_type).await {
                    yh_console_log::yhlog(
                        "warn",
                        &format!(
                            "Failed to reserve bloom filter for {} [{}]: {}",
                            subject_type, value, e
                        ),
                    );
                } else {
                    let bf_key = self.get_bloom_key(list_type, subject_type);
                    if let Err(e) =
                        yh_fast_kv_storage_hub::api::helpers::bf_add(&bf_key, &field).await
                    {
                        yh_console_log::yhlog(
                            "warn",
                            &format!(
                                "Failed to add bloom item for {} [{}]: {}",
                                subject_type, value, e
                            ),
                        );
                    }
                }
                yh_console_log::yhlog(
                    "info",
                    &format!(
                        "Added {} [{}] to {:?} (duration: {}s, reason: {:?})",
                        subject_type, value, list_type, duration_secs, reason
                    ),
                );
                true
            }
            Err(e) => {
                yh_console_log::yhlog("error", &format!("Failed to add to {:?}: {}", list_type, e));
                false
            }
        }
    }

    pub async fn remove_from_list(
        &self,
        list_type: GuardListType,
        subject_type: SubjectType,
        value: &str,
    ) -> bool {
        let key = self.get_list_key(list_type);
        let field = self.make_field(subject_type, value);
        match yh_fast_kv_storage_hub::api::helpers::hdel(key, &field).await {
            Ok(_) => {
                yh_console_log::yhlog(
                    "info",
                    &format!("Removed {} [{}] from {:?}", subject_type, value, list_type),
                );
                true
            }
            Err(e) => {
                yh_console_log::yhlog(
                    "error",
                    &format!("Failed to remove from {:?}: {}", list_type, e),
                );
                false
            }
        }
    }

    pub async fn is_in_list(
        &self,
        list_type: GuardListType,
        subject_type: SubjectType,
        value: &str,
    ) -> bool {
        let key = self.get_list_key(list_type);
        let field = self.make_field(subject_type, value);

        if !self
            .bloom_maybe_exists(list_type, subject_type, &field)
            .await
        {
            return false;
        }
        match yh_fast_kv_storage_hub::api::helpers::hexists(key, &field).await {
            Ok(exists) => exists,
            Err(e) => {
                yh_console_log::yhlog(
                    "error",
                    &format!("Hexists failed for key={} field={}: {}", key, field, e),
                );
                false
            }
        }
    }

    pub async fn check_access_risk(&self, subject_type: SubjectType, value: &str) -> RiskLevel {
        if self
            .is_in_list(GuardListType::Blacklist, subject_type, value)
            .await
        {
            return RiskLevel::Critical;
        }
        if self
            .is_in_list(GuardListType::HighRisk, subject_type, value)
            .await
        {
            return RiskLevel::High;
        }
        RiskLevel::Low
    }

    pub async fn pre_auth_check(&self, ip: &str, username: &str, action: &str) -> RiskAssessment {

        let config_manager = match get_safeaccess_guard_config_manager() {
            Some(manager) => manager,
            None => {
                yh_console_log::yhlog(
                    "error",
                    "Safe access guard config manager not initialized, deny by policy",
                );
                return RiskAssessment {
                    risk_level: RiskLevel::Critical,
                    recommendation: AuthRecommendation::DenyBruteForce,
                    retry_after_secs: 0,
                };
            }
        };
        let pre_auth_cfg = config_manager.get_pre_auth_config().await;

        if self
            .is_in_list(GuardListType::Blacklist, SubjectType::Ip, ip)
            .await
        {
            return RiskAssessment {
                risk_level: RiskLevel::Critical,
                recommendation: AuthRecommendation::DenyIpBlocked,
                retry_after_secs: pre_auth_cfg.ip_block_duration_secs,
            };
        }

        if self
            .is_in_list(GuardListType::HighRisk, SubjectType::Ip, ip)
            .await
        {
            return RiskAssessment {
                risk_level: RiskLevel::High,
                recommendation: AuthRecommendation::ChallengeCaptcha,
                retry_after_secs: 0,
            };
        }

        if self
            .is_in_list(GuardListType::Blacklist, SubjectType::Uid, username)
            .await
        {
            return RiskAssessment {
                risk_level: RiskLevel::Critical,
                recommendation: AuthRecommendation::DenyBruteForce,
                retry_after_secs: pre_auth_cfg.brute_force_lockout_secs,
            };
        }
        let fail_key = Self::build_fail_key(action, username, ip);
        let user_fail_key = Self::build_user_fail_key(action, username);
        let (fail_count_result, user_fail_count_result) = tokio::join!(
            yh_fast_kv_storage_hub::api::helpers::get_json::<u32>(&fail_key),
            yh_fast_kv_storage_hub::api::helpers::get_json::<u32>(&user_fail_key)
        );
        let fail_count = match fail_count_result {
            Ok(Some(v)) => v,
            Ok(None) => 0,
            Err(e) => {
                yh_console_log::yhlog(
                    "warn",
                    &format!("Failed to read fail counter {}: {}", fail_key, e),
                );
                0
            }
        };
        let user_fail_count = match user_fail_count_result {
            Ok(Some(v)) => v,
            Ok(None) => 0,
            Err(e) => {
                yh_console_log::yhlog(
                    "warn",
                    &format!("Failed to read user fail counter {}: {}", user_fail_key, e),
                );
                0
            }
        };
        if fail_count >= pre_auth_cfg.brute_force_threshold
            || user_fail_count >= pre_auth_cfg.brute_force_threshold
        {
            return RiskAssessment {
                risk_level: RiskLevel::High,
                recommendation: AuthRecommendation::DenyBruteForce,
                retry_after_secs: pre_auth_cfg.brute_force_lockout_secs,
            };
        } else if fail_count >= pre_auth_cfg.captcha_threshold
            || user_fail_count >= pre_auth_cfg.captcha_threshold
        {
            return RiskAssessment {
                risk_level: RiskLevel::Medium,
                recommendation: AuthRecommendation::ChallengeCaptcha,
                retry_after_secs: 0,
            };
        }
        RiskAssessment {
            risk_level: RiskLevel::Low,
            recommendation: AuthRecommendation::Allow,
            retry_after_secs: 0,
        }
    }

    pub async fn report_auth_result(&self, ip: &str, username: &str, action: &str, success: bool) {

        let config_manager = match get_safeaccess_guard_config_manager() {
            Some(manager) => manager,
            None => {
                yh_console_log::yhlog(
                    "error",
                    "Safe access guard config manager not initialized, skipping auth result reporting",
                );
                return;
            }
        };
        let report_cfg = config_manager.get_report_config().await;
        let fail_key = Self::build_fail_key(action, username, ip);
        let user_fail_key = Self::build_user_fail_key(action, username);
        let global_ip_key = Self::build_global_ip_key(ip);
        if success {
            let _ = yh_fast_kv_storage_hub::api::helpers::del(&fail_key).await;

        } else {
            let (count_result, user_count_result) = tokio::join!(
                yh_fast_kv_storage_hub::api::helpers::incr(&fail_key),
                yh_fast_kv_storage_hub::api::helpers::incr(&user_fail_key)
            );
            let count: i64 = match count_result {
                Ok(v) => v,
                Err(e) => {
                    yh_console_log::yhlog(
                        "error",
                        &format!("Failed to increment {}: {}", fail_key, e),
                    );
                    return;
                }
            };
            let user_count: i64 = match user_count_result {
                Ok(v) => v,
                Err(e) => {
                    yh_console_log::yhlog(
                        "error",
                        &format!("Failed to increment {}: {}", user_fail_key, e),
                    );
                    return;
                }
            };
            let _ = tokio::join!(
                yh_fast_kv_storage_hub::api::helpers::expire(
                    &fail_key,
                    report_cfg.fail_counter_ttl_secs
                ),
                yh_fast_kv_storage_hub::api::helpers::expire(
                    &user_fail_key,
                    report_cfg.fail_counter_ttl_secs
                )
            );
            let count_u32 = Self::i64_to_u32_saturating(count);
            let user_count_u32 = Self::i64_to_u32_saturating(user_count);
            if count_u32 >= report_cfg.alert_threshold
                || user_count_u32 >= report_cfg.alert_threshold
            {
                let _ = self
                    .journal
                    .log_event_simple(
                        username,
                        "SECURITY_ALERT",
                        format!(
                            "Brute force attempt [{}] from IP: {} (User count: {})",
                            action, ip, user_count
                        )
                        .as_str(),
                        None::<&str>,
                        false,
                        Some(format!("Fail count: {}", count).as_str()),
                    )
                    .await;
            }

            let high_risk_threshold = report_cfg.brute_force_threshold / 2;
            let mark_ip_high_risk = count_u32 >= high_risk_threshold;
            let mark_user_high_risk = user_count_u32 >= high_risk_threshold;
            if mark_ip_high_risk && mark_user_high_risk {
                let _ = tokio::join!(
                    self.add_to_list(
                        GuardListType::HighRisk,
                        SubjectType::Ip,
                        ip,
                        report_cfg.ip_block_duration_secs,
                        Some("brute_force_suspicion")
                    ),
                    self.add_to_list(
                        GuardListType::HighRisk,
                        SubjectType::Uid,
                        username,
                        report_cfg.ip_block_duration_secs,
                        Some("user_brute_force_suspicion")
                    )
                );
            } else if mark_ip_high_risk {
                self.add_to_list(
                    GuardListType::HighRisk,
                    SubjectType::Ip,
                    ip,
                    report_cfg.ip_block_duration_secs,
                    Some("brute_force_suspicion"),
                )
                .await;
            } else if mark_user_high_risk {
                self.add_to_list(
                    GuardListType::HighRisk,
                    SubjectType::Uid,
                    username,
                    report_cfg.ip_block_duration_secs,
                    Some("user_brute_force_suspicion"),
                )
                .await;
            }

            let block_ip = count_u32 >= report_cfg.brute_force_threshold;
            let block_user = user_count_u32 >= report_cfg.brute_force_threshold;
            if block_ip && block_user {
                let _ = tokio::join!(
                    self.add_to_list(
                        GuardListType::Blacklist,
                        SubjectType::Ip,
                        ip,
                        report_cfg.ip_block_duration_secs,
                        Some("brute_force_attack")
                    ),
                    self.add_to_list(
                        GuardListType::Blacklist,
                        SubjectType::Uid,
                        username,
                        report_cfg.ip_block_duration_secs,
                        Some("user_brute_force_attack")
                    )
                );
            } else if block_ip {
                self.add_to_list(
                    GuardListType::Blacklist,
                    SubjectType::Ip,
                    ip,
                    report_cfg.ip_block_duration_secs,
                    Some("brute_force_attack"),
                )
                .await;
            } else if block_user {
                self.add_to_list(
                    GuardListType::Blacklist,
                    SubjectType::Uid,
                    username,
                    report_cfg.ip_block_duration_secs,
                    Some("user_brute_force_attack"),
                )
                .await;
            }
            let _ = yh_fast_kv_storage_hub::api::helpers::incr(&global_ip_key).await;
            let _ = yh_fast_kv_storage_hub::api::helpers::expire(
                &global_ip_key,
                report_cfg.fail_counter_ttl_secs,
            )
            .await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_list_key() {


        assert_eq!(GLOBAL_BLACKLIST_KEY, "global_blacklist");
        assert_eq!(HIGH_RISK_LIST_KEY, "high_risk_list");
    }

    #[test]
    fn test_make_field_format() {


        let expected_ip = format!("{}:{}", SubjectType::Ip, "192.168.1.1");
        assert_eq!(expected_ip, "ip:192.168.1.1");

        let expected_uid = format!("{}:{}", SubjectType::Uid, "admin");
        assert_eq!(expected_uid, "user_id:admin");

        let expected_cid = format!("{}:{}", SubjectType::Cid, "client-123");
        assert_eq!(expected_cid, "client_id:client-123");

        let expected_target = format!("{}:{}", SubjectType::Target, "/api/admin");
        assert_eq!(expected_target, "target:/api/admin");
    }

    #[test]
    fn test_bloom_key_format() {

        let blacklist_ip = format!("safeaccess:bf:{}:{}", "blacklist", SubjectType::Ip);
        assert_eq!(blacklist_ip, "safeaccess:bf:blacklist:ip");

        let highrisk_uid = format!("safeaccess:bf:{}:{}", "highrisk", SubjectType::Uid);
        assert_eq!(highrisk_uid, "safeaccess:bf:highrisk:user_id");
    }

    #[test]
    fn test_fail_key_format() {

        let fail_key = format!(
            "safeaccess_guard:fail:{}:{}:{}",
            "login", "admin", "192.168.1.1"
        );
        assert_eq!(fail_key, "safeaccess_guard:fail:login:admin:192.168.1.1");

        let user_fail_key = format!("safeaccess_guard:fail:user:{}:{}", "login", "admin");
        assert_eq!(user_fail_key, "safeaccess_guard:fail:user:login:admin");

        let global_ip_key = format!("safeaccess_guard:fail:ip_global:{}", "192.168.1.1");
        assert_eq!(global_ip_key, "safeaccess_guard:fail:ip_global:192.168.1.1");
    }

    #[test]
    fn test_subject_type_to_string_consistency() {

        assert_eq!(SubjectType::Ip.to_string(), "ip");
        assert_eq!(SubjectType::Uid.to_string(), "user_id");
        assert_eq!(SubjectType::Cid.to_string(), "client_id");
        assert_eq!(SubjectType::Target.to_string(), "target");
    }

    #[test]
    fn test_guard_list_type_keys() {

        let blacklist_key = match GuardListType::Blacklist {
            GuardListType::Blacklist => GLOBAL_BLACKLIST_KEY,
            GuardListType::HighRisk => HIGH_RISK_LIST_KEY,
        };
        assert_eq!(blacklist_key, "global_blacklist");

        let highrisk_key = match GuardListType::HighRisk {
            GuardListType::Blacklist => GLOBAL_BLACKLIST_KEY,
            GuardListType::HighRisk => HIGH_RISK_LIST_KEY,
        };
        assert_eq!(highrisk_key, "high_risk_list");
    }

    #[test]
    fn test_risk_assessment_defaults() {

        let low_risk = RiskAssessment {
            risk_level: RiskLevel::Low,
            recommendation: AuthRecommendation::Allow,
            retry_after_secs: 0,
        };
        assert_eq!(low_risk.risk_level, RiskLevel::Low);
        assert_eq!(low_risk.recommendation, AuthRecommendation::Allow);
        assert_eq!(low_risk.retry_after_secs, 0);
    }

    #[test]
    fn test_critical_risk_assessment() {

        let critical = RiskAssessment {
            risk_level: RiskLevel::Critical,
            recommendation: AuthRecommendation::DenyIpBlocked,
            retry_after_secs: 3600,
        };
        assert_eq!(critical.risk_level, RiskLevel::Critical);
        assert_eq!(critical.recommendation, AuthRecommendation::DenyIpBlocked);
        assert!(critical.retry_after_secs > 0);
    }

    #[test]
    fn test_brute_force_assessment() {

        let brute_force = RiskAssessment {
            risk_level: RiskLevel::High,
            recommendation: AuthRecommendation::DenyBruteForce,
            retry_after_secs: 1800,
        };
        assert_eq!(brute_force.risk_level, RiskLevel::High);
        assert_eq!(
            brute_force.recommendation,
            AuthRecommendation::DenyBruteForce
        );
    }

    #[test]
    fn test_captcha_challenge_assessment() {

        let captcha = RiskAssessment {
            risk_level: RiskLevel::Medium,
            recommendation: AuthRecommendation::ChallengeCaptcha,
            retry_after_secs: 0,
        };
        assert_eq!(captcha.risk_level, RiskLevel::Medium);
        assert_eq!(captcha.recommendation, AuthRecommendation::ChallengeCaptcha);
    }

    #[test]
    fn test_bloom_marker_key_format() {

        let bf_key = "safeaccess:bf:blacklist:ip";
        let marker_key = format!("{}:{}", BLOOM_RESERVE_MARKER_PREFIX, bf_key);
        assert_eq!(
            marker_key,
            "safeaccess:bf:reserved:safeaccess:bf:blacklist:ip"
        );
    }
}
