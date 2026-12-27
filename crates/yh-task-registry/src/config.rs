use once_cell::sync::{Lazy, OnceCell};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc, Clone)]
pub struct TaskJobConfig {
    #[config(
        desc_zh = "是否启用此定时任务。低性能设备建议仅启用关键任务(cache_ttl_cleanup, temp_cleanup, database_health_check)，禁用其他任务以减少CPU和IO负载",
        desc_en = "Whether to enable this scheduled task. Low-performance devices: recommend only critical tasks (cache_ttl_cleanup, temp_cleanup, database_health_check), disable others to reduce CPU and IO load",
        example = "true"
    )]
    pub enabled: Option<bool>,
    #[config(
        desc_zh = "定义任务执行时间的Cron表达式，格式：秒 分 时 日 月 星期。低性能设备建议降低频率，如每小时(0 0 * * * *)或每30分钟(0 */30 * * * *)",
        desc_en = "Cron expression defining task execution time, format: second minute hour day month weekday. Low-performance devices: recommend lower frequency, e.g. hourly (0 0 * * * *) or every 30 min (0 */30 * * * *)",
        example = "0 */5 * * * *"
    )]
    pub cron_expression: Option<Arc<str>>,
}

impl TaskJobConfig {
    pub fn is_enabled(&self) -> bool {
        yh_config_infra::config_require_copy!(self.enabled, "task_registry", "job.enabled")
    }
    pub fn get_cron_expression(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.cron_expression,
            "task_registry",
            "job.cron_expression"
        )
    }
    pub fn validate_cron_expression(&self, errors: &mut Vec<String>, field_name: &str) {
        if let Some(ref cron) = self.cron_expression {
            let fields: Vec<&str> = cron.split_whitespace().collect();
            if fields.len() != 6 {
                errors.push(format!("[task_registry.{}] cron_expression must have 6 fields (sec min hour day month weekday), got {}: '{}'", field_name, fields.len(), cron));
            }
        }
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc, Clone)]
pub struct BloomFilterWarmupTuningConfig {
    #[config(
        desc_zh = "布隆过滤器预留容量。低性能设备建议使用较小值（如 200000）以降低内存占用",
        desc_en = "Bloom filter reserve capacity. Low-performance devices: use smaller value (e.g. 200000) to reduce memory usage",
        example = "1000000"
    )]
    pub reserve_capacity: Option<u32>,
    #[config(
        desc_zh = "单次预热最多扫描用户数。用于限制每轮任务的数据库和CPU开销",
        desc_en = "Maximum users scanned per warmup run. Limits per-run database and CPU overhead",
        example = "50000"
    )]
    pub max_users_per_run: Option<u64>,
    #[config(
        desc_zh = "每处理多少用户主动让出一次调度。低性能设备建议 20-100",
        desc_en = "Yield scheduler every N processed users. Low-performance devices: recommend 20-100",
        example = "100"
    )]
    pub yield_every_users: Option<u32>,
    #[config(
        desc_zh = "每次让出调度后的休眠毫秒数。用于降低持续CPU占用，低性能设备建议 1-10",
        desc_en = "Sleep milliseconds after each yield. Reduces sustained CPU usage, low-performance devices: recommend 1-10",
        example = "2"
    )]
    pub sleep_ms_per_yield: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc, Clone)]
pub struct SequentialTaskLoopTuningConfig {
    #[config(
        desc_zh = "单次任务最多处理用户数，防止低性能设备长时间高负载",
        desc_en = "Maximum users processed per run to avoid long high-load periods on low-performance devices",
        example = "2000"
    )]
    pub max_users_per_run: Option<u64>,
    #[config(
        desc_zh = "每处理多少用户主动让出调度一次",
        desc_en = "Yield scheduler every N processed users",
        example = "50"
    )]
    pub yield_every_users: Option<u32>,
    #[config(
        desc_zh = "每个用户处理后的休眠毫秒数，降低持续CPU与IO占用",
        desc_en = "Sleep milliseconds after each user to reduce sustained CPU and IO usage",
        example = "10"
    )]
    pub sleep_ms_per_user: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SequentialTaskLoopTuning {
    pub max_users_per_run: u64,
    pub yield_every_users: u32,
    pub sleep_ms_per_user: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BloomFilterWarmupTuning {
    pub reserve_capacity: u32,
    pub max_users_per_run: u64,
    pub yield_every_users: u32,
    pub sleep_ms_per_yield: u64,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc, Clone)]
