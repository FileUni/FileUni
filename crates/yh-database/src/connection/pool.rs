use super::sqlite::ensure_sqlite_ready_for_dsn;
use crate::config::{
    DatabaseAppConfig, DatabaseConfigManager, DatabasePoolRuntimeConfig, DatabaseType,
};
use sea_orm::sea_query::{Alias, Func, Query};
use sea_orm::sqlx::postgres::PgConnectOptions;
use sea_orm::sqlx::sqlite::{
    SqliteAutoVacuum, SqliteConnectOptions, SqliteJournalMode,
    SqliteLockingMode as SqlxSqliteLockingMode, SqliteSynchronous,
};
use sea_orm::{ConnectOptions, ConnectionTrait, Database, DatabaseConnection};
use std::borrow::Cow;
use std::sync::Arc;
use std::time::Duration;
use yh_console_log::yhlog;

pub fn build_pool_runtime_config_from_app_config(
    app_config: &DatabaseAppConfig,
) -> Result<DatabasePoolRuntimeConfig, String> {
    let require_u32 = |value: Option<u32>, field: &str| {
        value.ok_or_else(|| format!("[database] {} is missing in runtime", field))
    };
    let require_u64 = |value: Option<u64>, field: &str| {
        value.ok_or_else(|| format!("[database] {} is missing in runtime", field))
    };
    let require_u8 = |value: Option<u8>, field: &str| {
        value.ok_or_else(|| format!("[database] {} is missing in runtime", field))
    };
    let require_i32 = |value: Option<i32>, field: &str| {
        value.ok_or_else(|| format!("[database] {} is missing in runtime", field))
    };
    let require_bool = |value: Option<bool>, field: &str| {
        value.ok_or_else(|| format!("[database] {} is missing in runtime", field))
    };

    let mut errors = Vec::new();
    app_config.validate(&mut errors);
    if !errors.is_empty() {
        return Err(errors.join(", "));
    }

    match app_config.database.db_type {
        Some(DatabaseType::Sqlite) => {
            let sc = app_config.database.get_sqlite_config();
            Ok(DatabasePoolRuntimeConfig::Sqlite(
                crate::config::SqlitePoolRuntimeConfig {
                    db_dsn: sc.get_database_dsn_arc(),
                    max_connections: sc.get_max_connections(),
                    min_connections: require_u32(
                        sc.min_connections,
                        "sqlite_config.min_connections",
                    )?,
                    connect_timeout: require_u64(
                        sc.connect_timeout,
                        "sqlite_config.connect_timeout",
                    )?,
                    idle_timeout: require_u64(sc.idle_timeout, "sqlite_config.idle_timeout")?,
                    max_lifetime: require_u64(sc.max_lifetime, "sqlite_config.max_lifetime")?,
                    wal_mode: require_bool(sc.wal_mode, "sqlite_config.wal_mode")?,
                    busy_timeout: require_u32(sc.busy_timeout, "sqlite_config.busy_timeout")?,
                    cache_size: require_i32(sc.cache_size, "sqlite_config.cache_size")?,
                    temp_store: require_u8(sc.temp_store, "sqlite_config.temp_store")?,
                    mmap_size: require_u64(sc.mmap_size, "sqlite_config.mmap_size")?,
                    page_size: require_u32(sc.page_size, "sqlite_config.page_size")?,
                    synchronous: require_u8(sc.synchronous, "sqlite_config.synchronous")?,
                    auto_vacuum: require_u8(sc.auto_vacuum, "sqlite_config.auto_vacuum")?,
                    locking_mode: sc.locking_mode,
                    shared_cache: require_bool(sc.shared_cache, "sqlite_config.shared_cache")?,
                },
            ))
        }
        Some(DatabaseType::Postgres) => {
            let pc = app_config.database.get_postgres_config();
            Ok(DatabasePoolRuntimeConfig::Postgres(
                crate::config::PostgresPoolRuntimeConfig {
                    db_dsn: pc.get_database_dsn_arc(),
                    max_connections: pc.get_max_connections(),
                    min_connections: require_u32(
                        pc.min_connections,
                        "postgres_config.min_connections",
                    )?,
                    connect_timeout: require_u64(
                        pc.connect_timeout,
                        "postgres_config.connect_timeout",
                    )?,
                    idle_timeout: require_u64(pc.idle_timeout, "postgres_config.idle_timeout")?,
                    max_lifetime: require_u64(pc.max_lifetime, "postgres_config.max_lifetime")?,
                    statement_timeout_seconds: require_u32(
                        pc.statement_timeout_seconds,
                        "postgres_config.statement_timeout_seconds",
                    )?,
                    lock_timeout: require_u32(pc.lock_timeout, "postgres_config.lock_timeout")?,
                    pool_size_limit: require_bool(
                        pc.pool_size_limit,
                        "postgres_config.pool_size_limit",
                    )?,
                },
            ))
        }
        None => Err("[database] db_type is required".to_string()),
    }
}

