use serde::{Deserialize, Serialize};
use std::sync::Arc;
use yh_config_infra::traits::{ConfigDocTrait, ConfigMetadata};
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HardwareProfile {
    LowMemory,
    Balanced,
    Throughput,
}

fn require_allocator_profile() -> HardwareProfile {
    match yh_config_infra::utils::current_hardware_profile() {
        "low_memory" => HardwareProfile::LowMemory,
        "throughput" => HardwareProfile::Throughput,
        _ => HardwareProfile::Balanced,
    }
}

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum KvType {
    #[default]
    DashMap,
    KeyDB,
    Redis,
    Valkey,
    Database,
}
impl ConfigDocTrait for KvType {
    fn get_config_metadata() -> Vec<ConfigMetadata> {
        vec![]
    }
}
impl std::str::FromStr for KvType {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "dashmap" => Ok(KvType::DashMap),
            "keydb" => Ok(KvType::KeyDB),
            "redis" => Ok(KvType::Redis),
            "valkey" => Ok(KvType::Valkey),
            "database" | "db" | "sql" => Ok(KvType::Database),
            other => Err(format!(
                "Unsupported kv type: {}, supported types: dashmap, keydb, redis, valkey, database",
                other
            )),
        }
    }
}
impl std::fmt::Display for KvType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DashMap => write!(f, "DashMap"),
            Self::KeyDB => write!(f, "KeyDB"),
            Self::Redis => write!(f, "Redis"),
            Self::Valkey => write!(f, "Valkey"),
            Self::Database => write!(f, "Database"),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc, Default)]