pub struct TaskRegistryConfig {
    #[config(desc_zh = "缓存TTL清理任务", desc_en = "Cache TTL cleanup task")]
    pub cache_ttl_cleanup: TaskJobConfig,
    #[config(desc_zh = "进程超时检查任务", desc_en = "Process timeout check task")]
    pub process_timeout_check: TaskJobConfig,
    #[config(desc_zh = "临时文件清理任务", desc_en = "Temporary file cleanup task")]
    pub temp_cleanup: TaskJobConfig,
    #[config(desc_zh = "配额校准任务", desc_en = "Quota calibration task")]
    pub quota_calibration: TaskJobConfig,
    #[config(desc_zh = "文件索引同步任务", desc_en = "File index sync task")]
    pub file_index_sync: TaskJobConfig,
    #[config(
        desc_zh = "中断任务检查器任务",
        desc_en = "Interrupted task checker task"
    )]
    pub interrupted_task_checker: TaskJobConfig,
    #[config(desc_zh = "审计日志清理任务", desc_en = "Audit log pruning task")]
    pub audit_log_pruning: TaskJobConfig,
    #[config(desc_zh = "S3分片上传清理任务", desc_en = "S3 multipart cleanup task")]
    pub s3_multipart_cleanup: TaskJobConfig,
    #[config(desc_zh = "数据库健康检查任务", desc_en = "Database health check task")]
    pub database_health_check: TaskJobConfig,
    #[config(desc_zh = "分享链接清理任务", desc_en = "Share link cleanup task")]
    pub share_cleanup: TaskJobConfig,
    #[config(desc_zh = "布隆过滤器预热任务", desc_en = "Bloom filter warmup task")]
    pub bloom_filter_warmup: TaskJobConfig,
    #[config(desc_zh = "布隆过滤器预热调优", desc_en = "Bloom filter warmup tuning")]
    pub bloom_filter_warmup_tuning: BloomFilterWarmupTuningConfig,
    #[config(desc_zh = "配额校准调优", desc_en = "Quota calibration tuning")]
    pub quota_calibration_tuning: SequentialTaskLoopTuningConfig,
    #[config(desc_zh = "文件索引同步调优", desc_en = "File index sync tuning")]
    pub file_index_sync_tuning: SequentialTaskLoopTuningConfig,
    #[config(
        desc_zh = "域名自动化-DDNS 检查任务",
        desc_en = "Domain automation DDNS check task"
    )]
    #[serde(alias = "ddns_sync_check")]
    pub domain_ddns_sync_check: TaskJobConfig,
    #[config(
        desc_zh = "域名自动化-ACME 续签检查任务",
        desc_en = "Domain automation ACME renewal check task"
    )]
    #[serde(alias = "acme_renewal_check")]
    pub domain_acme_renewal_check: TaskJobConfig,
    #[config(desc_zh = "回收站自动清理任务", desc_en = "Trash auto-cleanup task")]
    pub trash_cleanup: TaskJobConfig,
    #[config(
        desc_zh = "通知自动清理任务",
        desc_en = "Notification auto-cleanup task"
    )]
    pub notification_cleanup: TaskJobConfig,
    #[config(desc_zh = "任务记录清理任务", desc_en = "Task records cleanup task")]
    pub task_cleanup: TaskJobConfig,
    #[config(desc_zh = "系统自动备份任务", desc_en = "System automatic backup task")]
    pub system_backup: TaskJobConfig,
    #[config(
        desc_zh = "任务记录保留天数",
        desc_en = "Number of days to retain task records",
        example = "30"
    )]
    pub task_retention_days: Option<u32>,
}