pub async fn connect_from_app_config(
    app_config: &DatabaseAppConfig,
) -> Result<DatabaseConnection, String> {
    let runtime = build_pool_runtime_config_from_app_config(app_config)?;
    connect_from_runtime_config(&runtime).await
}

pub async fn connect_from_runtime_config(
    runtime: &DatabasePoolRuntimeConfig,
) -> Result<DatabaseConnection, String> {
    let (db_type, db_dsn, max_conn, min_conn, connect_timeout, idle_timeout, max_lifetime) =
        match runtime {
            DatabasePoolRuntimeConfig::Sqlite(sc) => (
                DatabaseType::Sqlite,
                &sc.db_dsn,
                sc.max_connections,
                sc.min_connections,
                sc.connect_timeout,
                sc.idle_timeout,
                sc.max_lifetime,
            ),
            DatabasePoolRuntimeConfig::Postgres(pc) => (
                DatabaseType::Postgres,
                &pc.db_dsn,
                pc.max_connections,
                pc.min_connections,
                pc.connect_timeout,
                pc.idle_timeout,
                pc.max_lifetime,
            ),
        };
    let effective_db_dsn: Cow<'_, str> = if db_type == DatabaseType::Sqlite {
        Cow::Owned(yh_config_infra::utils::resolve_sqlite_dsn_against_runtime_dir(db_dsn.as_ref()))
    } else {
        Cow::Borrowed(db_dsn.as_ref())
    };
    match db_type {
        DatabaseType::Postgres => yhlog("info", "Using PostgreSQL database"),
        DatabaseType::Sqlite => yhlog(
            "info",
            &format!("Using SQLite database: {}", effective_db_dsn),
        ),
    };
    if db_type == DatabaseType::Sqlite {
        ensure_sqlite_ready_for_dsn(effective_db_dsn.as_ref(), false).await?;
    }
    let mut connect_options = ConnectOptions::new(effective_db_dsn.as_ref());

    connect_options
        .max_connections(max_conn)
        .min_connections(min_conn)
        .connect_timeout(Duration::from_secs(connect_timeout))
        .idle_timeout(Duration::from_secs(idle_timeout))
        .max_lifetime(Duration::from_secs(max_lifetime))
        .sqlx_logging(false);

    if let DatabasePoolRuntimeConfig::Sqlite(sc) = runtime {
        let sync_mode = match sc.synchronous {
            0 => SqliteSynchronous::Off,
            1 => SqliteSynchronous::Normal,
            2 => SqliteSynchronous::Full,
            3 => SqliteSynchronous::Extra,
            value => {
                return Err(format!(
                    "Invalid sqlite_config.synchronous value: {} (expected 0..=3)",
                    value
                ));
            }
        };
        let vacuum_mode = match sc.auto_vacuum {
            0 => SqliteAutoVacuum::None,
            1 => SqliteAutoVacuum::Full,
            2 => SqliteAutoVacuum::Incremental,
            value => {
                return Err(format!(
                    "Invalid sqlite_config.auto_vacuum value: {} (expected 0..=2)",
                    value
                ));
            }
        };
        let wal_mode = sc.wal_mode;
        let locking_mode = sc.locking_mode;
        let shared_cache = sc.shared_cache;
        let busy_timeout = sc.busy_timeout;
        let cache_size = sc.cache_size;
        let temp_store = sc.temp_store;
        let mmap_size = sc.mmap_size;
        let page_size = sc.page_size;
        connect_options.map_sqlx_sqlite_opts(move |opts: SqliteConnectOptions| {
            let mut opts = opts;
            if wal_mode {
                opts = opts.journal_mode(SqliteJournalMode::Wal);
            }
            if let Some(mode) = locking_mode {
                opts = opts.locking_mode(match mode {
                    crate::config::SqliteLockingMode::Normal => SqlxSqliteLockingMode::Normal,
                    crate::config::SqliteLockingMode::Exclusive => SqlxSqliteLockingMode::Exclusive,
                });
            }
            if shared_cache {
                opts = opts.shared_cache(true);
            }
            if busy_timeout > 0 {
                opts = opts.busy_timeout(Duration::from_millis(busy_timeout as u64));
            }
            opts = opts.pragma("cache_size", cache_size.to_string());
            if temp_store > 0 {
                opts = opts.pragma("temp_store", temp_store.to_string());
            }
            if mmap_size > 0 {
                opts = opts.pragma("mmap_size", mmap_size.to_string());
            }
            if page_size > 0 {
                opts = opts.page_size(page_size);
            }
            opts.synchronous(sync_mode).auto_vacuum(vacuum_mode)
        });
    }
    if let DatabasePoolRuntimeConfig::Postgres(pc) = runtime {
        let statement_timeout_ms = pc.statement_timeout_seconds.saturating_mul(1000);
        let lock_timeout_ms = pc.lock_timeout;
        connect_options.map_sqlx_postgres_opts(move |opts: PgConnectOptions| {
            let mut startup_options = Vec::new();
            if statement_timeout_ms > 0 {
                startup_options.push(("statement_timeout", format!("{}ms", statement_timeout_ms)));
            }
            if lock_timeout_ms > 0 {
                startup_options.push(("lock_timeout", format!("{}ms", lock_timeout_ms)));
            }
            if startup_options.is_empty() {
                opts
            } else {
                opts.options(startup_options)
            }
        });
    }

    let db = Database::connect(connect_options)
        .await
        .map_err(|e| format!("Database connection failed: {}", e))?;

    if let DatabasePoolRuntimeConfig::Sqlite(sc) = runtime {
        if sc.wal_mode {
            yhlog("info", "SQLite WAL mode enabled");
        }
        if let Some(locking_mode) = sc.locking_mode {
            yhlog(
                "info",
                &format!("SQLite locking_mode set to {}", locking_mode),
            );
        }
        if sc.shared_cache {
            yhlog("info", "SQLite shared_cache enabled");
        }
        if sc.busy_timeout > 0 {
            yhlog(
                "info",
                &format!("SQLite busy_timeout set to {}ms", sc.busy_timeout),
            );
        }
        yhlog(
            "info",
            &format!("SQLite cache_size set to {}", sc.cache_size),
        );
        if sc.temp_store > 0 {
            yhlog(
                "info",
                &format!("SQLite temp_store set to {}", sc.temp_store),
            );
        }
        if sc.mmap_size > 0 {
            yhlog("info", &format!("SQLite mmap_size set to {}", sc.mmap_size));
        }
        if sc.page_size > 0 {
            yhlog("info", &format!("SQLite page_size set to {}", sc.page_size));
        }
        let sync_mode = match sc.synchronous {
            0 => "OFF",
            1 => "NORMAL",
            2 => "FULL",
            3 => "EXTRA",
            _ => "UNKNOWN",
        };
        yhlog("info", &format!("SQLite synchronous set to {}", sync_mode));
        let vacuum_mode = match sc.auto_vacuum {
            0 => "NONE",
            1 => "FULL",
            2 => "INCREMENTAL",
            _ => "UNKNOWN",
        };
        yhlog(
            "info",
            &format!("SQLite auto_vacuum set to {}", vacuum_mode),
        );
    }
    if let DatabasePoolRuntimeConfig::Postgres(pc) = runtime {
        if pc.statement_timeout_seconds > 0 {
            yhlog(
                "info",
                &format!(
                    "PostgreSQL statement_timeout set to {}ms",
                    pc.statement_timeout_seconds * 1000
                ),
            );
        }
        if pc.lock_timeout > 0 {
            yhlog(
                "info",
                &format!("PostgreSQL lock_timeout set to {}ms", pc.lock_timeout),
            );
        }
        if pc.pool_size_limit {
            yhlog(
                "info",
                &format!(
                    "PostgreSQL connection pool configured with max_connections={}",
                    max_conn
                ),
            );
        }
    }
    yhlog("info", "Database connection pool created successfully");
    Ok(db)
}


