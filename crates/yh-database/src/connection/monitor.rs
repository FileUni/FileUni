use crate::config::DatabaseConfig;
use sea_orm::sea_query::{Alias, Expr, Func, Query};
use sea_orm::{ConnectionTrait, DatabaseConnection};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use yh_console_log::yhlog;

#[derive(Debug, Clone, serde::Serialize)]
pub struct PoolStatus {
    pub active_connections: u32,
    pub idle_connections: u32,
    pub total_connections: u32,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PoolMonitorInfo {
    pub status: PoolStatus,
    pub slow_query_count: u64,
    pub leak_warning_count: u64,
    pub health_check_fail_count: u64,
}

pub struct PoolMonitor {
    slow_query_count: Arc<RwLock<u64>>,
    leak_warning_count: Arc<RwLock<u64>>,
    health_check_fail_count: Arc<RwLock<u64>>,
}
impl PoolMonitor {
    pub fn new() -> Self {
        Self {
            slow_query_count: Arc::new(RwLock::new(0)),
            leak_warning_count: Arc::new(RwLock::new(0)),
            health_check_fail_count: Arc::new(RwLock::new(0)),
        }
    }
    pub async fn increment_slow_query(&self) {
        let mut count = self.slow_query_count.write().await;
        *count += 1;
    }
    pub async fn increment_leak_warning(&self) {
        let mut count = self.leak_warning_count.write().await;
        *count += 1;
    }
    pub async fn increment_health_check_fail(&self) {
        let mut count = self.health_check_fail_count.write().await;
        *count += 1;
    }
    pub async fn get_info(&self, status: PoolStatus) -> PoolMonitorInfo {
        PoolMonitorInfo {
            status,
            slow_query_count: *self.slow_query_count.read().await,
            leak_warning_count: *self.leak_warning_count.read().await,
            health_check_fail_count: *self.health_check_fail_count.read().await,
        }
    }
}
impl Default for PoolMonitor {
    fn default() -> Self {
        Self::new()
    }
}

pub async fn get_pool_status(db: &DatabaseConnection) -> PoolStatus {
    match db.get_database_backend() {
        sea_orm::DatabaseBackend::Postgres => {
            let current_db = Func::cust(Alias::new("current_database"));
            let active_stmt = Query::select()
                .expr_as(Func::count(Expr::val(1)), Alias::new("count"))
                .from(Alias::new("pg_stat_activity"))
                .and_where(Expr::col(Alias::new("state")).eq("active"))
                .and_where(Expr::col(Alias::new("datname")).eq(current_db.clone()))
                .to_owned();
            let idle_stmt = Query::select()
                .expr_as(Func::count(Expr::val(1)), Alias::new("count"))
                .from(Alias::new("pg_stat_activity"))
                .and_where(Expr::col(Alias::new("state")).eq("idle"))
                .and_where(Expr::col(Alias::new("datname")).eq(current_db))
                .to_owned();
            let active = match db
                .query_one(db.get_database_backend().build(&active_stmt))
                .await
            {
                Ok(Some(row)) => row.try_get::<i64>("", "count").unwrap_or(0) as u32,
                Ok(None) => 0,
                Err(e) => {
                    yhlog(
                        "warn",
                        &format!("Failed to query PostgreSQL active pool status: {}", e),
                    );
                    0
                }
            };
            let idle = match db
                .query_one(db.get_database_backend().build(&idle_stmt))
                .await
            {
                Ok(Some(row)) => row.try_get::<i64>("", "count").unwrap_or(0) as u32,
                Ok(None) => 0,
                Err(e) => {
                    yhlog(
                        "warn",
                        &format!("Failed to query PostgreSQL idle pool status: {}", e),
                    );
                    0
                }
            };
            return PoolStatus {
                active_connections: active,
                idle_connections: idle,
                total_connections: active + idle,
            };
        }
        sea_orm::DatabaseBackend::Sqlite => {

            match db.ping().await {
                Ok(_) => {
                    return PoolStatus {
                        active_connections: 1,
                        idle_connections: 0,
                        total_connections: 1,
                    };
                }
                Err(_) => {
                    return PoolStatus {
                        active_connections: 0,
                        idle_connections: 0,
                        total_connections: 0,
                    };
                }
            }
        }
        _ => {}
    }
    PoolStatus {
        active_connections: 0,
        idle_connections: 0,
        total_connections: 0,
    }
}

pub async fn check_connection_leak(
    db: &DatabaseConnection,
    monitor: &PoolMonitor,
    config: &DatabaseConfig,
) -> bool {
    let threshold = config.get_connection_leak_threshold();
    let status = get_pool_status(db).await;
    if status.active_connections > threshold {
        yhlog(
            "warn",
            &format!(
                "Potential connection leak detected: {} active connections (threshold: {})",
                status.active_connections, threshold
            ),
        );
        monitor.increment_leak_warning().await;
        true
    } else {
        false
    }
}

pub fn log_slow_query(duration_ms: Duration, sql: &str, config: &DatabaseConfig) {
    let threshold = config.get_slow_query_threshold_ms();
    if duration_ms.as_millis() as u64 > threshold {
        yhlog(
            "warn",
            &format!(
                "Slow query detected ({}ms, threshold {}ms): {}",
                duration_ms.as_millis(),
                threshold,
                sql
            ),
        );
    }
}