impl TaskRegistryConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        let jobs = [
            (&self.cache_ttl_cleanup, "cache_ttl_cleanup"),
            (&self.process_timeout_check, "process_timeout_check"),
            (&self.temp_cleanup, "temp_cleanup"),
            (&self.quota_calibration, "quota_calibration"),
            (&self.file_index_sync, "file_index_sync"),
            (&self.interrupted_task_checker, "interrupted_task_checker"),
            (&self.audit_log_pruning, "audit_log_pruning"),
            (&self.s3_multipart_cleanup, "s3_multipart_cleanup"),
            (&self.database_health_check, "database_health_check"),
            (&self.share_cleanup, "share_cleanup"),
            (&self.bloom_filter_warmup, "bloom_filter_warmup"),
            (&self.domain_ddns_sync_check, "domain_ddns_sync_check"),
            (&self.domain_acme_renewal_check, "domain_acme_renewal_check"),
            (&self.trash_cleanup, "trash_cleanup"),
            (&self.notification_cleanup, "notification_cleanup"),
            (&self.task_cleanup, "task_cleanup"),
            (&self.system_backup, "system_backup"),
        ];
        for (job, name) in jobs {
            if job.enabled.is_none() {
                errors.push(format!("[{}] {}.enabled is required", s, name));
            }
            yh_config_infra::config_collect_not_empty!(
                job.cron_expression,
                s,
                format!("{}.cron_expression", name),
                errors
            );
            job.validate_cron_expression(errors, name);
        }

        if self.bloom_filter_warmup_tuning.reserve_capacity.is_none() {
            errors.push(format!(
                "[{}] bloom_filter_warmup_tuning.reserve_capacity is required",
                s
            ));
        }
        if self.bloom_filter_warmup_tuning.max_users_per_run.is_none() {
            errors.push(format!(
                "[{}] bloom_filter_warmup_tuning.max_users_per_run is required",
                s
            ));
        }
        if self.bloom_filter_warmup_tuning.yield_every_users.is_none() {
            errors.push(format!(
                "[{}] bloom_filter_warmup_tuning.yield_every_users is required",
                s
            ));
        }
        if self.bloom_filter_warmup_tuning.sleep_ms_per_yield.is_none() {
            errors.push(format!(
                "[{}] bloom_filter_warmup_tuning.sleep_ms_per_yield is required",
                s
            ));
        }

        for (name, tuning) in [
            ("quota_calibration_tuning", &self.quota_calibration_tuning),
            ("file_index_sync_tuning", &self.file_index_sync_tuning),
        ] {
            if tuning.max_users_per_run.is_none() {
                errors.push(format!("[{}] {}.max_users_per_run is required", s, name));
            }
            if tuning.yield_every_users.is_none() {
                errors.push(format!("[{}] {}.yield_every_users is required", s, name));
            }
            if tuning.sleep_ms_per_user.is_none() {
                errors.push(format!("[{}] {}.sleep_ms_per_user is required", s, name));
            }
        }

        if self.task_retention_days.is_none() {
            errors.push(format!("[{}] task_retention_days is required", s));
        }
    }
    pub fn get_task_retention_days(&self) -> u32 {
        yh_config_infra::config_require_copy!(
            self.task_retention_days,
            "task_registry",
            "task_retention_days"
        )
    }

    pub fn get_bloom_filter_warmup_tuning(&self) -> BloomFilterWarmupTuning {
        BloomFilterWarmupTuning {
            reserve_capacity: yh_config_infra::config_require_copy!(
                self.bloom_filter_warmup_tuning.reserve_capacity,
                "task_registry",
                "bloom_filter_warmup_tuning.reserve_capacity"
            ),
            max_users_per_run: yh_config_infra::config_require_copy!(
                self.bloom_filter_warmup_tuning.max_users_per_run,
                "task_registry",
                "bloom_filter_warmup_tuning.max_users_per_run"
            ),
            yield_every_users: yh_config_infra::config_require_copy!(
                self.bloom_filter_warmup_tuning.yield_every_users,
                "task_registry",
                "bloom_filter_warmup_tuning.yield_every_users"
            ),
            sleep_ms_per_yield: yh_config_infra::config_require_copy!(
                self.bloom_filter_warmup_tuning.sleep_ms_per_yield,
                "task_registry",
                "bloom_filter_warmup_tuning.sleep_ms_per_yield"
            ),
        }
    }

    pub fn get_quota_calibration_tuning(&self) -> SequentialTaskLoopTuning {
        SequentialTaskLoopTuning {
            max_users_per_run: yh_config_infra::config_require_copy!(
                self.quota_calibration_tuning.max_users_per_run,
                "task_registry",
                "quota_calibration_tuning.max_users_per_run"
            ),
            yield_every_users: yh_config_infra::config_require_copy!(
                self.quota_calibration_tuning.yield_every_users,
                "task_registry",
                "quota_calibration_tuning.yield_every_users"
            ),
            sleep_ms_per_user: yh_config_infra::config_require_copy!(
                self.quota_calibration_tuning.sleep_ms_per_user,
                "task_registry",
                "quota_calibration_tuning.sleep_ms_per_user"
            ),
        }
    }

    pub fn get_file_index_sync_tuning(&self) -> SequentialTaskLoopTuning {
        SequentialTaskLoopTuning {
            max_users_per_run: yh_config_infra::config_require_copy!(
                self.file_index_sync_tuning.max_users_per_run,
                "task_registry",
                "file_index_sync_tuning.max_users_per_run"
            ),
            yield_every_users: yh_config_infra::config_require_copy!(
                self.file_index_sync_tuning.yield_every_users,
                "task_registry",
                "file_index_sync_tuning.yield_every_users"
            ),
            sleep_ms_per_user: yh_config_infra::config_require_copy!(
                self.file_index_sync_tuning.sleep_ms_per_user,
                "task_registry",
                "file_index_sync_tuning.sleep_ms_per_user"
            ),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct TaskRegistryAppConfig {
    #[config(
        desc_zh = "任务调度与注册中心配置",
        desc_en = "Task scheduling and registry configuration"
    )]
    pub task_registry: TaskRegistryConfig,
}

