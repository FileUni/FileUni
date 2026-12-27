use crate::error::CacheError;
use std::collections::HashMap;


#[async_trait::async_trait]
pub trait CacheBackend: Send + Sync {

    async fn get(&self, key: &str) -> Result<Option<bytes::Bytes>, CacheError>;
    async fn set(
        &self,
        key: &str,
        value: bytes::Bytes,
        ttl_secs: Option<u64>,
    ) -> Result<(), CacheError>;
    async fn set_nx(
        &self,
        key: &str,
        value: bytes::Bytes,
        ttl_secs: Option<u64>,
    ) -> Result<bool, CacheError>;

    async fn del(&self, key: &str) -> Result<bool, CacheError>;

    async fn exists(&self, key: &str) -> Result<bool, CacheError>;

    async fn expire(&self, key: &str, ttl_secs: u64) -> Result<bool, CacheError>;

    async fn ttl(&self, key: &str) -> Result<Option<i64>, CacheError>;

    async fn incr(&self, key: &str) -> Result<i64, CacheError>;

    async fn incr_by(&self, key: &str, amount: i64) -> Result<i64, CacheError>;


    async fn incr_ex(&self, key: &str, ttl_secs: u64) -> Result<i64, CacheError>;


    async fn hset(
        &self,
        key: &str,
        field: &str,
        value: bytes::Bytes,
        ttl_secs: Option<u64>,
    ) -> Result<(), CacheError>;

    async fn hget(&self, key: &str, field: &str) -> Result<Option<bytes::Bytes>, CacheError>;

    async fn hgetall(&self, key: &str) -> Result<HashMap<String, bytes::Bytes>, CacheError>;

    async fn hdel(&self, key: &str, field: &str) -> Result<bool, CacheError>;

    async fn hlen(&self, key: &str) -> Result<u64, CacheError>;

    async fn hexists(&self, key: &str, field: &str) -> Result<bool, CacheError>;


    async fn scan_keys(&self, prefix: &str) -> Result<Vec<String>, CacheError>;

    async fn mget(&self, keys: &[String]) -> Result<Vec<Option<bytes::Bytes>>, CacheError>;

    async fn clear(&self) -> Result<(), CacheError>;

    async fn stats(&self) -> Result<BackendStats, CacheError>;


    async fn cleanup_expired(&self) -> (usize, usize);

    fn get_backend_type(&self) -> BackendType;

    async fn shutdown(&self) -> Result<(), CacheError>;


    async fn execute_pipeline(&self, ops: Vec<CacheOp>) -> Result<Vec<CacheResult>, CacheError>;


    async fn bf_reserve(&self, key: &str, error_rate: f64, capacity: u32)
    -> Result<(), CacheError>;

    async fn bf_add(&self, key: &str, item: &str) -> Result<bool, CacheError>;

    async fn bf_exists(&self, key: &str, item: &str) -> Result<bool, CacheError>;

    async fn bf_mexists(&self, key: &str, items: &[String]) -> Result<Vec<bool>, CacheError>;
}

#[derive(Debug, Clone)]
pub enum CacheOp {
    Set(String, bytes::Bytes, Option<u64>),
    Del(String),
    Incr(String),
    IncrEx(String, u64),
    Expire(String, u64),
}

#[derive(Debug, Clone)]
pub enum CacheResult {
    Success,
    Value(i64),
    Deleted(bool),
    Error(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, Default)]
pub enum BackendType {
    #[default]
    DashMap,
    KeyDB,
    Redis,
    Valkey,
    Database,
}

#[derive(Debug, Clone, serde::Serialize, Default)]
pub struct BackendStats {
    pub backend_type: BackendType,
    pub key_count: u64,
    pub memory_usage: u64,
    pub hit_rate: f64,
    pub total_operations: u64,
}