pub async fn get_database_pool(
    config_manager: &DatabaseConfigManager,
) -> Result<DatabaseConnection, String> {
    let runtime = config_manager.get_pool_runtime_config().await;
    connect_from_runtime_config(&runtime).await
}

pub async fn init_database() -> Result<Arc<DatabaseConnection>, String> {
    let config_path = yh_config_infra::DEFAULT_CONFIG_FILE;
    init_database_with_path(config_path).await
}

pub async fn init_database_with_path(config_path: &str) -> Result<Arc<DatabaseConnection>, String> {

    let config_manager = if let Some(mgr) = crate::config::get_database_config_manager() {
        mgr
    } else {

        crate::config::init_database_config(config_path)
            .await
            .map_err(|e| format!("Failed to init database config: {}", e))?;
        crate::config::get_database_config_manager()
            .ok_or("Database config manager not initialized after init".to_string())?
    };
    config_manager
        .validate()
        .await
        .map_err(|e| format!("Database configuration validation failed: {}", e))?;
    let db: DatabaseConnection = get_database_pool(&config_manager).await?;
    Ok(Arc::new(db))
}

pub async fn test_connection(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    db.ping().await?;
    yhlog("info", "Database connection test successful");
    Ok(())
}

pub async fn get_tested_database_pool() -> Result<Arc<DatabaseConnection>, String> {
    let db = init_database().await?;
    test_connection(&db)
        .await
        .map_err(|e| format!("Database connection test failed: {}", e))?;
    Ok(db)
}

