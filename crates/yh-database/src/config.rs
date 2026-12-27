use serde::{Deserialize, Serialize};
use std::sync::Arc;
use yh_config_infra::traits::{ConfigDocTrait, ConfigMetadata};
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};


#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum DatabaseType {

    Sqlite,

    Postgres,
}
impl ConfigDocTrait for DatabaseType {
    fn get_config_metadata() -> Vec<ConfigMetadata> {
        vec![]
    }
}
impl<'de> Deserialize<'de> for DatabaseType {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}
impl std::str::FromStr for DatabaseType {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "sqlite" => Ok(Self::Sqlite),
            "postgres" | "pgsql" => Ok(Self::Postgres),
            _ => Err(format!("Unsupported database type: {}", s)),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SqliteLockingMode {
    Normal,
    Exclusive,
}
impl SqliteLockingMode {
    pub const fn as_sql(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::Exclusive => "EXCLUSIVE",
        }
    }
}
impl std::fmt::Display for SqliteLockingMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_sql())
    }
}
impl ConfigDocTrait for SqliteLockingMode {
    fn get_config_metadata() -> Vec<ConfigMetadata> {
        vec![]
    }
}
fn mask_database_dsn(dsn: &str) -> Arc<str> {
    if dsn.is_empty() {
        return Arc::from("");
    }
    if (dsn.starts_with("postgres://") || dsn.starts_with("postgresql://"))
        && let Some(at_pos) = dsn.rfind('@')
        && let Some(before_at) = dsn.get(..at_pos)
        && let Some(last_colon) = before_at.rfind(':')
        && let (Some(user), Some(host_part)) = (before_at.get(..last_colon), dsn.get(at_pos + 1..))
    {
        return Arc::from(format!("{}:***@{}", user, host_part));
    }
    Arc::from(dsn)
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct SqliteConfig {
    #[config(
        desc_zh = "SQLite数据库连接字符串，格式为sqlite://文件路径或:memory:",
        desc_en = "SQLite database connection string, format: sqlite://file_path or :memory:",
        example = "sqlite://{RUNTIMEDIR}/fileuni-database.db"
    )]
    pub database_dsn: Option<Arc<str>>,
    #[config(
        desc_zh = "是否启用WAL（写前日志）模式，提升并发读写性能",
        desc_en = "Whether to enable WAL (Write-Ahead Log) mode to improve concurrent read/write performance",
        example = "true"
    )]
    pub wal_mode: Option<bool>,
    #[config(
        desc_zh = "数据库忙等待超时时间（毫秒），多线程写入冲突时等待时间",
        desc_en = "Database busy timeout (milliseconds), wait time for multi-threaded write conflicts",
        example = "5000"
    )]
    pub busy_timeout: Option<u32>,
    #[config(
        desc_zh = "数据库缓存大小（KB），影响查询性能。低性能设备建议512-1024，32MB内存设备建议256-512",
        desc_en = "Database cache size (KB), affects query performance. Low-performance devices: 512-1024, 32MB RAM: 256-512",
        example = "2000"
    )]
    pub cache_size: Option<i32>,
    #[config(
        desc_zh = "临时表存储位置，可选值: 0=内存(默认)，1=文件，2=内存优先溢出到文件(推荐)。低性能设备强烈建议设为1或2以减少内存占用",
        desc_en = "Temporary table storage location, options: 0=memory(default), 1=file, 2=memory with spill to file(recommended). Low-performance devices: strongly recommend 1 or 2 to reduce memory usage",
        example = "2"
    )]
    pub temp_store: Option<u8>,
    #[config(
        desc_zh = "内存映射I/O大小（字节），0表示禁用。低性能设备建议设为0以避免内存压力",
        desc_en = "Memory-mapped I/O size (bytes), 0 means disabled. Low-performance devices: recommend 0 to avoid memory pressure",
        example = "0"
    )]
    pub mmap_size: Option<u64>,
    #[config(
        desc_zh = "数据库页面大小（字节），通常为4096",
        desc_en = "Database page size (bytes), typically 4096",
        example = "4096"
    )]
    pub page_size: Option<u32>,
    #[config(
        desc_zh = "同步级别，可选值: 0=关闭(最快但可能丢失数据)，1=正常(推荐，平衡性能)，2=完全(最安全但慢)",
        desc_en = "Synchronization level, options: 0=off(fastest but may lose data), 1=normal(recommended, balanced), 2=full(safest but slow)",
        example = "1"
    )]
    pub synchronous: Option<u8>,
    #[config(
        desc_zh = "自动清理模式，可选值: 0=禁用(默认)，1=每次提交后清理，2=清理到最小(手动触发时使用)",
        desc_en = "Auto vacuum mode, options: 0=disabled(default), 1=clean after each commit, 2=clean to minimum(used for manual trigger)",
        example = "0"
    )]
    pub auto_vacuum: Option<u8>,
    #[config(
        desc_zh = "连接池最大连接数。低性能设备建议2-5，32MB内存设备建议2，常规服务器建议50-100",
        desc_en = "Maximum number of connections in connection pool. Low-performance devices: 2-5, 32MB RAM: 2, regular servers: 50-100",
        example = "100"
    )]
    pub max_connections: Option<u32>,
    #[config(
        desc_zh = "低内存档位时的最大连接数",
        desc_en = "Max connections for low_memory hardware profile",
        example = "5"
    )]
    pub max_connections_low_memory: Option<u32>,
    #[config(
        desc_zh = "高吞吐档位时的最大连接数",
        desc_en = "Max connections for throughput hardware profile",
        example = "200"
    )]
    pub max_connections_throughput: Option<u32>,
    #[config(
        desc_zh = "连接池最小空闲连接数。低性能设备建议1，避免不必要的内存占用",
        desc_en = "Minimum number of idle connections in connection pool. Low-performance devices: recommend 1 to avoid unnecessary memory usage",
        example = "10"
    )]
    pub min_connections: Option<u32>,
    #[config(
        desc_zh = "连接建立超时时间（秒）",
        desc_en = "Connection establishment timeout (seconds)",
        example = "30"
    )]
    pub connect_timeout: Option<u64>,
    #[config(
        desc_zh = "空闲连接超时时间（秒），超时后关闭连接",
        desc_en = "Idle connection timeout (seconds), connection is closed after timeout",
        example = "600"
    )]
    pub idle_timeout: Option<u64>,
    #[config(
        desc_zh = "连接最大生命周期（秒），超过此时间的连接将被关闭",
        desc_en = "Connection maximum lifetime (seconds), connections exceeding this time will be closed",
        example = "1800"
    )]
    pub max_lifetime: Option<u64>,
    #[config(
        desc_zh = "SQLite锁定模式，可选值: NORMAL(默认)，EXCLUSIVE(独占，整个连接期间保持锁定，推荐用于初始化)",
        desc_en = "SQLite locking mode, options: NORMAL(default), EXCLUSIVE(keep lock for connection, recommended for init)",
        example = "NORMAL"
    )]
    pub locking_mode: Option<SqliteLockingMode>,
    #[config(
        desc_zh = "是否启用共享缓存模式，允许连接间共享缓存",
        desc_en = "Whether to enable shared cache mode to allow cache sharing between connections",
        example = "false"
    )]
    pub shared_cache: Option<bool>,
}
impl SqliteConfig {
    pub fn get_database_dsn(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.database_dsn,
            "database",
            "sqlite_config.database_dsn"
        )
    }
    pub fn get_database_dsn_arc(&self) -> Arc<str> {
        yh_config_infra::config_require_clone!(
            self.database_dsn,
            "database",
            "sqlite_config.database_dsn"
        )
    }
    pub fn get_max_connections(&self) -> u32 {
        match yh_config_infra::utils::current_hardware_profile() {
            "low_memory" => yh_config_infra::config_require_clone!(
                self.max_connections_low_memory,
                "database",
                "sqlite_config.max_connections_low_memory"
            ),
            "throughput" => yh_config_infra::config_require_clone!(
                self.max_connections_throughput,
                "database",
                "sqlite_config.max_connections_throughput"
            ),
            _ => yh_config_infra::config_require_clone!(
                self.max_connections,
                "database",
                "sqlite_config.max_connections"
            ),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct PostgresConfig {
    #[config(
        desc_zh = "PostgreSQL数据库连接字符串，格式为postgres://用户名:密码@主机:端口/数据库",
        desc_en = "PostgreSQL database connection string, format: postgres://username:password@host:port/database",
        example = "postgres://postgres:admin888@localhost:5432/fileuni"
    )]
    pub database_dsn: Option<Arc<str>>,
    #[config(
        desc_zh = "SQL语句执行超时时间（秒），防止慢查询",
        desc_en = "SQL statement execution timeout (seconds), prevents slow queries",
        example = "30"
    )]
    pub statement_timeout_seconds: Option<u32>,
    #[config(
        desc_zh = "锁等待超时时间（毫秒），防止死锁",
        desc_en = "Lock wait timeout (milliseconds), prevents deadlocks",
        example = "10000"
    )]
    pub lock_timeout: Option<u32>,
    #[config(
        desc_zh = "是否启用连接池大小限制",
        desc_en = "Whether to enable connection pool size limit",
        example = "true"
    )]
    pub pool_size_limit: Option<bool>,
    #[config(
        desc_zh = "连接池最大连接数，范围: 1-10000。低性能设备建议5-10，32MB内存设备不建议使用PostgreSQL",
        desc_en = "Maximum number of connections in connection pool, range: 1-10000. Low-performance devices: 5-10, 32MB RAM: PostgreSQL not recommended",
        example = "100"
    )]
    pub max_connections: Option<u32>,
    #[config(
        desc_zh = "低内存档位时的最大连接数",
        desc_en = "Max connections for low_memory hardware profile",
        example = "10"
    )]
    pub max_connections_low_memory: Option<u32>,
    #[config(
        desc_zh = "高吞吐档位时的最大连接数",
        desc_en = "Max connections for throughput hardware profile",
        example = "500"
    )]
    pub max_connections_throughput: Option<u32>,
    #[config(
        desc_zh = "连接池最小空闲连接数，范围: 0-100。低性能设备建议1，常规服务器建议为max_connections的10%-20%",
        desc_en = "Minimum number of idle connections in connection pool, range: 0-100. Low-performance devices: recommend 1, regular servers: 10%-20% of max_connections",
        example = "10"
    )]
    pub min_connections: Option<u32>,
    #[config(
        desc_zh = "连接建立超时时间（秒）",
        desc_en = "Connection establishment timeout (seconds)",
        example = "30"
    )]
    pub connect_timeout: Option<u64>,
    #[config(
        desc_zh = "空闲连接超时时间（秒），超时后关闭连接",
        desc_en = "Idle connection timeout (seconds), connection is closed after timeout",
        example = "600"
    )]
    pub idle_timeout: Option<u64>,
    #[config(
        desc_zh = "连接最大生命周期（秒），超过此时间的连接将被关闭",
        desc_en = "Connection maximum lifetime (seconds), connections exceeding this time will be closed",
        example = "1800"
    )]
    pub max_lifetime: Option<u64>,
    #[config(
        desc_zh = "TCP KeepAlive保活时间（秒），0表示禁用",
        desc_en = "TCP KeepAlive keep-alive time (seconds), 0 means disabled",
        example = "0"
    )]
    pub tcp_keepalive: Option<u64>,
}
impl PostgresConfig {
    pub fn get_database_dsn(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.database_dsn,
            "database",
            "postgres_config.database_dsn"
        )
    }
    pub fn get_database_dsn_arc(&self) -> Arc<str> {
        yh_config_infra::config_require_clone!(
            self.database_dsn,
            "database",
            "postgres_config.database_dsn"
        )
    }
    pub fn get_max_connections(&self) -> u32 {
        match yh_config_infra::utils::current_hardware_profile() {
            "low_memory" => yh_config_infra::config_require_clone!(
                self.max_connections_low_memory,
                "database",
                "postgres_config.max_connections_low_memory"
            ),
            "throughput" => yh_config_infra::config_require_clone!(
                self.max_connections_throughput,
                "database",
                "postgres_config.max_connections_throughput"
            ),
            _ => yh_config_infra::config_require_clone!(
                self.max_connections,
                "database",
                "postgres_config.max_connections"
            ),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct DatabaseConfig {
    #[config(
        desc_zh = "数据库类型，可选项: sqlite|postgres|pgsql，开发环境默认postgres，生产环境根据需求选择",
        desc_en = "Database type, options: sqlite|postgres|pgsql, default postgres for dev, choose based on production needs",
        example = "sqlite"
    )]
    pub db_type: Option<DatabaseType>,
    #[config(
        desc_zh = "数据库健康检查超时时间（秒）",
        desc_en = "Database health check timeout (seconds)",
        example = "5"
    )]
    pub health_check_timeout_seconds: Option<u64>,
    #[config(
        desc_zh = "慢查询阈值（毫秒），超过此时间的查询将记录警告日志",
        desc_en = "Slow query threshold (milliseconds), queries exceeding this time will log warnings",
        example = "1000"
    )]
    pub slow_query_threshold_ms: Option<u64>,
    #[config(
        desc_zh = "连接泄漏警告阈值（活跃连接数），超过此值将触发警告",
        desc_en = "Connection leak warning threshold (active connections), exceeding this will trigger warnings",
        example = "10"
    )]
    pub connection_leak_threshold: Option<u32>,
    #[config(
        desc_zh = "SQLite数据库特定配置",
        desc_en = "SQLite database specific configuration"
    )]
    pub sqlite_config: Option<SqliteConfig>,
    #[config(
        desc_zh = "PostgreSQL数据库特定配置",
        desc_en = "PostgreSQL database specific configuration"
    )]
    pub postgres_config: Option<PostgresConfig>,
}
impl DatabaseConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_gt_zero!(
            self.health_check_timeout_seconds,
            s,
            "health_check_timeout_seconds",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.slow_query_threshold_ms,
            s,
            "slow_query_threshold_ms",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.connection_leak_threshold,
            s,
            "connection_leak_threshold",
            errors
        );
        match self.db_type {
            Some(DatabaseType::Sqlite) => {
                if let Some(sc) = &self.sqlite_config {
                    yh_config_infra::config_collect_not_empty!(
                        sc.database_dsn,
                        s,
                        "sqlite_config.database_dsn",
                        errors
                    );
                    yh_config_infra::config_collect_bool!(
                        sc.wal_mode,
                        s,
                        "sqlite_config.wal_mode",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        sc.busy_timeout,
                        s,
                        "sqlite_config.busy_timeout",
                        errors
                    );
                    yh_config_infra::config_collect_any!(
                        sc.cache_size,
                        s,
                        "sqlite_config.cache_size",
                        errors
                    );
                    yh_config_infra::config_collect_range!(
                        sc.temp_store,
                        s,
                        "sqlite_config.temp_store",
                        0,
                        2,
                        errors
                    );
                    yh_config_infra::config_collect_any!(
                        sc.mmap_size,
                        s,
                        "sqlite_config.mmap_size",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        sc.page_size,
                        s,
                        "sqlite_config.page_size",
                        errors
                    );
                    yh_config_infra::config_collect_range!(
                        sc.synchronous,
                        s,
                        "sqlite_config.synchronous",
                        0,
                        2,
                        errors
                    );
                    yh_config_infra::config_collect_range!(
                        sc.auto_vacuum,
                        s,
                        "sqlite_config.auto_vacuum",
                        0,
                        2,
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        sc.max_connections,
                        s,
                        "sqlite_config.max_connections",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        sc.max_connections_low_memory,
                        s,
                        "sqlite_config.max_connections_low_memory",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        sc.max_connections_throughput,
                        s,
                        "sqlite_config.max_connections_throughput",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        sc.min_connections,
                        s,
                        "sqlite_config.min_connections",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        sc.connect_timeout,
                        s,
                        "sqlite_config.connect_timeout",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        sc.idle_timeout,
                        s,
                        "sqlite_config.idle_timeout",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        sc.max_lifetime,
                        s,
                        "sqlite_config.max_lifetime",
                        errors
                    );
                    if let Some(locking_mode) = sc.locking_mode
                        && !matches!(
                            locking_mode,
                            SqliteLockingMode::Normal | SqliteLockingMode::Exclusive
                        )
                    {
                        errors.push(format!(
                            "[{}] sqlite_config.locking_mode must be NORMAL or EXCLUSIVE",
                            s
                        ));
                    }
                    yh_config_infra::config_collect_bool!(
                        sc.shared_cache,
                        s,
                        "sqlite_config.shared_cache",
                        errors
                    );
                } else {
                    errors.push(format!(
                        "[{}] sqlite_config is required when db_type=sqlite",
                        s
                    ));
                }
            }
            Some(DatabaseType::Postgres) => {
                if let Some(pc) = &self.postgres_config {
                    yh_config_infra::config_collect_not_empty!(
                        pc.database_dsn,
                        s,
                        "postgres_config.database_dsn",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        pc.statement_timeout_seconds,
                        s,
                        "postgres_config.statement_timeout_seconds",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        pc.lock_timeout,
                        s,
                        "postgres_config.lock_timeout",
                        errors
                    );
                    yh_config_infra::config_collect_bool!(
                        pc.pool_size_limit,
                        s,
                        "postgres_config.pool_size_limit",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        pc.max_connections,
                        s,
                        "postgres_config.max_connections",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        pc.max_connections_low_memory,
                        s,
                        "postgres_config.max_connections_low_memory",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        pc.max_connections_throughput,
                        s,
                        "postgres_config.max_connections_throughput",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        pc.min_connections,
                        s,
                        "postgres_config.min_connections",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        pc.connect_timeout,
                        s,
                        "postgres_config.connect_timeout",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        pc.idle_timeout,
                        s,
                        "postgres_config.idle_timeout",
                        errors
                    );
                    yh_config_infra::config_collect_gt_zero!(
                        pc.max_lifetime,
                        s,
                        "postgres_config.max_lifetime",
                        errors
                    );
                    yh_config_infra::config_collect_any!(
                        pc.tcp_keepalive,
                        s,
                        "postgres_config.tcp_keepalive",
                        errors
                    );
                } else {
                    errors.push(format!(
                        "[{}] postgres_config is required when db_type=postgres",
                        s
                    ));
                }
            }
            None => errors.push(format!("[{}] db_type is required", s)),
        }
    }
}
impl std::fmt::Debug for DatabaseConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sqlite_dsn_masked = self
            .sqlite_config
            .as_ref()
            .and_then(|c| c.database_dsn.as_deref().map(mask_database_dsn));
        let postgres_dsn_masked = self
            .postgres_config
            .as_ref()
            .and_then(|c| c.database_dsn.as_deref().map(mask_database_dsn));

        f.debug_struct("DatabaseConfig")
            .field("db_type", &self.db_type)
            .field("sqlite_dsn_masked", &sqlite_dsn_masked)
            .field("postgres_dsn_masked", &postgres_dsn_masked)
            .field(
                "health_check_timeout_seconds",
                &self.health_check_timeout_seconds,
            )
            .finish()
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct DatabaseAppConfig {
    #[config(desc_zh = "数据库核心配置", desc_en = "Database core configuration")]
    pub database: DatabaseConfig,
}
impl std::fmt::Debug for DatabaseAppConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DatabaseAppConfig")
            .field("database", &self.database)
            .finish()
    }
}
impl ConfigApp for DatabaseAppConfig {
    fn get_section_name() -> &'static str {
        "database"
    }
}
impl DatabaseAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.database.validate(Self::get_section_name(), errors);
    }
}
impl DatabaseConfig {
    pub fn get_health_check_timeout_seconds(&self) -> u64 {
        *yh_config_infra::config_require!(
            self.health_check_timeout_seconds,
            "database",
            "health_check_timeout_seconds"
        )
    }
    pub fn get_slow_query_threshold_ms(&self) -> u64 {
        *yh_config_infra::config_require!(
            self.slow_query_threshold_ms,
            "database",
            "slow_query_threshold_ms"
        )
    }
    pub fn get_connection_leak_threshold(&self) -> u32 {
        *yh_config_infra::config_require!(
            self.connection_leak_threshold,
            "database",
            "connection_leak_threshold"
        )
    }
    pub fn get_sqlite_config(&self) -> &SqliteConfig {
        yh_config_infra::config_require!(self.sqlite_config, "database", "sqlite_config")
    }
    pub fn get_postgres_config(&self) -> &PostgresConfig {
        yh_config_infra::config_require!(self.postgres_config, "database", "postgres_config")
    }
}
pub struct DatabaseConfigManager {
    pub inner: BaseConfigManager<DatabaseAppConfig>,
}

