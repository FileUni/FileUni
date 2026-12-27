use crate::backend::r#trait::{CacheOp, CacheResult};
use crate::backend::{BackendStats, BackendType, CacheBackend};
use crate::error::CacheError;
use bloomfilter::Bloom;
use bytes::Bytes;
use dashmap::DashMap;
use dashmap::DashSet;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::time::{Duration, Instant};
struct CacheEntry {
    value: Bytes,
    expires_at: Option<Instant>,
    size: usize,
}
pub struct DashMapBackend {
    map: DashMap<Arc<str>, CacheEntry>,

    hash_map: DashMap<Arc<str>, DashMap<Arc<str>, CacheEntry>>,

    prefix_indexes: DashMap<Arc<str>, DashSet<Arc<str>>>,

    bloom_filters: DashMap<String, Bloom<u64>>,
    max_bytes: usize,
    _upper_limit_ratio: f64,
    current_bytes: AtomicUsize,
    indexed_prefixes: Vec<Arc<str>>,
}
impl DashMapBackend {


    pub fn new(max_bytes: usize, upper_limit_ratio: f64, indexed_prefixes: Vec<String>) -> Self {
        let prefixes = indexed_prefixes.into_iter().map(|s| s.into()).collect();
        Self {
            map: DashMap::new(),
            hash_map: DashMap::new(),
            bloom_filters: DashMap::new(),
            prefix_indexes: DashMap::new(),
            max_bytes,
            _upper_limit_ratio: upper_limit_ratio,
            current_bytes: AtomicUsize::new(0),
            indexed_prefixes: prefixes,
        }
    }

    fn estimate_size(key: &str, value_len: usize) -> usize {

        key.len() + value_len + 96
    }

    fn check_memory_limit(&self, additional_bytes: usize) -> Result<(), CacheError> {
        if self.max_bytes > 0 {
            let current = self.current_bytes.load(Ordering::Relaxed);
            if current + additional_bytes > self.max_bytes {
                return Err(CacheError::MemoryLimitExceeded(format!(
                    "Current: {}, New: {}, Limit: {}",
                    current, additional_bytes, self.max_bytes
                )));
            }
        }
        Ok(())
    }

    fn remove_from_index(&self, key: &str) {
        for prefix in &self.indexed_prefixes {
            if !key.starts_with(prefix.as_ref()) {
                continue;
            }
            if let Some(set) = self.prefix_indexes.get(prefix.as_ref()) {
                set.remove(key);
            }
        }
    }

    #[inline]
    fn bloom_item_key(item: &str) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        item.hash(&mut hasher);
        hasher.finish()
    }
}
#[async_trait::async_trait]
impl CacheBackend for DashMapBackend {