pub struct FastKvConfig {
    #[config(
        desc_zh = "缓存后端类型，可选项: dashmap|keydb|redis|valkey|database|db|sql，开发环境默认valkey，生产环境推荐redis/valkey。低性能设备(≤128MB)推荐使用database/sql模式，避免内存占用；dashmap仅适合单机测试",
        desc_en = "Cache backend type, options: dashmap|keydb|redis|valkey|database|db|sql, default valkey for dev, recommend redis/valkey for production. Low-performance devices(≤128MB): recommend database/sql mode to avoid memory usage; dashmap only for single-machine testing",
        example = "dashmap"
    )]
    pub kv_type: Option<KvType>,
    #[config(
        desc_zh = "Redis/Valkey/KeyDB连接URL，格式: redis://[:密码@]主机:端口/数据库 或 redis://[:密码@]主机:端口/?db=数据库，支持unix:/path/socket.sock",
        desc_en = "Redis/Valkey/KeyDB connection URL, format: redis://[:password@]host:port/database or redis://[:password@]host:port/?db=database, supports unix:/path/socket.sock",
        example = "redis://:admin888@127.0.0.1:6379"
    )]
    pub redis_url: Option<Arc<str>>,
    #[config(
        desc_zh = "缓存键前缀，用于区分不同应用的缓存数据，建议以冒号结尾，长度建议2-50字符",
        desc_en = "Cache key prefix for distinguishing cache data of different applications, recommended to end with colon, suggested length 2-50 characters",
        example = "fileuni:"
    )]
    pub key_prefix: Option<Arc<str>>,
    #[config(
        desc_zh = "DashMap内存模式最大内存限制（字节）。低性能设备建议4-16MB(4194304-16777216)，32MB内存设备建议4MB(4194304)，常规服务器建议256MB-1GB",
        desc_en = "DashMap memory mode maximum memory limit (bytes). Low-performance devices: 4-16MB(4194304-16777216), 32MB RAM: 4MB(4194304), regular servers: 256MB-1GB",
        example = "1073741824"
    )]
    pub dashmap_mem_max_bytes: Option<usize>,
    #[config(
        desc_zh = "低内存档位时的最大内存限制",
        desc_en = "Max memory limit for low_memory hardware profile",
        example = "16777216"
    )]
    pub dashmap_mem_max_bytes_low_memory: Option<usize>,
    #[config(
        desc_zh = "高吞吐档位时的最大内存限制",
        desc_en = "Max memory limit for throughput hardware profile",
        example = "2147483648"
    )]
    pub dashmap_mem_max_bytes_throughput: Option<usize>,
    #[config(
        desc_zh = "DashMap内存软上限比例，范围: 0.1-2。低性能设备建议0.5-0.7以便更早触发清理，常规环境默认0.8-1.2",
        desc_en = "DashMap memory soft upper limit ratio, range: 0.1-2. Low-performance devices: recommend 0.5-0.7 for earlier cleanup, regular environment: default 0.8-1.2",
        example = "1.2"
    )]
    pub dashmap_mem_upper_limit_ratio: Option<f64>,
    #[config(
        desc_zh = "默认缓存存活时间（秒），未指定TTL时使用",
        desc_en = "Default cache survival time (seconds), used when TTL is not specified",
        example = "3600"
    )]
    pub default_ttl: Option<u64>,
    #[config(
        desc_zh = "条件查询结果缓存存活时间（秒）",
        desc_en = "Conditional query result cache survival time (seconds)",
        example = "300"
    )]
    pub condition_ttl: Option<u64>,
    #[config(
        desc_zh = "DashMap前缀索引列表，支持按前缀扫描的键前缀",
        desc_en = "DashMap prefix index list, key prefixes that support prefix-based scanning",
        example = "[]"
    )]
    pub dashmap_indexed_prefixes: Option<Arc<[Arc<str>]>>,
}
impl FastKvConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        if let Some(kv_type) = &self.kv_type {
            if matches!(kv_type, KvType::Redis | KvType::Valkey | KvType::KeyDB) {
                yh_config_infra::config_collect_not_empty!(self.redis_url, s, "redis_url", errors);
            }
        } else {
            errors.push(format!("[{}] kv_type is required", s));
        }
        yh_config_infra::config_collect_gt_zero!(self.default_ttl, s, "default_ttl", errors);
        yh_config_infra::config_collect_gt_zero!(self.condition_ttl, s, "condition_ttl", errors);
        yh_config_infra::config_collect_not_empty!(self.key_prefix, s, "key_prefix", errors);
        yh_config_infra::config_collect_gt_zero!(
            self.dashmap_mem_max_bytes,
            s,
            "dashmap_mem_max_bytes",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.dashmap_mem_max_bytes_low_memory,
            s,
            "dashmap_mem_max_bytes_low_memory",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.dashmap_mem_max_bytes_throughput,
            s,
            "dashmap_mem_max_bytes_throughput",
            errors
        );
        yh_config_infra::config_collect_range!(
            self.dashmap_mem_upper_limit_ratio,
            s,
            "dashmap_mem_upper_limit_ratio",
            0.1,
            2.0,
            errors
        );
    }

    pub fn get_kv_type(&self) -> KvType {
        *yh_config_infra::config_require!(self.kv_type, "fast_kv_storage_hub", "kv_type")
    }

    pub fn get_redis_url(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.redis_url,
            "fast_kv_storage_hub",
            "redis_url"
        ))
    }

    pub fn get_key_prefix(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.key_prefix,
            "fast_kv_storage_hub",
            "key_prefix"
        ))
    }

    pub fn get_dashmap_mem_max_bytes(&self) -> usize {
        *yh_config_infra::config_require!(
            self.dashmap_mem_max_bytes,
            "fast_kv_storage_hub",
            "dashmap_mem_max_bytes"
        )
    }

    pub fn get_effective_dashmap_mem_max_bytes(&self) -> usize {
        match require_allocator_profile() {
            HardwareProfile::LowMemory => *yh_config_infra::config_require!(
                self.dashmap_mem_max_bytes_low_memory,
                "fast_kv_storage_hub",
                "dashmap_mem_max_bytes_low_memory"
            ),
            HardwareProfile::Throughput => *yh_config_infra::config_require!(
                self.dashmap_mem_max_bytes_throughput,
                "fast_kv_storage_hub",
                "dashmap_mem_max_bytes_throughput"
            ),
            HardwareProfile::Balanced => self.get_dashmap_mem_max_bytes(),
        }
    }

    pub fn get_dashmap_mem_upper_limit_ratio(&self) -> f64 {
        *yh_config_infra::config_require!(
            self.dashmap_mem_upper_limit_ratio,
            "fast_kv_storage_hub",
            "dashmap_mem_upper_limit_ratio"
        )
    }

    pub fn get_dashmap_indexed_prefixes(&self) -> &[Arc<str>] {
        yh_config_infra::config_require_slice!(
            self.dashmap_indexed_prefixes,
            "fast_kv_storage_hub",
            "dashmap_indexed_prefixes"
        )
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc, Default)]
pub struct FastKvAppConfig {
    #[config(
        desc_zh = "FastKV存储核心配置",
        desc_en = "FastKV storage core configuration"
    )]
    pub fast_kv_storage_hub: FastKvConfig,
}
impl ConfigApp for FastKvAppConfig {
    fn get_section_name() -> &'static str {
        "fast_kv_storage_hub"
    }
}
impl FastKvAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.fast_kv_storage_hub
            .validate(Self::get_section_name(), errors);
    }
}
pub struct FastKvConfigManager {
    pub inner: BaseConfigManager<FastKvAppConfig>,
}
impl FastKvConfigManager {
    pub async fn new(config_path: &str) -> std::result::Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(Self { inner })
    }
    pub fn get_config_arc(&self) -> Arc<tokio::sync::RwLock<Arc<FastKvAppConfig>>> {
        self.inner.get_config_arc()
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
impl_config_manager_boilerplate!(
    FastKvConfigManager,
    FastKvAppConfig,
    FAST_KV_CONFIG_MANAGER,
    init_fast_kv_config,
    get_fast_kv_config_manager
);
#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;
    #[test]
    fn test_kv_type_parsing() -> Result<(), String> {
        let dashmap = KvType::from_str("dashmap")?;
        assert_eq!(dashmap, KvType::DashMap);
        let valkey = KvType::from_str("Valkey")?;
        assert_eq!(valkey, KvType::Valkey);
        let sql = KvType::from_str("sql")?;
        assert_eq!(sql, KvType::Database);
        assert!(KvType::from_str("unknown").is_err());
        Ok(())
    }
    #[tokio::test]
    async fn test_fast_kv_config_validation() -> Result<(), Box<dyn std::error::Error>> {
        let mut cfg = FastKvAppConfig::default();
        cfg.fast_kv_storage_hub.kv_type = Some(KvType::DashMap);
        cfg.fast_kv_storage_hub.default_ttl = Some(3600);
        cfg.fast_kv_storage_hub.condition_ttl = Some(300);
        cfg.fast_kv_storage_hub.key_prefix = Some("test:".into());
        cfg.fast_kv_storage_hub.dashmap_mem_max_bytes = Some(1024);
        cfg.fast_kv_storage_hub.dashmap_mem_max_bytes_low_memory = Some(512);
        cfg.fast_kv_storage_hub.dashmap_mem_max_bytes_throughput = Some(2048);
        cfg.fast_kv_storage_hub.dashmap_mem_upper_limit_ratio = Some(1.2);
        cfg.fast_kv_storage_hub.dashmap_indexed_prefixes = Some(Arc::from([]));
        let tmp_dir = std::env::temp_dir();
        let config_path = tmp_dir
            .join("kv_test_config.toml")
            .to_str()
            .ok_or("unicode error")?
            .to_string();

        let _ = tokio::fs::write(&config_path, "[fast_kv_storage_hub]\nkv_type=\"dashmap\"").await;
        let manager = FastKvConfigManager::new(&config_path).await?;
        {
            let lock = manager.get_config_arc();
            let mut guard = lock.write().await;
            *guard = Arc::new(cfg);
        }
        assert!(manager.validate().await.is_ok());
        {
            let lock = manager.get_config_arc();
            let mut guard = lock.write().await;
            let next_inner = FastKvConfig {
                kv_type: Some(KvType::Redis),
                redis_url: None,
                key_prefix: Some("test:".into()),
                default_ttl: Some(3600),
                condition_ttl: Some(300),
                dashmap_mem_max_bytes: Some(1024),
                dashmap_mem_max_bytes_low_memory: Some(512),
                dashmap_mem_max_bytes_throughput: Some(2048),
                dashmap_mem_upper_limit_ratio: Some(1.2),
                dashmap_indexed_prefixes: Some(Arc::from([])),
            };
            *guard = Arc::new(FastKvAppConfig {
                fast_kv_storage_hub: next_inner,
            });
        }

        assert!(manager.validate().await.is_err());
        Ok(())
    }

    #[test]
    fn test_kv_type_display() {

        assert_eq!(format!("{}", KvType::DashMap), "DashMap");
        assert_eq!(format!("{}", KvType::KeyDB), "KeyDB");
        assert_eq!(format!("{}", KvType::Redis), "Redis");
        assert_eq!(format!("{}", KvType::Valkey), "Valkey");
        assert_eq!(format!("{}", KvType::Database), "Database");
    }

    #[test]
    fn test_kv_type_case_insensitive_parsing() -> Result<(), String> {

        let dashmap = KvType::from_str("DASHMAP")?;
        assert_eq!(dashmap, KvType::DashMap);
        let redis = KvType::from_str("REDIS")?;
        assert_eq!(redis, KvType::Redis);
        let keydb = KvType::from_str("KeyDB")?;
        assert_eq!(keydb, KvType::KeyDB);
        let valkey = KvType::from_str("VALKEY")?;
        assert_eq!(valkey, KvType::Valkey);
        let db = KvType::from_str("DB")?;
        assert_eq!(db, KvType::Database);
        Ok(())
    }

    #[test]
    fn test_kv_type_aliases() -> Result<(), String> {

        let db = KvType::from_str("db")?;
        assert_eq!(db, KvType::Database);
        let sql = KvType::from_str("sql")?;
        assert_eq!(sql, KvType::Database);
        let database = KvType::from_str("database")?;
        assert_eq!(database, KvType::Database);
        Ok(())
    }

    #[test]
    fn test_validation_range() {

        let mut cfg = FastKvAppConfig::default();
        cfg.fast_kv_storage_hub.kv_type = Some(KvType::DashMap);
        cfg.fast_kv_storage_hub.default_ttl = Some(3600);
        cfg.fast_kv_storage_hub.condition_ttl = Some(300);
        cfg.fast_kv_storage_hub.key_prefix = Some("test:".into());
        cfg.fast_kv_storage_hub.dashmap_mem_max_bytes = Some(1024);
        cfg.fast_kv_storage_hub.dashmap_mem_max_bytes_low_memory = Some(512);
        cfg.fast_kv_storage_hub.dashmap_mem_max_bytes_throughput = Some(2048);
        cfg.fast_kv_storage_hub.dashmap_mem_upper_limit_ratio = Some(5.0);
        cfg.fast_kv_storage_hub.dashmap_indexed_prefixes = Some(Arc::from([]));

        let mut errors = Vec::new();
        cfg.validate(&mut errors);

        assert!(!errors.is_empty());
        assert!(
            errors
                .iter()
                .any(|e| e.contains("dashmap_mem_upper_limit_ratio"))
        );
    }
}