impl ConfigApp for TaskRegistryAppConfig {
    fn get_section_name() -> &'static str {
        "task_registry"
    }
}

impl TaskRegistryAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.task_registry
            .validate(Self::get_section_name(), errors);
    }
}

pub struct TaskRegistryConfigManager {
    pub inner: BaseConfigManager<TaskRegistryAppConfig>,
}

impl TaskRegistryConfigManager {
    pub async fn new(config_path: &str) -> anyhow::Result<Self> {
        let inner = BaseConfigManager::new(config_path)
            .await
            .map_err(|e| anyhow::anyhow!("{:?}", e))?;
        Ok(Self { inner })
    }
    pub fn get_config_arc(&self) -> Arc<RwLock<Arc<TaskRegistryAppConfig>>> {
        self.inner.get_config_arc()
    }
    pub async fn get_config(&self) -> Arc<TaskRegistryConfig> {
        self.inner
            .with_config(|cfg| Arc::new(cfg.task_registry.to_owned()))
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

pub static TASK_REGISTRY_CONFIG_MANAGER: OnceCell<Arc<TaskRegistryConfigManager>> = OnceCell::new();

pub async fn init_task_registry_config(
    config_path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    if TASK_REGISTRY_CONFIG_MANAGER.get().is_some() {
        return Ok(());
    }
    let manager = TaskRegistryConfigManager::new(config_path).await?;
    let manager_arc = Arc::new(manager);
    let core_config = manager_arc.get_config().await;
    {
        let mut w = TASK_REGISTRY_CONFIG.write().await;
        *w = Some(core_config);
    }
    let _ = TASK_REGISTRY_CONFIG_MANAGER.set(manager_arc);
    Ok(())
}

pub fn get_task_registry_config_manager() -> Option<Arc<TaskRegistryConfigManager>> {
    TASK_REGISTRY_CONFIG_MANAGER.get().map(Arc::clone)
}

static TASK_REGISTRY_CONFIG: Lazy<RwLock<Option<Arc<TaskRegistryConfig>>>> =
    Lazy::new(|| RwLock::new(None));

pub async fn get_task_registry_config() -> Arc<TaskRegistryConfig> {
    let guard = TASK_REGISTRY_CONFIG.read().await;
    Arc::clone(yh_config_infra::config_require_manager!(
        guard.as_ref(),
        "task_registry"
    ))
}

pub async fn update_task_registry_config(new_config: TaskRegistryConfig) -> Result<(), String> {
    {
        let mut w = TASK_REGISTRY_CONFIG.write().await;
        *w = Some(Arc::new(new_config));
    }
    if let Some(manager) = crate::background_task_manager::get_global_task_manager() {
        match tokio::time::timeout(Duration::from_secs(20), manager.reload_scheduled_jobs()).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                yh_console_log::yhlog("error", &format!("Failed to reload scheduled jobs: {}", e));
            }
            Err(_) => {
                yh_console_log::yhlog("error", "Reload scheduled jobs timed out");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_task_job_config() -> TaskJobConfig {
        TaskJobConfig {
            enabled: Some(true),
            cron_expression: Some("0 */5 * * * *".into()),
        }
    }

    fn valid_task_registry_config() -> TaskRegistryConfig {
        TaskRegistryConfig {
            cache_ttl_cleanup: valid_task_job_config(),
            process_timeout_check: valid_task_job_config(),
            temp_cleanup: valid_task_job_config(),
            quota_calibration: valid_task_job_config(),
            file_index_sync: valid_task_job_config(),
            interrupted_task_checker: valid_task_job_config(),
            audit_log_pruning: valid_task_job_config(),
            s3_multipart_cleanup: valid_task_job_config(),
            database_health_check: valid_task_job_config(),
            share_cleanup: valid_task_job_config(),
            bloom_filter_warmup: valid_task_job_config(),
            bloom_filter_warmup_tuning: BloomFilterWarmupTuningConfig {
                reserve_capacity: Some(1_000_000),
                max_users_per_run: Some(100_000),
                yield_every_users: Some(100),
                sleep_ms_per_yield: Some(1),
            },
            quota_calibration_tuning: SequentialTaskLoopTuningConfig {
                max_users_per_run: Some(5_000),
                yield_every_users: Some(50),
                sleep_ms_per_user: Some(10),
            },
            file_index_sync_tuning: SequentialTaskLoopTuningConfig {
                max_users_per_run: Some(2_000),
                yield_every_users: Some(20),
                sleep_ms_per_user: Some(50),
            },
            domain_ddns_sync_check: valid_task_job_config(),
            domain_acme_renewal_check: valid_task_job_config(),
            trash_cleanup: valid_task_job_config(),
            notification_cleanup: valid_task_job_config(),
            task_cleanup: valid_task_job_config(),
            system_backup: valid_task_job_config(),
            task_retention_days: Some(30),
        }
    }

    #[test]
    fn test_task_job_config_is_enabled() {
        let config = TaskJobConfig {
            enabled: Some(true),
            cron_expression: Some("0 */5 * * * *".into()),
        };
        assert!(config.is_enabled());

        let disabled = TaskJobConfig {
            enabled: Some(false),
            cron_expression: Some("0 */5 * * * *".into()),
        };
        assert!(!disabled.is_enabled());
    }

    #[test]
    fn test_task_job_config_get_cron_expression() {
        let config = TaskJobConfig {
            enabled: Some(true),
            cron_expression: Some("0 0 * * * *".into()),
        };
        assert_eq!(config.get_cron_expression(), "0 0 * * * *");
    }

    #[test]
    fn test_task_registry_app_config_validate_valid() -> Result<(), String> {
        let config = TaskRegistryAppConfig {
            task_registry: valid_task_registry_config(),
        };
        let mut errors = Vec::new();
        config.validate(&mut errors);
        if !errors.is_empty() {
            return Err(format!("Valid config should have no errors: {:?}", errors));
        }
        Ok(())
    }
}
