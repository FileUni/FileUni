use once_cell::sync::OnceCell;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct JournalLogConfig {
    #[config(
        desc_zh = "审计日志保留天数，超出此天数的日志将被自动清理",
        desc_en = "Audit log retention days, logs beyond this number of days will be automatically cleaned",
        example = "30"
    )]
    pub log_retention_days: Option<u32>,
    #[config(
        desc_zh = "批量写入大小",
        desc_en = "Batch insert size",
        example = "100"
    )]
    pub batch_size: Option<u32>,
    #[config(
        desc_zh = "低内存档位时的批量写入大小",
        desc_en = "Batch insert size for low_memory hardware profile",
        example = "20"
    )]
    pub batch_size_low_memory: Option<u32>,
    #[config(
        desc_zh = "高吞吐档位时的批量写入大小",
        desc_en = "Batch insert size for throughput hardware profile",
        example = "500"
    )]
    pub batch_size_throughput: Option<u32>,
    #[config(
        desc_zh = "批量写入刷新间隔（毫秒）",
        desc_en = "Batch insert flush interval (ms)",
        example = "1000"
    )]
    pub flush_interval_ms: Option<u64>,
    #[config(
        desc_zh = "日志写入队列容量倍率（最终容量=batch_size*queue_capacity_multiplier）",
        desc_en = "Journal queue capacity multiplier (final capacity = batch_size * queue_capacity_multiplier)",
        example = "2"
    )]
    pub queue_capacity_multiplier: Option<u32>,
}

impl JournalLogConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_gt_zero!(
            self.log_retention_days,
            s,
            "log_retention_days",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(self.batch_size, s, "batch_size", errors);
        yh_config_infra::config_collect_gt_zero!(
            self.batch_size_low_memory,
            s,
            "batch_size_low_memory",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.batch_size_throughput,
            s,
            "batch_size_throughput",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.flush_interval_ms,
            s,
            "flush_interval_ms",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.queue_capacity_multiplier,
            s,
            "queue_capacity_multiplier",
            errors
        );
    }
    pub fn get_log_retention_days(&self) -> u32 {
        *yh_config_infra::config_require!(
            self.log_retention_days,
            "journal_log",
            "log_retention_days"
        )
    }
    pub fn get_batch_size(&self) -> usize {
        match yh_config_infra::utils::current_hardware_profile() {
            "low_memory" => *yh_config_infra::config_require!(
                self.batch_size_low_memory,
                "journal_log",
                "batch_size_low_memory"
            ) as usize,
            "throughput" => *yh_config_infra::config_require!(
                self.batch_size_throughput,
                "journal_log",
                "batch_size_throughput"
            ) as usize,
            _ => *yh_config_infra::config_require!(self.batch_size, "journal_log", "batch_size")
                as usize,
        }
    }
    pub fn get_flush_interval_ms(&self) -> u64 {
        *yh_config_infra::config_require!(
            self.flush_interval_ms,
            "journal_log",
            "flush_interval_ms"
        )
    }
    pub fn get_batch_size_low_memory(&self) -> u32 {
        *yh_config_infra::config_require!(
            self.batch_size_low_memory,
            "journal_log",
            "batch_size_low_memory"
        )
    }
    pub fn get_batch_size_throughput(&self) -> u32 {
        *yh_config_infra::config_require!(
            self.batch_size_throughput,
            "journal_log",
            "batch_size_throughput"
        )
    }
    pub fn get_queue_capacity_multiplier(&self) -> usize {
        *yh_config_infra::config_require!(
            self.queue_capacity_multiplier,
            "journal_log",
            "queue_capacity_multiplier"
        ) as usize
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct JournalLogAppConfig {
    #[config(
        desc_zh = "审计日志与活动追踪配置",
        desc_en = "Audit log and activity tracking configuration"
    )]
    pub journal_log: JournalLogConfig,
}

impl ConfigApp for JournalLogAppConfig {
    fn get_section_name() -> &'static str {
        "journal_log"
    }
}

impl JournalLogAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.journal_log.validate(Self::get_section_name(), errors);
    }
}

pub struct JournalLogConfigManager {
    pub inner: BaseConfigManager<JournalLogAppConfig>,
}

impl JournalLogConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(Self { inner })
    }
    pub fn get_config_arc(&self) -> Arc<RwLock<Arc<JournalLogAppConfig>>> {
        self.inner.get_config_arc()
    }
    pub async fn get_log_retention_days(&self) -> u32 {
        self.inner
            .get_field(|cfg| cfg.journal_log.get_log_retention_days())
            .await
    }
    pub async fn get_batch_size(&self) -> usize {
        self.inner
            .get_field(|cfg| cfg.journal_log.get_batch_size())
            .await
    }
    pub async fn get_flush_interval_ms(&self) -> u64 {
        self.inner
            .get_field(|cfg| cfg.journal_log.get_flush_interval_ms())
            .await
    }
    pub async fn get_batch_size_low_memory(&self) -> u32 {
        self.inner
            .get_field(|cfg| cfg.journal_log.get_batch_size_low_memory())
            .await
    }
    pub async fn get_batch_size_throughput(&self) -> u32 {
        self.inner
            .get_field(|cfg| cfg.journal_log.get_batch_size_throughput())
            .await
    }
    pub async fn get_queue_capacity_multiplier(&self) -> usize {
        self.inner
            .get_field(|cfg| cfg.journal_log.get_queue_capacity_multiplier())
            .await
    }

    pub async fn validate(&self) -> Result<(), String> {
        self.inner
            .with_config(|config| {
                let mut errors = Vec::new();
                config.validate(&mut errors);
                if errors.is_empty() {
                    Ok(())
                } else {
                    Err(errors.join(", "))
                }
            })
            .await
    }
}

pub static JOURNAL_LOG_CONFIG_MANAGER: OnceCell<Arc<JournalLogConfigManager>> = OnceCell::new();
pub async fn init_journal_log_config(config_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let manager = Arc::new(JournalLogConfigManager::new(config_path).await?);
    manager.validate().await.map_err(std::io::Error::other)?;
    if JOURNAL_LOG_CONFIG_MANAGER.get().is_some() {
        return Ok(());
    }
    let _ = JOURNAL_LOG_CONFIG_MANAGER.set(manager);
    Ok(())
}

pub fn get_journal_log_config_manager() -> Option<&'static Arc<JournalLogConfigManager>> {
    JOURNAL_LOG_CONFIG_MANAGER.get()
}

pub async fn get_config() -> Arc<JournalLogConfig> {
    let manager =
        yh_config_infra::config_require_manager!(get_journal_log_config_manager(), "journal_log");
    Arc::new(JournalLogConfig {
        log_retention_days: Some(manager.get_log_retention_days().await),
        batch_size: Some(manager.get_batch_size().await as u32),
        batch_size_low_memory: Some(manager.get_batch_size_low_memory().await),
        batch_size_throughput: Some(manager.get_batch_size_throughput().await),
        flush_interval_ms: Some(manager.get_flush_interval_ms().await),
        queue_capacity_multiplier: Some(manager.get_queue_capacity_multiplier().await as u32),
    })
}

pub async fn update_config(new_config: JournalLogConfig) -> Result<(), String> {
    let manager = get_journal_log_config_manager()
        .ok_or_else(|| "journal_log config manager is not initialized".to_string())?;
    {
        let arc = manager.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(JournalLogAppConfig {
            journal_log: new_config,
        });
    }
    manager.validate().await
}
