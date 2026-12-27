use yh_fast_kv_storage_hub::api::{expire, incr};

pub struct ClientIdLimiter {
    pub config: ClientIdRateLimitConfig,
}

#[derive(Debug, Clone)]
pub struct ClientIdRateLimitConfig {
    pub window_secs: u64,
    pub max_requests: u64,

    pub max_cid: u64,

    pub client_id_header: String,

    pub client_id_cookie: String,

    pub client_id_blacklist_enabled: bool,
}
impl Default for ClientIdRateLimitConfig {
    fn default() -> Self {
        Self {
            window_secs: 60,
            max_requests: 150,
            max_cid: 10000000,
            client_id_header: "x-client-id".to_string(),
            client_id_cookie: "client_id".to_string(),
            client_id_blacklist_enabled: true,
        }
    }
}
impl Default for ClientIdLimiter {
    fn default() -> Self {
        Self::new(ClientIdRateLimitConfig::default())
    }
}
impl ClientIdLimiter {
    pub fn new(config: ClientIdRateLimitConfig) -> Self {
        Self { config }
    }

    pub async fn run(&self, client_id: &str) -> Result<(), String> {

        if self.config.client_id_blacklist_enabled
            && let Some(guard) = yh_safeaccess_guard::get_global_service()
        {
            let risk = guard
                .check_access_risk(yh_safeaccess_guard::SubjectType::Cid, client_id)
                .await;
            match risk {
                yh_safeaccess_guard::RiskLevel::Critical => {
                    return Err(format!("Client ID {} is in blacklist", client_id));
                }
                yh_safeaccess_guard::RiskLevel::High => {

                    yh_console_log::yhlog(
                        "warn",
                        &format!("Access from high-risk Client ID: {}", client_id),
                    );
                }
                _ => {}
            }
        }

        let key = format!("yh:limiter:cid:{}", client_id);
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
                "Client ID rate limit exceeded: {} requests in {} seconds",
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
    fn test_client_id_rate_limit_config_default_values() {
        let cfg = ClientIdRateLimitConfig::default();
        assert_eq!(cfg.window_secs, 60);
        assert_eq!(cfg.max_requests, 150);
        assert_eq!(cfg.max_cid, 10_000_000);
        assert_eq!(cfg.client_id_header, "x-client-id");
        assert_eq!(cfg.client_id_cookie, "client_id");
        assert!(cfg.client_id_blacklist_enabled);
    }

    #[test]
    fn test_client_id_limiter_new_uses_given_config() {
        let cfg = ClientIdRateLimitConfig {
            window_secs: 20,
            max_requests: 80,
            max_cid: 512,
            client_id_header: "x-cid".to_string(),
            client_id_cookie: "cid".to_string(),
            client_id_blacklist_enabled: false,
        };
        let limiter = ClientIdLimiter::new(cfg);
        assert_eq!(limiter.config.window_secs, 20);
        assert_eq!(limiter.config.max_requests, 80);
        assert_eq!(limiter.config.max_cid, 512);
        assert_eq!(limiter.config.client_id_header, "x-cid");
        assert_eq!(limiter.config.client_id_cookie, "cid");
        assert!(!limiter.config.client_id_blacklist_enabled);
    }

    #[tokio::test]
    async fn test_client_id_limiter_run_returns_cache_error_without_backend() {
        let limiter = ClientIdLimiter::new(ClientIdRateLimitConfig {
            window_secs: 10,
            max_requests: 2,
            max_cid: 10,
            client_id_header: "x-client-id".to_string(),
            client_id_cookie: "client-id".to_string(),
            client_id_blacklist_enabled: false,
        });
        let result = limiter.run("cid-1").await;
        assert!(result.is_err());
        if let Err(msg) = result {
            assert!(msg.contains("Rate limit cache error"));
        }
    }
}
