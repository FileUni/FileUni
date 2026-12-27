use yh_fast_kv_storage_hub::api::{expire, incr};

pub struct IpLimiter {
    pub config: IpRateLimitConfig,
}

#[derive(Debug, Clone)]
pub struct IpRateLimitConfig {
    pub window_secs: u64,
    pub max_requests: u64,

    pub max_ips: u64,

    pub ip_blacklist_enabled: bool,
}
impl Default for IpRateLimitConfig {
    fn default() -> Self {
        Self {
            window_secs: 60,
            max_requests: 100,
            max_ips: 1000000,
            ip_blacklist_enabled: true,
        }
    }
}
impl Default for IpLimiter {
    fn default() -> Self {
        Self::new(IpRateLimitConfig::default())
    }
}
impl IpLimiter {
    pub fn new(config: IpRateLimitConfig) -> Self {
        Self { config }
    }

    pub async fn run(&self, ip: &str) -> Result<(), String> {

        if self.config.ip_blacklist_enabled
            && let Some(guard) = yh_safeaccess_guard::get_global_service()
        {
            let risk = guard
                .check_access_risk(yh_safeaccess_guard::SubjectType::Ip, ip)
                .await;
            match risk {
                yh_safeaccess_guard::RiskLevel::Critical => {
                    return Err(format!("IP {} is in blacklist", ip));
                }
                yh_safeaccess_guard::RiskLevel::High => {

                    yh_console_log::yhlog("warn", &format!("Access from high-risk IP: {}", ip));
                }
                _ => {}
            }
        }

        let key = format!("yh:limiter:ip:{}", ip);
        let count = incr(&key)
            .await
            .map_err(|e| format!("Rate limit cache error: {}", e))?;

        if count == 1 {
            expire(&key, self.config.window_secs)
                .await
                .map_err(|e| format!("Rate limit cache error: {}", e))?;
        }

        if count as u64 > self.config.max_requests {
            return Err(format!(
                "IP rate limit exceeded: {} requests in {} seconds",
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
    fn test_ip_rate_limit_config_default_values() {
        let cfg = IpRateLimitConfig::default();
        assert_eq!(cfg.window_secs, 60);
        assert_eq!(cfg.max_requests, 100);
        assert_eq!(cfg.max_ips, 1_000_000);
        assert!(cfg.ip_blacklist_enabled);
    }

    #[test]
    fn test_ip_limiter_new_uses_given_config() {
        let cfg = IpRateLimitConfig {
            window_secs: 30,
            max_requests: 50,
            max_ips: 1_024,
            ip_blacklist_enabled: false,
        };
        let limiter = IpLimiter::new(cfg);
        assert_eq!(limiter.config.window_secs, 30);
        assert_eq!(limiter.config.max_requests, 50);
        assert_eq!(limiter.config.max_ips, 1_024);
        assert!(!limiter.config.ip_blacklist_enabled);
    }

    #[tokio::test]
    async fn test_ip_limiter_run_returns_cache_error_without_backend() {
        let limiter = IpLimiter::new(IpRateLimitConfig {
            window_secs: 10,
            max_requests: 2,
            max_ips: 10,
            ip_blacklist_enabled: false,
        });
        let result = limiter.run("127.0.0.1").await;
        assert!(result.is_err());
        if let Err(msg) = result {
            assert!(msg.contains("Rate limit cache error"));
        }
    }
}
