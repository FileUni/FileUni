use once_cell::sync::OnceCell;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct InternalNotifyConfig {
    #[config(
        desc_zh = "未读通知计数缓存过期时间（秒）",
        desc_en = "Expiration time for unread notification count cache (seconds)",
        example = "3600"
    )]
    pub unread_count_cache_ttl: Option<u64>,
    #[config(
        desc_zh = "通知自动清理周期（天），超过此时间的通知将被物理删除（若实现了自动清理）",
        desc_en = "Notification auto-cleanup period (days), notifications older than this will be physically deleted (if implemented)",
        example = "90"
    )]
    pub retention_days: Option<u64>,
}

impl InternalNotifyConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_gt_zero!(
            self.unread_count_cache_ttl,
            s,
            "unread_count_cache_ttl",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(self.retention_days, s, "retention_days", errors);
        yh_config_infra::config_collect_range!(
            self.unread_count_cache_ttl,
            s,
            "unread_count_cache_ttl",
            30,
            86400,
            errors
        );
        yh_config_infra::config_collect_range!(
            self.retention_days,
            s,
            "retention_days",
            1,
            3650,
            errors
        );
    }
    pub fn get_unread_count_cache_ttl(&self) -> u64 {
        yh_config_infra::config_require_copy!(
            self.unread_count_cache_ttl,
            "internal_notify",
            "unread_count_cache_ttl"
        )
    }
    pub fn get_retention_days(&self) -> u64 {
        yh_config_infra::config_require_copy!(
            self.retention_days,
            "internal_notify",
            "retention_days"
        )
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct NotifyAppConfig {
    #[config(
        desc_zh = "内部通知服务配置",
        desc_en = "Internal notification service configuration"
    )]
    pub internal_notify: InternalNotifyConfig,
}

impl ConfigApp for NotifyAppConfig {
    fn get_section_name() -> &'static str {
        "internal_notify"
    }
}

impl NotifyAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.internal_notify
            .validate(Self::get_section_name(), errors);
    }
}

pub struct NotifyConfigManager {
    pub inner: BaseConfigManager<NotifyAppConfig>,
}

impl NotifyConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(NotifyConfigManager { inner })
    }
    pub fn get_config_arc(&self) -> Arc<RwLock<Arc<NotifyAppConfig>>> {
        self.inner.get_config_arc()
    }
    pub async fn get_unread_count_cache_ttl(&self) -> u64 {
        self.inner
            .get_field(|cfg| cfg.internal_notify.get_unread_count_cache_ttl())
            .await
    }
    pub async fn get_retention_days(&self) -> u64 {
        self.inner
            .get_field(|cfg| cfg.internal_notify.get_retention_days())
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

pub static NOTIFY_CONFIG_MANAGER: OnceCell<Arc<NotifyConfigManager>> = OnceCell::new();

pub async fn init_notify_config(config_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    if NOTIFY_CONFIG_MANAGER.get().is_some() {
        return Ok(());
    }
    let manager = NotifyConfigManager::new(config_path).await?;
    let _ = NOTIFY_CONFIG_MANAGER.set(Arc::new(manager));
    Ok(())
}

pub fn get_notify_config_manager() -> Option<Arc<NotifyConfigManager>> {
    NOTIFY_CONFIG_MANAGER.get().cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_accepts_positive_values() {
        let cfg = NotifyAppConfig {
            internal_notify: InternalNotifyConfig {
                unread_count_cache_ttl: Some(3600),
                retention_days: Some(90),
            },
        };
        let mut errors = Vec::new();
        cfg.validate(&mut errors);
        assert!(errors.is_empty());
    }

    #[test]
    fn validate_rejects_zero_values() {
        let cfg = NotifyAppConfig {
            internal_notify: InternalNotifyConfig {
                unread_count_cache_ttl: Some(0),
                retention_days: Some(0),
            },
        };
        let mut errors = Vec::new();
        cfg.validate(&mut errors);
        assert!(!errors.is_empty());
        let merged = errors.join("|");
        assert!(merged.contains("unread_count_cache_ttl"));
        assert!(merged.contains("retention_days"));
    }

    #[test]
    fn validate_rejects_out_of_range_values() {
        let cfg = NotifyAppConfig {
            internal_notify: InternalNotifyConfig {
                unread_count_cache_ttl: Some(5),
                retention_days: Some(5000),
            },
        };
        let mut errors = Vec::new();
        cfg.validate(&mut errors);
        assert!(!errors.is_empty());
        let merged = errors.join("|");
        assert!(merged.contains("unread_count_cache_ttl"));
        assert!(merged.contains("retention_days"));
    }
}
