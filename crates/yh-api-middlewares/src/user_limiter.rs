use yh_fast_kv_storage_hub::api::{bf_add, bf_exists, bf_reserve, incr_ex, set_json_nx};
const USER_ID_SEEN_BLOOM_KEY: &str = "yh:limiter:uid:seen_bf";
const USER_ID_SEEN_BLOOM_RESERVED_KEY: &str = "yh:limiter:uid:seen_bf:reserved";
const USER_ID_SEEN_COUNTER_KEY: &str = "yh:limiter:uid:seen_count";

pub struct UserLimiter {
    pub config: UserIdRateLimitConfig,
}

#[derive(Debug, Clone)]
pub struct UserIdRateLimitConfig {

    pub window_secs: u64,

    pub max_requests: u64,

    pub max_userid: u64,

    pub user_id_blacklist_enabled: bool,
}
impl Default for UserIdRateLimitConfig {
    fn default() -> Self {
        Self {
            window_secs: 60,
            max_requests: 200,
            max_userid: 10000000,
            user_id_blacklist_enabled: true,
        }
    }
}
impl Default for UserLimiter {
    fn default() -> Self {
        Self::new(UserIdRateLimitConfig::default())
    }
}
impl UserLimiter {

    pub fn new(config: UserIdRateLimitConfig) -> Self {
        Self { config }
    }

    pub async fn run(&self, user_id: &str) -> Result<(), String> {
        let normalized_user_id = user_id.trim();
        if normalized_user_id.is_empty() {
            return Err("User ID cannot be empty".to_string());
        }

        if self.config.user_id_blacklist_enabled
            && let Some(guard) = yh_safeaccess_guard::get_global_service()
        {
            let risk = guard
                .check_access_risk(yh_safeaccess_guard::SubjectType::Uid, normalized_user_id)
                .await;
            match risk {
                yh_safeaccess_guard::RiskLevel::Critical => {
                    return Err(format!("User ID {} is in blacklist", normalized_user_id));
                }
                yh_safeaccess_guard::RiskLevel::High => {
                    yh_console_log::yhlog(
                        "warn",
                        &format!("Access from high-risk User ID: {}", normalized_user_id),
                    );
                }
                _ => {}
            }
        }

        if self.config.max_userid > 0 {
            let reserved = set_json_nx(USER_ID_SEEN_BLOOM_RESERVED_KEY, &true, None)
                .await
                .map_err(|e| format!("Rate limit cache error: {}", e))?;
            if reserved {
                let capacity = if self.config.max_userid > u32::MAX as u64 {
                    u32::MAX
                } else {
                    self.config.max_userid as u32
                };
                bf_reserve(USER_ID_SEEN_BLOOM_KEY, 0.01, capacity)
                    .await
                    .map_err(|e| format!("Rate limit cache error: {}", e))?;
            }
            let seen = bf_exists(USER_ID_SEEN_BLOOM_KEY, normalized_user_id)
                .await
                .map_err(|e| format!("Rate limit cache error: {}", e))?;
            if !seen {
                let _ = bf_add(USER_ID_SEEN_BLOOM_KEY, normalized_user_id)
                    .await
                    .map_err(|e| format!("Rate limit cache error: {}", e))?;
                let unique_count = incr_ex(USER_ID_SEEN_COUNTER_KEY, self.config.window_secs)
                    .await
                    .map_err(|e| format!("Rate limit cache error: {}", e))?;
                if unique_count as u64 > self.config.max_userid {
                    return Err(format!(
                        "Too many distinct User IDs observed: {} in {} seconds",
                        unique_count, self.config.window_secs
                    ));
                }
            }
        }

        let key = format!("yh:limiter:uid:{}", normalized_user_id);
        let count = incr_ex(&key, self.config.window_secs)
            .await
            .map_err(|e| format!("Rate limit cache error: {}", e))?;
        if count as u64 > self.config.max_requests {
            return Err(format!(
                "User ID rate limit exceeded: {} requests in {} seconds",
                count, self.config.window_secs
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_user_id_rate_limit_config_default_values() {
        let cfg = UserIdRateLimitConfig::default();
        assert_eq!(cfg.window_secs, 60);
        assert_eq!(cfg.max_requests, 200);
        assert_eq!(cfg.max_userid, 10_000_000);
        assert!(cfg.user_id_blacklist_enabled);
    }

    #[test]
    fn test_user_limiter_new_uses_given_config() {
        let cfg = UserIdRateLimitConfig {
            window_secs: 15,
            max_requests: 42,
            max_userid: 256,
            user_id_blacklist_enabled: false,
        };
        let limiter = UserLimiter::new(cfg);
        assert_eq!(limiter.config.window_secs, 15);
        assert_eq!(limiter.config.max_requests, 42);
        assert_eq!(limiter.config.max_userid, 256);
        assert!(!limiter.config.user_id_blacklist_enabled);
    }

    #[tokio::test]
    async fn test_user_limiter_rejects_empty_user_id() {
        let limiter = UserLimiter::new(UserIdRateLimitConfig {
            window_secs: 10,
            max_requests: 2,
            max_userid: 0,
            user_id_blacklist_enabled: false,
        });
        let result = limiter.run("   ").await;
        assert!(result.is_err());
        if let Err(msg) = result {
            assert_eq!(msg, "User ID cannot be empty");
        }
    }

    #[tokio::test]
    async fn test_user_limiter_run_returns_cache_error_without_backend() {
        let limiter = UserLimiter::new(UserIdRateLimitConfig {
            window_secs: 10,
            max_requests: 2,
            max_userid: 0,
            user_id_blacklist_enabled: false,
        });
        let result = limiter.run("user-1").await;
        assert!(result.is_err());
        if let Err(msg) = result {
            assert!(msg.contains("Rate limit cache error"));
        }
    }
}