    async fn bf_reserve(
        &self,
        key: &str,
        error_rate: f64,
        capacity: u32,
    ) -> Result<(), CacheError> {
        let bloom = Bloom::new_for_fp_rate(capacity as usize, error_rate)
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        self.bloom_filters.insert(key.to_string(), bloom);
        Ok(())
    }
    async fn bf_add(&self, key: &str, item: &str) -> Result<bool, CacheError> {
        let mut bloom = match self.bloom_filters.entry(key.to_string()) {
            dashmap::Entry::Occupied(e) => e.into_ref(),
            dashmap::Entry::Vacant(e) => {
                let bloom = Bloom::new_for_fp_rate(100_000, 0.01).map_err(|e| {
                    CacheError::Internal(format!("Failed to create default Bloom filter: {}", e))
                })?;
                e.insert(bloom)
            }
        };
        let item_key = Self::bloom_item_key(item);
        if bloom.check(&item_key) {
            return Ok(false);
        }
        bloom.set(&item_key);
        Ok(true)
    }
    async fn bf_exists(&self, key: &str, item: &str) -> Result<bool, CacheError> {
        if let Some(bloom) = self.bloom_filters.get(key) {
            let item_key = Self::bloom_item_key(item);
            return Ok(bloom.check(&item_key));
        }
        Ok(false)
    }
    async fn bf_mexists(&self, key: &str, items: &[String]) -> Result<Vec<bool>, CacheError> {
        if let Some(bloom) = self.bloom_filters.get(key) {
            let mut results = Vec::with_capacity(items.len());
            for item in items {
                let item_key = Self::bloom_item_key(item);
                results.push(bloom.check(&item_key));
            }
            Ok(results)
        } else {
            Ok(vec![false; items.len()])
        }
    }
    async fn get(&self, key: &str) -> Result<Option<Bytes>, CacheError> {
        if let Some(entry) = self.map.get(key) {
            if let Some(expires) = entry.expires_at
                && Instant::now() > expires
            {
                let size = entry.size;
                drop(entry);
                if self.map.remove(key).is_some() {
                    self.current_bytes.fetch_sub(size, Ordering::Relaxed);
                    self.remove_from_index(key);
                }
                return Ok(None);
            }
            return Ok(Some(entry.value.slice(..)));
        }
        Ok(None)
    }
    async fn set(&self, key: &str, value: Bytes, ttl_secs: Option<u64>) -> Result<(), CacheError> {
        let size = Self::estimate_size(key, value.len());
        let expires_at = ttl_secs.map(|s| Instant::now() + Duration::from_secs(s));
        let key_arc: Arc<str> = key.into();

        let old_size = match self.map.get(key) {
            Some(e) => e.size,
            None => 0,
        };
        if size > old_size {
            self.check_memory_limit(size - old_size)?;
        }
        if let Some(old) = self.map.insert(
            Arc::clone(&key_arc),
            CacheEntry {
                value,
                expires_at,
                size,
            },
        ) {
            self.current_bytes.fetch_sub(old.size, Ordering::Relaxed);
        }
        self.current_bytes.fetch_add(size, Ordering::Relaxed);

        for prefix in &self.indexed_prefixes {
            if key.starts_with(prefix.as_ref()) {
                self.prefix_indexes
                    .entry(Arc::clone(prefix))
                    .or_default()
                    .insert(Arc::clone(&key_arc));
            }
        }
        Ok(())
    }
    async fn set_nx(
        &self,
        key: &str,
        value: Bytes,
        ttl_secs: Option<u64>,
    ) -> Result<bool, CacheError> {
        let size = Self::estimate_size(key, value.len());
        let now = Instant::now();
        let expires_at = ttl_secs.map(|s| now + Duration::from_secs(s));
        let key_arc: Arc<str> = key.into();
        use dashmap::Entry;
        match self.map.entry(Arc::clone(&key_arc)) {
            Entry::Occupied(entry) => {
                if let Some(exp) = entry.get().expires_at
                    && now > exp
                {
                    let old_size = entry.get().size;
                    if size > old_size {
                        self.check_memory_limit(size - old_size)?;
                    }

                    let mut entry_mut = entry.into_ref();
                    entry_mut.value = value;
                    entry_mut.expires_at = expires_at;
                    entry_mut.size = size;
                    self.current_bytes.fetch_sub(old_size, Ordering::Relaxed);
                    self.current_bytes.fetch_add(size, Ordering::Relaxed);
                    for prefix in &self.indexed_prefixes {
                        if key.starts_with(prefix.as_ref()) {
                            self.prefix_indexes
                                .entry(Arc::clone(prefix))
                                .or_default()
                                .insert(Arc::clone(&key_arc));
                        }
                    }
                    Ok(true)
                } else {
                    Ok(false)
                }
            }
            Entry::Vacant(entry) => {
                self.check_memory_limit(size)?;
                entry.insert(CacheEntry {
                    value,
                    expires_at,
                    size,
                });
                self.current_bytes.fetch_add(size, Ordering::Relaxed);
                for prefix in &self.indexed_prefixes {
                    if key.starts_with(prefix.as_ref()) {
                        self.prefix_indexes
                            .entry(Arc::clone(prefix))
                            .or_default()
                            .insert(Arc::clone(&key_arc));
                    }
                }
                Ok(true)
            }
        }
    }
    async fn del(&self, key: &str) -> Result<bool, CacheError> {
        self.remove_from_index(key);
        if let Some((_, old)) = self.map.remove(key) {
            self.current_bytes.fetch_sub(old.size, Ordering::Relaxed);
            return Ok(true);
        }
        Ok(false)
    }
    async fn exists(&self, key: &str) -> Result<bool, CacheError> {
        Ok(self.map.contains_key(key))
    }
    async fn expire(&self, key: &str, ttl_secs: u64) -> Result<bool, CacheError> {
        if let Some(mut entry) = self.map.get_mut(key) {
            entry.expires_at = Some(Instant::now() + Duration::from_secs(ttl_secs));
            return Ok(true);
        }
        Ok(false)
    }
    async fn ttl(&self, key: &str) -> Result<Option<i64>, CacheError> {
        if let Some(entry) = self.map.get(key) {
            if let Some(expires) = entry.expires_at {
                let now = Instant::now();
                if expires > now {
                    return Ok(Some((expires - now).as_secs() as i64));
                }
                return Ok(None);
            }
            return Ok(Some(-1));
        }
        Ok(None)
    }
    async fn incr(&self, key: &str) -> Result<i64, CacheError> {
        self.incr_by(key, 1).await
    }
    async fn incr_by(&self, key: &str, amount: i64) -> Result<i64, CacheError> {
        let key_arc: Arc<str> = key.into();
        let mut entry = self.map.entry(key_arc).or_insert_with(|| {
            let val_str = "0";
            let size = Self::estimate_size(key, val_str.len());

            self.current_bytes.fetch_add(size, Ordering::Relaxed);
            CacheEntry {
                value: bytes::Bytes::from(val_str),
                expires_at: None,
                size,
            }
        });
        let s = std::str::from_utf8(entry.value.as_ref()).map_err(|err| {
            CacheError::BackendError(format!(
                "Invalid integer encoding for key '{}': {}",
                key, err
            ))
        })?;
        let mut val = s.parse::<i64>().map_err(|err| {
            CacheError::BackendError(format!("Invalid integer value for key '{}': {}", key, err))
        })?;
        let old_size = entry.size;
        val += amount;
        let val_str = val.to_string();
        let new_size = Self::estimate_size(key, val_str.len());
        if new_size > old_size {
            self.check_memory_limit(new_size - old_size)?;
        }

        entry.value = bytes::Bytes::from(val_str);
        entry.size = new_size;

        if new_size > old_size {
            self.current_bytes
                .fetch_add(new_size - old_size, Ordering::Relaxed);
        } else {
            self.current_bytes
                .fetch_sub(old_size - new_size, Ordering::Relaxed);
        }

        Ok(val)
    }
    async fn incr_ex(&self, key: &str, ttl_secs: u64) -> Result<i64, CacheError> {
        let now = Instant::now();
        let expires_at = Some(now + Duration::from_secs(ttl_secs));
        let key_arc: Arc<str> = key.into();
        let mut entry = self.map.entry(key_arc).or_insert_with(|| {
            let val_str = "0";
            let size = Self::estimate_size(key, val_str.len());
            self.current_bytes.fetch_add(size, Ordering::Relaxed);
            CacheEntry {
                value: bytes::Bytes::from(val_str),
                expires_at,
                size,
            }
        });
        if let Some(exp) = entry.expires_at
            && now > exp
        {
            let old_size = entry.size;
            let val_str = "0";
            let new_size = Self::estimate_size(key, val_str.len());
            entry.value = bytes::Bytes::from(val_str);
            entry.expires_at = expires_at;
            entry.size = new_size;

            if new_size > old_size {
                self.current_bytes
                    .fetch_add(new_size - old_size, Ordering::Relaxed);
            } else {
                self.current_bytes
                    .fetch_sub(old_size - new_size, Ordering::Relaxed);
            }
        }
        let s = std::str::from_utf8(entry.value.as_ref()).map_err(|err| {
            CacheError::BackendError(format!(
                "Invalid integer encoding for key '{}': {}",
                key, err
            ))
        })?;
        let mut val = s.parse::<i64>().map_err(|err| {
            CacheError::BackendError(format!("Invalid integer value for key '{}': {}", key, err))
        })?;
        let old_size = entry.size;
        val += 1;
        let val_str = val.to_string();
        let new_size = Self::estimate_size(key, val_str.len());
        if new_size > old_size {
            self.check_memory_limit(new_size - old_size)?;
        }

        entry.value = bytes::Bytes::from(val_str);
        entry.size = new_size;
        if new_size > old_size {
            self.current_bytes
                .fetch_add(new_size - old_size, Ordering::Relaxed);
        } else {
            self.current_bytes
                .fetch_sub(old_size - new_size, Ordering::Relaxed);
        }
        Ok(val)
    }
    async fn hset(
        &self,
        key: &str,
        field: &str,
        value: Bytes,
        ttl_secs: Option<u64>,
    ) -> Result<(), CacheError> {
        let size = Self::estimate_size(field, value.len());

        let key_arc: Arc<str> = key.into();
        let field_arc: Arc<str> = field.into();
        let fields = self.hash_map.entry(key_arc).or_default();
        let old_size = match fields.get(field) {
            Some(e) => e.size,
            None => 0,
        };

        if size > old_size {
            self.check_memory_limit(size - old_size)?;
        }
        let expires_at = ttl_secs.map(|s| Instant::now() + Duration::from_secs(s));
        let entry = CacheEntry {
            value,
            expires_at,
            size,
        };
        if let Some(old) = fields.insert(field_arc, entry) {
            self.current_bytes.fetch_sub(old.size, Ordering::Relaxed);
        }
        self.current_bytes.fetch_add(size, Ordering::Relaxed);
        Ok(())
    }
    async fn hget(&self, key: &str, field: &str) -> Result<Option<Bytes>, CacheError> {
        if let Some(fields) = self.hash_map.get(key)
            && let Some(entry) = fields.get(field)
        {
            if let Some(expires) = entry.expires_at
                && Instant::now() > expires
            {
                let size = entry.size;
                drop(entry);
                if fields.remove(field).is_some() {
                    self.current_bytes.fetch_sub(size, Ordering::Relaxed);
                }
                return Ok(None);
            }
            return Ok(Some(entry.value.slice(..)));
        }
        Ok(None)
    }
    async fn hgetall(&self, key: &str) -> Result<HashMap<String, Bytes>, CacheError> {
        let mut result = HashMap::new();
        if let Some(fields) = self.hash_map.get(key) {
            result = HashMap::with_capacity(fields.len());
            let now = Instant::now();
            for entry in fields.iter() {
                if let Some(expires) = entry.value().expires_at
                    && now > expires
                {
                    continue;
                }
                result.insert(entry.key().to_string(), entry.value().value.slice(..));
            }
        }
        Ok(result)
    }
    async fn hdel(&self, key: &str, field: &str) -> Result<bool, CacheError> {
        if let Some(fields) = self.hash_map.get(key)
            && let Some((_, old)) = fields.remove(field)
        {
            self.current_bytes.fetch_sub(old.size, Ordering::Relaxed);
            return Ok(true);
        }
        Ok(false)
    }
    async fn hlen(&self, key: &str) -> Result<u64, CacheError> {
        if let Some(fields) = self.hash_map.get(key) {
            return Ok(fields.len() as u64);
        }
        Ok(0)
    }
    async fn hexists(&self, key: &str, field: &str) -> Result<bool, CacheError> {
        if let Some(fields) = self.hash_map.get(key)
            && let Some(entry) = fields.get(field)
        {
            if let Some(expires) = entry.expires_at
                && Instant::now() > expires
            {

                return Ok(false);
            }
            return Ok(true);
        }
        Ok(false)
    }
    async fn clear(&self) -> Result<(), CacheError> {
        self.map.clear();
        self.hash_map.clear();
        self.prefix_indexes.clear();
        self.bloom_filters.clear();
        self.current_bytes.store(0, Ordering::Relaxed);
        Ok(())
    }
    async fn scan_keys(&self, prefix: &str) -> Result<Vec<String>, CacheError> {

        if let Some(index_set) = self.prefix_indexes.get(prefix) {
            let mut keys = Vec::with_capacity(index_set.len());
            let now = Instant::now();
            for entry in index_set.iter() {
                let key = entry.key();

                if let Some(val_entry) = self.map.get(key.as_ref()) {
                    if let Some(exp) = val_entry.expires_at
                        && now > exp
                    {
                        continue;
                    }
                    keys.push(key.to_string());
                }
            }
            return Ok(keys);
        }

        let now = Instant::now();
        let mut keys = Vec::with_capacity(self.map.len());
        for entry in self.map.iter() {
            if !entry.key().starts_with(prefix) {
                continue;
            }
            if let Some(exp) = entry.value().expires_at
                && now > exp
            {
                continue;
            }
            keys.push(entry.key().to_string());
        }
        Ok(keys)
    }
    async fn mget(&self, keys: &[String]) -> Result<Vec<Option<Bytes>>, CacheError> {
        let mut results = Vec::with_capacity(keys.len());
        let now = Instant::now();
        let mut expired = Vec::new();
        for key in keys {
            if let Some(entry) = self.map.get(key.as_str()) {
                if let Some(expires) = entry.expires_at
                    && now > expires
                {
                    let size = entry.size;
                    drop(entry);
                    expired.push((key.as_str(), size));
                    results.push(None);
                    continue;
                }
                results.push(Some(entry.value.slice(..)));
            } else {
                results.push(None);
            }
        }
        for (key, size) in expired {
            if self.map.remove(key).is_some() {
                self.current_bytes.fetch_sub(size, Ordering::Relaxed);
                self.remove_from_index(key);
            }
        }
        Ok(results)
    }
    async fn stats(&self) -> Result<BackendStats, CacheError> {
        Ok(BackendStats {
            backend_type: BackendType::DashMap,
            key_count: self.map.len() as u64,
            memory_usage: self.current_bytes.load(Ordering::Relaxed) as u64,
            hit_rate: 0.0,
            total_operations: 0,
        })
    }
    async fn cleanup_expired(&self) -> (usize, usize) {
        let mut count = 0;
        let mut freed_bytes = 0;
        let now = Instant::now();

        self.map.retain(|k, v| {
            if let Some(exp) = v.expires_at
                && exp < now
            {
                count += 1;
                freed_bytes += v.size;
                self.remove_from_index(k.as_ref());
                return false;
            }
            true
        });

        for mut entry in self.hash_map.iter_mut() {
            let fields = entry.value_mut();
            fields.retain(|_, v| {
                if let Some(exp) = v.expires_at
                    && exp < now
                {
                    count += 1;
                    freed_bytes += v.size;
                    return false;
                }
                true
            });
        }
        self.current_bytes.fetch_sub(freed_bytes, Ordering::Relaxed);
        (count, freed_bytes)
    }
    fn get_backend_type(&self) -> BackendType {
        BackendType::DashMap
    }
    async fn shutdown(&self) -> Result<(), CacheError> {
        Ok(())
    }
    async fn execute_pipeline(&self, ops: Vec<CacheOp>) -> Result<Vec<CacheResult>, CacheError> {
        let mut results = Vec::with_capacity(ops.len());
        for op in ops {
            match op {
                CacheOp::Set(k, v, t) => {
                    self.set(&k, v, t).await?;
                    results.push(CacheResult::Success);
                }
                CacheOp::Del(k) => {
                    let d = self.del(&k).await?;
                    results.push(CacheResult::Deleted(d));
                }
                CacheOp::Incr(k) => {
                    let v = self.incr(&k).await?;
                    results.push(CacheResult::Value(v));
                }
                CacheOp::IncrEx(k, t) => {
                    let v = self.incr_ex(&k, t).await?;
                    results.push(CacheResult::Value(v));
                }
                CacheOp::Expire(k, t) => {
                    self.expire(&k, t).await?;
                    results.push(CacheResult::Success);
                }
            }
        }
        Ok(results)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    #[tokio::test]
    async fn test_dashmap_expiration() -> Result<(), Box<dyn std::error::Error>> {
        let backend = DashMapBackend::new(1024, 0.8, vec![]);
        let key = "ttl_test";
        let val = Bytes::from_static(b"expired_me");

        backend
            .set(key, Bytes::from_static(b"expired_me"), Some(1))
            .await?;
        let got = backend.get(key).await?;
        assert_eq!(got, Some(val));

        tokio::time::sleep(Duration::from_millis(1100)).await;

        let expired = backend.get(key).await?;
        assert_eq!(expired, None);
        let exists = backend.exists(key).await?;
        assert!(!exists);
        Ok(())
    }
    #[tokio::test]
    async fn test_dashmap_memory_limit() -> Result<(), Box<dyn std::error::Error>> {
        let limit = 200;
        let backend = DashMapBackend::new(limit, 0.8, vec![]);

        let key = "k1";
        let large_value = "v1".repeat(50);

        backend
            .set(key, Bytes::copy_from_slice(large_value.as_bytes()), None)
            .await?;

        let res = backend
            .set("k2", Bytes::copy_from_slice(large_value.as_bytes()), None)
            .await;
        assert!(matches!(res, Err(CacheError::MemoryLimitExceeded(_))));

        backend.set(key, Bytes::from("small"), None).await?;

        backend.del(key).await?;
        backend
            .set("k3", Bytes::copy_from_slice(large_value.as_bytes()), None)
            .await?;
        Ok(())
    }
    #[tokio::test]
    async fn test_dashmap_hash_ops() -> Result<(), Box<dyn std::error::Error>> {
        let backend = DashMapBackend::new(1024, 0.8, vec![]);
        let key = "hash_key";
        backend.hset(key, "f1", Bytes::from("v1"), None).await?;
        backend.hset(key, "f2", Bytes::from("v2"), None).await?;
        let len = backend.hlen(key).await?;
        assert_eq!(len, 2);
        let all = backend.hgetall(key).await?;
        let f1 = all.get("f1").ok_or("missing f1")?;
        assert_eq!(f1, &Bytes::from("v1"));
        backend.hdel(key, "f1").await?;
        let len = backend.hlen(key).await?;
        assert_eq!(len, 1);
        Ok(())
    }
}