pub struct SqlitePoolRuntimeConfig {
    pub db_dsn: Arc<str>,
    pub max_connections: u32,
    pub min_connections: u32,
    pub connect_timeout: u64,
    pub idle_timeout: u64,
    pub max_lifetime: u64,
    pub wal_mode: bool,
    pub busy_timeout: u32,
    pub cache_size: i32,
    pub temp_store: u8,
    pub mmap_size: u64,
    pub page_size: u32,
    pub synchronous: u8,
    pub auto_vacuum: u8,
    pub locking_mode: Option<SqliteLockingMode>,
    pub shared_cache: bool,
}

pub struct PostgresPoolRuntimeConfig {
    pub db_dsn: Arc<str>,
    pub max_connections: u32,
    pub min_connections: u32,
    pub connect_timeout: u64,
    pub idle_timeout: u64,
    pub max_lifetime: u64,
    pub statement_timeout_seconds: u32,
    pub lock_timeout: u32,
    pub pool_size_limit: bool,
}

pub enum DatabasePoolRuntimeConfig {
    Sqlite(SqlitePoolRuntimeConfig),
    Postgres(PostgresPoolRuntimeConfig),
}

impl DatabaseConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        let manager = Self { inner };
        Ok(manager)
    }
    pub fn get_config_arc(&self) -> Arc<tokio::sync::RwLock<Arc<DatabaseAppConfig>>> {
        self.inner.get_config_arc()
    }
    pub async fn get_field<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&DatabaseAppConfig) -> R,
        R: Copy,
    {
        self.inner.get_field(f).await
    }
    pub async fn with_config<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&DatabaseAppConfig) -> R,
    {
        self.inner.with_config(f).await
    }
    pub async fn get_db_type(&self) -> DatabaseType {
        self.inner
            .with_config(|cfg| {
                *yh_config_infra::config_require!(cfg.database.db_type, "database", "db_type")
            })
            .await
    }
    pub async fn get_database_dsn(&self) -> Arc<str> {
        self.inner
            .with_config(|cfg| {
                let db_type =
                    yh_config_infra::config_require!(cfg.database.db_type, "database", "db_type");
                match db_type {
                    DatabaseType::Sqlite => cfg.database.get_sqlite_config().get_database_dsn_arc(),
                    DatabaseType::Postgres => {
                        cfg.database.get_postgres_config().get_database_dsn_arc()
                    }
                }
            })
            .await
    }
    pub async fn get_sqlite_config(&self) -> SqliteConfig {
        self.inner
            .with_config(|cfg| {
                let sc = yh_config_infra::config_require!(
                    cfg.database.sqlite_config,
                    "database",
                    "sqlite_config"
                );
                SqliteConfig {
                    database_dsn: Some(sc.get_database_dsn_arc()),
                    wal_mode: sc.wal_mode,
                    busy_timeout: sc.busy_timeout,
                    cache_size: sc.cache_size,
                    temp_store: sc.temp_store,
                    mmap_size: sc.mmap_size,
                    page_size: sc.page_size,
                    synchronous: sc.synchronous,
                    auto_vacuum: sc.auto_vacuum,
                    max_connections: sc.max_connections,
                    max_connections_low_memory: sc.max_connections_low_memory,
                    max_connections_throughput: sc.max_connections_throughput,
                    min_connections: sc.min_connections,
                    connect_timeout: sc.connect_timeout,
                    idle_timeout: sc.idle_timeout,
                    max_lifetime: sc.max_lifetime,
                    locking_mode: sc.locking_mode,
                    shared_cache: sc.shared_cache,
                }
            })
            .await
    }
    pub async fn get_postgres_config(&self) -> PostgresConfig {
        self.inner
            .with_config(|cfg| {
                let pc = yh_config_infra::config_require!(
                    cfg.database.postgres_config,
                    "database",
                    "postgres_config"
                );
                PostgresConfig {
                    database_dsn: Some(pc.get_database_dsn_arc()),
                    statement_timeout_seconds: pc.statement_timeout_seconds,
                    lock_timeout: pc.lock_timeout,
                    pool_size_limit: pc.pool_size_limit,
                    max_connections: pc.max_connections,
                    max_connections_low_memory: pc.max_connections_low_memory,
                    max_connections_throughput: pc.max_connections_throughput,
                    min_connections: pc.min_connections,
                    connect_timeout: pc.connect_timeout,
                    idle_timeout: pc.idle_timeout,
                    max_lifetime: pc.max_lifetime,
                    tcp_keepalive: pc.tcp_keepalive,
                }
            })
            .await
    }
    pub async fn get_pool_runtime_config(&self) -> DatabasePoolRuntimeConfig {
        self.inner
            .with_config(|cfg| {
                let db_type =
                    *yh_config_infra::config_require!(cfg.database.db_type, "database", "db_type");
                match db_type {
                    DatabaseType::Sqlite => {
                        let sc = yh_config_infra::config_require!(
                            cfg.database.sqlite_config,
                            "database",
                            "sqlite_config"
                        );
                        DatabasePoolRuntimeConfig::Sqlite(SqlitePoolRuntimeConfig {
                            db_dsn: sc.get_database_dsn_arc(),
                            max_connections: sc.get_max_connections(),
                            min_connections: *yh_config_infra::config_require!(
                                sc.min_connections,
                                "database",
                                "sqlite_config.min_connections"
                            ),
                            connect_timeout: *yh_config_infra::config_require!(
                                sc.connect_timeout,
                                "database",
                                "sqlite_config.connect_timeout"
                            ),
                            idle_timeout: *yh_config_infra::config_require!(
                                sc.idle_timeout,
                                "database",
                                "sqlite_config.idle_timeout"
                            ),
                            max_lifetime: *yh_config_infra::config_require!(
                                sc.max_lifetime,
                                "database",
                                "sqlite_config.max_lifetime"
                            ),
                            wal_mode: *yh_config_infra::config_require!(
                                sc.wal_mode,
                                "database",
                                "sqlite_config.wal_mode"
                            ),
                            busy_timeout: *yh_config_infra::config_require!(
                                sc.busy_timeout,
                                "database",
                                "sqlite_config.busy_timeout"
                            ),
                            cache_size: *yh_config_infra::config_require!(
                                sc.cache_size,
                                "database",
                                "sqlite_config.cache_size"
                            ),
                            temp_store: *yh_config_infra::config_require!(
                                sc.temp_store,
                                "database",
                                "sqlite_config.temp_store"
                            ),
                            mmap_size: *yh_config_infra::config_require!(
                                sc.mmap_size,
                                "database",
                                "sqlite_config.mmap_size"
                            ),
                            page_size: *yh_config_infra::config_require!(
                                sc.page_size,
                                "database",
                                "sqlite_config.page_size"
                            ),
                            synchronous: *yh_config_infra::config_require!(
                                sc.synchronous,
                                "database",
                                "sqlite_config.synchronous"
                            ),
                            auto_vacuum: *yh_config_infra::config_require!(
                                sc.auto_vacuum,
                                "database",
                                "sqlite_config.auto_vacuum"
                            ),
                            locking_mode: sc.locking_mode,
                            shared_cache: *yh_config_infra::config_require!(
                                sc.shared_cache,
                                "database",
                                "sqlite_config.shared_cache"
                            ),
                        })
                    }
                    DatabaseType::Postgres => {
                        let pc = yh_config_infra::config_require!(
                            cfg.database.postgres_config,
                            "database",
                            "postgres_config"
                        );
                        DatabasePoolRuntimeConfig::Postgres(PostgresPoolRuntimeConfig {
                            db_dsn: pc.get_database_dsn_arc(),
                            max_connections: pc.get_max_connections(),
                            min_connections: *yh_config_infra::config_require!(
                                pc.min_connections,
                                "database",
                                "postgres_config.min_connections"
                            ),
                            connect_timeout: *yh_config_infra::config_require!(
                                pc.connect_timeout,
                                "database",
                                "postgres_config.connect_timeout"
                            ),
                            idle_timeout: *yh_config_infra::config_require!(
                                pc.idle_timeout,
                                "database",
                                "postgres_config.idle_timeout"
                            ),
                            max_lifetime: *yh_config_infra::config_require!(
                                pc.max_lifetime,
                                "database",
                                "postgres_config.max_lifetime"
                            ),
                            statement_timeout_seconds: *yh_config_infra::config_require!(
                                pc.statement_timeout_seconds,
                                "database",
                                "postgres_config.statement_timeout_seconds"
                            ),
                            lock_timeout: *yh_config_infra::config_require!(
                                pc.lock_timeout,
                                "database",
                                "postgres_config.lock_timeout"
                            ),
                            pool_size_limit: *yh_config_infra::config_require!(
                                pc.pool_size_limit,
                                "database",
                                "postgres_config.pool_size_limit"
                            ),
                        })
                    }
                }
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
    DatabaseConfigManager,
    DatabaseAppConfig,
    DATABASE_CONFIG_MANAGER,
    init_database_config,
    get_database_config_manager
);
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_mask_database_dsn() {
        assert_eq!(
            mask_database_dsn("postgres://user:password@localhost:5432/db").as_ref(),
            "postgres://user:***@localhost:5432/db"
        );
        assert_eq!(
            mask_database_dsn("sqlite://data.db").as_ref(),
            "sqlite://data.db"
        );
        assert_eq!(mask_database_dsn("").as_ref(), "");
    }
    #[test]
    fn test_database_type_parsing() -> Result<(), String> {
        use std::str::FromStr;
        assert_eq!(DatabaseType::from_str("sqlite")?, DatabaseType::Sqlite);
        assert_eq!(DatabaseType::from_str("Postgres")?, DatabaseType::Postgres);
        assert!(DatabaseType::from_str("mysql").is_err());
        Ok(())
    }

    #[test]
    fn test_sqlite_config_dsn_parsing() {

        let cfg = SqliteConfig {
            database_dsn: Some("sqlite://data.db".into()),
            wal_mode: None,
            busy_timeout: None,
            cache_size: None,
            temp_store: None,
            mmap_size: None,
            page_size: None,
            synchronous: None,
            auto_vacuum: None,
            max_connections: None,
            max_connections_low_memory: None,
            max_connections_throughput: None,
            min_connections: None,
            connect_timeout: None,
            idle_timeout: None,
            max_lifetime: None,
            locking_mode: None,
            shared_cache: None,
        };
        assert_eq!(cfg.get_database_dsn(), "sqlite://data.db");


        let cfg_mem = SqliteConfig {
            database_dsn: Some("sqlite://:memory:".into()),
            wal_mode: None,
            busy_timeout: None,
            cache_size: None,
            temp_store: None,
            mmap_size: None,
            page_size: None,
            synchronous: None,
            auto_vacuum: None,
            max_connections: None,
            max_connections_low_memory: None,
            max_connections_throughput: None,
            min_connections: None,
            connect_timeout: None,
            idle_timeout: None,
            max_lifetime: None,
            locking_mode: None,
            shared_cache: None,
        };
        assert_eq!(cfg_mem.get_database_dsn(), "sqlite://:memory:");


        let cfg_abs = SqliteConfig {
            database_dsn: Some("sqlite:///absolute/path/file.db".into()),
            wal_mode: None,
            busy_timeout: None,
            cache_size: None,
            temp_store: None,
            mmap_size: None,
            page_size: None,
            synchronous: None,
            auto_vacuum: None,
            max_connections: None,
            max_connections_low_memory: None,
            max_connections_throughput: None,
            min_connections: None,
            connect_timeout: None,
            idle_timeout: None,
            max_lifetime: None,
            locking_mode: None,
            shared_cache: None,
        };
        assert_eq!(
            cfg_abs.get_database_dsn(),
            "sqlite:///absolute/path/file.db"
        );
    }

    #[test]
    fn test_postgres_config_dsn_parsing() {

        let cfg = PostgresConfig {
            database_dsn: Some("postgres://user:password@localhost:5432/fileuni".into()),
            statement_timeout_seconds: None,
            lock_timeout: None,
            pool_size_limit: None,
            max_connections: None,
            max_connections_low_memory: None,
            max_connections_throughput: None,
            min_connections: None,
            connect_timeout: None,
            idle_timeout: None,
            max_lifetime: None,
            tcp_keepalive: None,
        };
        assert_eq!(
            cfg.get_database_dsn(),
            "postgres://user:password@localhost:5432/fileuni"
        );


        let cfg2 = PostgresConfig {
            database_dsn: Some(
                "postgres://user:password@localhost:5432/dbname?application_name=test".into(),
            ),
            statement_timeout_seconds: None,
            lock_timeout: None,
            pool_size_limit: None,
            max_connections: None,
            max_connections_low_memory: None,
            max_connections_throughput: None,
            min_connections: None,
            connect_timeout: None,
            idle_timeout: None,
            max_lifetime: None,
            tcp_keepalive: None,
        };
        assert!(cfg2.get_database_dsn().contains("application_name=test"));
    }

    #[test]
    fn test_database_app_config_validation_sqlite() {

        let cfg = DatabaseAppConfig {
            database: DatabaseConfig {
                db_type: Some(DatabaseType::Sqlite),
                health_check_timeout_seconds: Some(5),
                slow_query_threshold_ms: Some(1000),
                connection_leak_threshold: Some(10),
                sqlite_config: None,
                postgres_config: None,
            },
        };

        let mut errors = Vec::new();
        cfg.validate(&mut errors);


        assert!(!errors.is_empty());
        assert!(
            errors
                .iter()
                .any(|e| e.contains("sqlite_config is required"))
        );
    }

    #[test]
    fn test_database_app_config_validation_postgres() {

        let cfg = DatabaseAppConfig {
            database: DatabaseConfig {
                db_type: Some(DatabaseType::Postgres),
                health_check_timeout_seconds: Some(5),
                slow_query_threshold_ms: Some(1000),
                connection_leak_threshold: Some(10),
                sqlite_config: None,
                postgres_config: None,
            },
        };

        let mut errors = Vec::new();
        cfg.validate(&mut errors);


        assert!(!errors.is_empty());
        assert!(
            errors
                .iter()
                .any(|e| e.contains("postgres_config is required"))
        );
    }

    #[test]
    fn test_database_app_config_validation_missing_db_type() {

        let cfg = DatabaseAppConfig {
            database: DatabaseConfig {
                db_type: None,
                health_check_timeout_seconds: None,
                slow_query_threshold_ms: None,
                connection_leak_threshold: None,
                sqlite_config: None,
                postgres_config: None,
            },
        };

        let mut errors = Vec::new();
        cfg.validate(&mut errors);


        assert!(!errors.is_empty());
        assert!(errors.iter().any(|e| e.contains("db_type is required")));
    }
    #[tokio::test]
    async fn test_database_config_validation() -> Result<(), Box<dyn std::error::Error>> {
        let cfg = DatabaseAppConfig {
            database: DatabaseConfig {
                db_type: Some(DatabaseType::Sqlite),
                health_check_timeout_seconds: Some(5),
                slow_query_threshold_ms: Some(1000),
                connection_leak_threshold: Some(10),
                sqlite_config: None,
                postgres_config: None,
            },
        };
        let tmp_dir = std::env::temp_dir();
        let config_path_buf = tmp_dir.join("db_test_config.toml");
        let config_path = config_path_buf
            .to_str()
            .ok_or("temp config path is not valid UTF-8")?
            .to_string();
        tokio::fs::write(&config_path, "[database]\ndb_type = \"sqlite\"\nhealth_check_timeout_seconds = 5\nslow_query_threshold_ms = 1000\nconnection_leak_threshold = 10\n").await?;
        let manager = DatabaseConfigManager::new(&config_path).await?;
        {
            let arc = manager.get_config_arc();
            let mut guard = arc.write().await;
            *guard = Arc::new(cfg);
        }

        assert!(manager.validate().await.is_err());
        {
            let arc = manager.get_config_arc();
            let mut guard = arc.write().await;
            *guard = Arc::new(DatabaseAppConfig {
                database: DatabaseConfig {
                    db_type: Some(DatabaseType::Sqlite),
                    health_check_timeout_seconds: Some(5),
                    slow_query_threshold_ms: Some(1000),
                    connection_leak_threshold: Some(10),
                    sqlite_config: Some(SqliteConfig {
                        database_dsn: Some("sqlite://:memory:".into()),
                        wal_mode: Some(true),
                        busy_timeout: Some(5000),
                        cache_size: Some(2000),
                        temp_store: Some(2),
                        mmap_size: Some(0),
                        page_size: Some(4096),
                        synchronous: Some(1),
                        auto_vacuum: Some(0),
                        max_connections: Some(10),
                        max_connections_low_memory: Some(5),
                        max_connections_throughput: Some(50),
                        min_connections: Some(1),
                        connect_timeout: Some(30),
                        idle_timeout: Some(600),
                        max_lifetime: Some(1800),
                        shared_cache: Some(false),
                        locking_mode: Some(SqliteLockingMode::Normal),
                    }),
                    postgres_config: None,
                },
            });
        }
        assert!(manager.validate().await.is_ok());
        Ok(())
    }
}