pub async fn warmup_connection_pool(
    db: &DatabaseConnection,
    min_connections: u32,
) -> Result<(), String> {
    if min_connections == 0 {
        yhlog("info", "No connections to warm up (min_connections = 0)");
        return Ok(());
    }
    yhlog(
        "info",
        &format!(
            "Warming up connection pool with {} connections...",
            min_connections
        ),
    );
    let mut success_count = 0;
    for i in 0..min_connections {
        match db.ping().await {
            Ok(_) => {
                success_count += 1;
                if i == 0 || (i + 1) % 5 == 0 || i == min_connections - 1 {
                    yhlog(
                        "info",
                        &format!(
                            "Connection pool warmup: {}/{} connections ready",
                            i + 1,
                            min_connections
                        ),
                    );
                }
            }
            Err(e) => {
                return Err(format!(
                    "Failed to warmup connection pool (connection {}): {}",
                    i + 1,
                    e
                ));
            }
        }
    }
    yhlog(
        "info",
        &format!(
            "Connection pool warmup completed: {}/{} connections ready",
            success_count, min_connections
        ),
    );
    Ok(())
}

pub async fn check_database_version(db: &DatabaseConnection) -> Result<String, String> {
    let version = match db.get_database_backend() {
        sea_orm::DatabaseBackend::Postgres => {
            let stmt = Query::select()
                .expr_as(Func::cust(Alias::new("version")), Alias::new("version"))
                .to_owned();
            match db.query_one(db.get_database_backend().build(&stmt)).await {
                Ok(Some(row)) => match row.try_get::<String>("", "version") {
                    Ok(v) => v,
                    Err(e) => return Err(format!("Failed to parse PostgreSQL version row: {}", e)),
                },
                Ok(None) => "Unknown".to_string(),
                Err(e) => return Err(format!("Failed to query PostgreSQL version: {}", e)),
            }
        }
        sea_orm::DatabaseBackend::Sqlite => {
            let stmt = Query::select()
                .expr_as(
                    Func::cust(Alias::new("sqlite_version")),
                    Alias::new("version"),
                )
                .to_owned();
            match db.query_one(db.get_database_backend().build(&stmt)).await {
                Ok(Some(row)) => match row.try_get::<String>("", "version") {
                    Ok(v) => v,
                    Err(e) => return Err(format!("Failed to parse SQLite version row: {}", e)),
                },
                Ok(None) => "Unknown".to_string(),
                Err(e) => return Err(format!("Failed to query SQLite version: {}", e)),
            }
        }
        _ => "Unknown database backend".to_string(),
    };
    yhlog("info", &format!("Database version: {}", version));
    Ok(version)
}

