use crate::api::{exists, hset, mget, set};
use crate::error::Result;
use bytes::Bytes;
use std::future::Future;
use std::sync::Arc;
use yh_console_log::yhlog;

pub type HashWarmupItem = (Arc<str>, Bytes, Option<u64>);

pub type StringWarmupItem = (Arc<str>, Bytes, Option<u64>);

pub async fn smart_warmup_hash<F, Fut>(cache_key: &str, loader: F) -> Result<usize>
where
    F: FnOnce() -> Fut,
    Fut: Future<
        Output = std::result::Result<Vec<HashWarmupItem>, Box<dyn std::error::Error + Send + Sync>>,
    >,
{
    if exists(cache_key).await? {
        yhlog(
            "info",
            &format!(
                "[Warmup] Cache key '{}' is already warm. Skipping.",
                cache_key
            ),
        );
        return Ok(0);
    }
    yhlog(
        "info",
        &format!(
            "[Warmup] Cache key '{}' missing. Loading from database...",
            cache_key
        ),
    );
    let items = loader()
        .await
        .map_err(|e| crate::error::CacheError::BackendError(e.to_string()))?;
    let count = items.len();
    for (field, value, ttl) in items {
        hset(cache_key, field.as_ref(), value, ttl).await?;
    }
    yhlog(
        "info",
        &format!(
            "[Warmup] Warm-up successful for '{}'. Items: {}.",
            cache_key, count
        ),
    );
    Ok(count)
}

pub async fn smart_warmup_strings<F, Fut>(keys_to_check: Vec<String>, loader: F) -> Result<usize>
where
    F: FnOnce(Vec<String>) -> Fut,
    Fut: Future<
        Output = std::result::Result<
            Vec<StringWarmupItem>,
            Box<dyn std::error::Error + Send + Sync>,
        >,
    >,
{
    if keys_to_check.is_empty() {
        return Ok(0);
    }

    let cache_hits = mget(&keys_to_check).await?;
    let mut missing_keys = Vec::new();
    for (key, val) in keys_to_check.into_iter().zip(cache_hits) {
        if val.is_none() {
            missing_keys.push(key);
        }
    }
    if missing_keys.is_empty() {
        yhlog("info", "[Warmup] All keys are already warm.");
        return Ok(0);
    }
    yhlog(
        "info",
        &format!(
            "[Warmup] {} keys missing. Triggering loader...",
            missing_keys.len()
        ),
    );

    let items = loader(missing_keys)
        .await
        .map_err(|e| crate::error::CacheError::BackendError(e.to_string()))?;
    let count = items.len();
    for (key, value, ttl) in items {
        set(key.as_ref(), value, ttl).await?;
    }
    Ok(count)
}
