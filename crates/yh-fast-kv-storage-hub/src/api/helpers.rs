use crate::api::cache_manager::CacheManager;
use crate::error::CacheError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;


pub async fn get(key: &str) -> Result<Option<bytes::Bytes>, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.get(key).await
}

pub async fn set(key: &str, value: bytes::Bytes, ttl_secs: Option<u64>) -> Result<(), CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.set(key, value, ttl_secs).await
}

pub async fn set_nx(
    key: &str,
    value: bytes::Bytes,
    ttl_secs: Option<u64>,
) -> Result<bool, CacheError> {
    let manager = CacheManager::get().await?;
    manager
        .get_backend()
        .await
        .set_nx(key, value, ttl_secs)
        .await
}

pub async fn del(key: &str) -> Result<bool, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.del(key).await
}

pub async fn exists(key: &str) -> Result<bool, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.exists(key).await
}

pub async fn expire(key: &str, ttl_secs: u64) -> Result<bool, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.expire(key, ttl_secs).await
}

pub async fn ttl(key: &str) -> Result<Option<i64>, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.ttl(key).await
}

pub async fn incr(key: &str) -> Result<i64, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.incr(key).await
}

pub async fn incr_by(key: &str, amount: i64) -> Result<i64, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.incr_by(key, amount).await
}

pub async fn incr_ex(key: &str, ttl_secs: u64) -> Result<i64, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.incr_ex(key, ttl_secs).await
}


pub async fn hget(key: &str, field: &str) -> Result<Option<bytes::Bytes>, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.hget(key, field).await
}

pub async fn hset(
    key: &str,
    field: &str,
    value: bytes::Bytes,
    ttl_secs: Option<u64>,
) -> Result<(), CacheError> {
    let manager = CacheManager::get().await?;
    manager
        .get_backend()
        .await
        .hset(key, field, value, ttl_secs)
        .await
}

pub async fn hgetall(key: &str) -> Result<HashMap<String, bytes::Bytes>, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.hgetall(key).await
}

pub async fn hdel(key: &str, field: &str) -> Result<bool, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.hdel(key, field).await
}

pub async fn hlen(key: &str) -> Result<u64, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.hlen(key).await
}

pub async fn hexists(key: &str, field: &str) -> Result<bool, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.hexists(key, field).await
}


pub async fn get_json<T: for<'de> Deserialize<'de>>(key: &str) -> Result<Option<T>, CacheError> {
    if let Some(data) = get(key).await? {
        Ok(Some(serde_json::from_slice(&data)?))
    } else {
        Ok(None)
    }
}

pub async fn set_json<T: Serialize>(
    key: &str,
    value: &T,
    ttl_secs: Option<u64>,
) -> Result<(), CacheError> {
    let data = serde_json::to_vec(value)?;
    set(key, bytes::Bytes::from(data), ttl_secs).await
}

pub async fn set_json_nx<T: Serialize>(
    key: &str,
    value: &T,
    ttl_secs: Option<u64>,
) -> Result<bool, CacheError> {
    let data = serde_json::to_vec(value)?;
    set_nx(key, bytes::Bytes::from(data), ttl_secs).await
}


pub async fn scan_keys(prefix: &str) -> Result<Vec<String>, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.scan_keys(prefix).await
}

pub async fn mget(keys: &[String]) -> Result<Vec<Option<bytes::Bytes>>, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.mget(keys).await
}

pub async fn clear() -> Result<(), CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.clear().await
}

pub async fn get_stats() -> Result<crate::backend::BackendStats, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.stats().await
}

pub async fn reset() -> Result<(), CacheError> {
    CacheManager::reset().await
}

pub async fn execute_pipeline(
    ops: Vec<crate::backend::r#trait::CacheOp>,
) -> Result<Vec<crate::backend::r#trait::CacheResult>, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.execute_pipeline(ops).await
}

pub async fn health_check() -> Result<bool, CacheError> {
    CacheManager::health_check().await
}

pub async fn bf_reserve(key: &str, error_rate: f64, capacity: u32) -> Result<(), CacheError> {
    let manager = CacheManager::get().await?;
    manager
        .get_backend()
        .await
        .bf_reserve(key, error_rate, capacity)
        .await
}
pub async fn bf_add(key: &str, item: &str) -> Result<bool, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.bf_add(key, item).await
}
pub async fn bf_exists(key: &str, item: &str) -> Result<bool, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.bf_exists(key, item).await
}
pub async fn bf_mexists(key: &str, items: &[String]) -> Result<Vec<bool>, CacheError> {
    let manager = CacheManager::get().await?;
    manager.get_backend().await.bf_mexists(key, items).await
}