pub async fn get_database_pool_with_retry(
    config_manager: &DatabaseConfigManager,
    max_retries: u32,
    initial_delay_ms: u64,
) -> Result<DatabaseConnection, String> {
    let mut delay = initial_delay_ms;
    if max_retries == 0 {
        return get_database_pool(config_manager).await;
    }
    for attempt in 0..max_retries {
        match get_database_pool(config_manager).await {
            Ok(db) => return Ok(db),
            Err(e) => {
                if attempt < max_retries - 1 {
                    yhlog(
                        "warn",
                        &format!(
                            "Database connection failed (attempt {}/{}): {}. Retrying in {}ms...",
                            attempt + 1,
                            max_retries,
                            e,
                            delay
                        ),
                    );
                    tokio::time::sleep(Duration::from_millis(delay)).await;
                    delay *= 2;
                } else {
                    return Err(format!(
                        "Database connection failed after {} attempts: {}",
                        max_retries, e
                    ));
                }
            }
        }
    }
    Err(format!(
        "Database connection failed after {} attempts",
        max_retries
    ))
}

pub async fn is_healthy(db: &DatabaseConnection) -> bool {
    match db.ping().await {
        Ok(_) => true,
        Err(e) => {
            yhlog("error", &format!("Database health check failed: {}", e));
            false
        }
    }
}

pub async fn close_database_pool(db: DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    yhlog("info", "Closing database connection pool...");
    db.close().await?;
    yhlog("info", "Database connection pool closed successfully");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DatabaseConfig, DatabaseType, SqliteConfig, SqliteLockingMode};
    #[tokio::test]
    async fn test_sqlite_in_memory_connection() -> Result<(), Box<dyn std::error::Error>> {
        let tmp_dir = std::env::temp_dir();
        let config_path_buf = tmp_dir.join("db_pool_test.toml");
        let config_path = config_path_buf
            .to_str()
            .ok_or("temp config path is not valid UTF-8")?
            .to_string();
        tokio::fs::write(&config_path, "[database]\ndb_type = \"sqlite\"\nhealth_check_timeout_seconds = 5\nslow_query_threshold_ms = 1000\nconnection_leak_threshold = 10\n").await?;
        let manager = DatabaseConfigManager::new(&config_path).await?;
        {
            let arc = manager.get_config_arc();
            let mut guard = arc.write().await;
            *guard = Arc::new(crate::config::DatabaseAppConfig {
                database: DatabaseConfig {
                    db_type: Some(DatabaseType::Sqlite),
                    health_check_timeout_seconds: Some(5),
                    slow_query_threshold_ms: Some(1000),
                    connection_leak_threshold: Some(10),
                    sqlite_config: Some(SqliteConfig {
                        database_dsn: Some("sqlite::memory:".into()),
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
        let db = get_database_pool(&manager).await?;
        assert!(is_healthy(&db).await);
        let version = check_database_version(&db).await?;
        assert!(!version.is_empty());
        close_database_pool(db).await?;
        Ok(())
    }
}
