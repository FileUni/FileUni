use crate::backend::bloom_utils::{BloomParams, get_bloom_offsets};
use crate::backend::r#trait::{CacheOp, CacheResult};
use crate::backend::{BackendStats, BackendType, CacheBackend};
use crate::error::CacheError;
use dashmap::DashMap;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::Mutex;
pub struct RedisBackend {
    _client: redis::Client,
    conn_manager: Arc<Mutex<redis::aio::ConnectionManager>>,
    key_prefix: String,
    backend_type: BackendType,
    hits: Arc<AtomicU64>,
    misses: Arc<AtomicU64>,
    ops: Arc<AtomicU64>,
    bf_params_cache: DashMap<String, BloomParams>,
}
impl RedisBackend {
    pub async fn new(
        redis_url: &str,
        key_prefix: String,
        b_type: BackendType,
    ) -> Result<Self, CacheError> {
        let client = redis::Client::open(redis_url).map_err(CacheError::RedisError)?;
        let conn_manager = client
            .get_connection_manager()
            .await
            .map_err(CacheError::RedisError)?;
        Ok(Self {
            _client: client,
            conn_manager: Arc::new(Mutex::new(conn_manager)),
            key_prefix,
            backend_type: b_type,
            hits: Arc::new(AtomicU64::new(0)),
            misses: Arc::new(AtomicU64::new(0)),
            ops: Arc::new(AtomicU64::new(0)),
            bf_params_cache: DashMap::new(),
        })
    }
    fn get_real_key(&self, key: &str) -> String {
        format!("{}{}", self.key_prefix, key)
    }
    fn record_op(&self, hit: bool) {
        self.ops.fetch_add(1, Ordering::Relaxed);
        if hit {
            self.hits.fetch_add(1, Ordering::Relaxed);
        } else {
            self.misses.fetch_add(1, Ordering::Relaxed);
        }
    }
    async fn get_bf_params(&self, key: &str) -> Result<BloomParams, CacheError> {
        if let Some(p) = self.bf_params_cache.get(key) {
            return Ok(BloomParams {
                bitmap_size: p.bitmap_size,
                num_hashes: p.num_hashes,
            });
        }

        let config_key = self.get_real_key(&format!("{}:bf_config", key));
        let mut conn = self.conn_manager.lock().await;


        let result: Vec<Option<u64>> = redis::cmd("HMGET")
            .arg(&config_key)
            .arg("m")
            .arg("k")
            .query_async(&mut *conn)
            .await?;
        if result.len() == 2 {
            let m = result.first().copied().flatten();
            let k = result.get(1).copied().flatten();
            if let (Some(m), Some(k)) = (m, k) {
                let params = BloomParams {
                    bitmap_size: m,
                    num_hashes: k as u32,
                };
                self.bf_params_cache.insert(
                    key.to_string(),
                    BloomParams {
                        bitmap_size: m,
                        num_hashes: k as u32,
                    },
                );
                Ok(params)
            } else {
                Err(CacheError::ConfigError(format!(
                    "Bloom filter config missing or invalid for key '{}'. Call bf_reserve first.",
                    key
                )))
            }
        } else {
            Err(CacheError::ConfigError(format!(
                "Bloom filter config missing for key '{}'. Call bf_reserve first.",
                key
            )))
        }
    }
}
#[async_trait::async_trait]
impl CacheBackend for RedisBackend {

    async fn bf_reserve(
        &self,
        key: &str,
        error_rate: f64,
        capacity: u32,
    ) -> Result<(), CacheError> {
        let params = BloomParams::new(capacity, error_rate);
        self.bf_params_cache.insert(
            key.to_string(),
            BloomParams {
                bitmap_size: params.bitmap_size,
                num_hashes: params.num_hashes,
            },
        );
        let config_key = self.get_real_key(&format!("{}:bf_config", key));
        let mut conn = self.conn_manager.lock().await;
        let _: () = redis::cmd("HSET")
            .arg(&config_key)
            .arg("m")
            .arg(params.bitmap_size)
            .arg("k")
            .arg(params.num_hashes)
            .query_async(&mut *conn)
            .await?;
        Ok(())
    }
    async fn bf_add(&self, key: &str, item: &str) -> Result<bool, CacheError> {
        let params = self.get_bf_params(key).await?;
        let offsets = get_bloom_offsets(item, params.bitmap_size, params.num_hashes)?;
        let r_key = self.get_real_key(key);
        let mut conn = self.conn_manager.lock().await;
        let mut pipe = redis::pipe();
        for offset in offsets {
            pipe.setbit(&r_key, offset as usize, true);
        }


        let results: Vec<bool> = pipe.query_async(&mut *conn).await?;


        let existed = results.iter().all(|&original_bit| original_bit);
        Ok(!existed)
    }
    async fn bf_exists(&self, key: &str, item: &str) -> Result<bool, CacheError> {
        let params = self.get_bf_params(key).await?;
        let offsets = get_bloom_offsets(item, params.bitmap_size, params.num_hashes)?;
        let r_key = self.get_real_key(key);
        let mut conn = self.conn_manager.lock().await;
        let mut pipe = redis::pipe();
        for offset in offsets {
            pipe.getbit(&r_key, offset as usize);
        }
        let results: Vec<bool> = pipe.query_async(&mut *conn).await?;

        Ok(results.iter().all(|&bit| bit))
    }
    async fn bf_mexists(&self, key: &str, items: &[String]) -> Result<Vec<bool>, CacheError> {
        let params = self.get_bf_params(key).await?;
        let r_key = self.get_real_key(key);
        let mut conn = self.conn_manager.lock().await;
        let mut pipe = redis::pipe();
        for item in items {
            let offsets = get_bloom_offsets(item, params.bitmap_size, params.num_hashes)?;
            for offset in offsets {
                pipe.getbit(&r_key, offset as usize);
            }
        }
        let flat_results: Vec<bool> = pipe.query_async(&mut *conn).await?;
        let mut final_results = Vec::with_capacity(items.len());
        let k = params.num_hashes as usize;
        for chunk in flat_results.chunks(k) {
            final_results.push(chunk.iter().all(|&bit| bit));
        }
        Ok(final_results)
    }
    async fn get(&self, key: &str) -> Result<Option<bytes::Bytes>, CacheError> {
        let mut conn = self.conn_manager.lock().await;
        let val: Option<bytes::Bytes> = redis::cmd("GET")
            .arg(self.get_real_key(key))
            .query_async(&mut *conn)
            .await?;
        self.record_op(val.is_some());
        Ok(val)
    }
    async fn set(
        &self,
        key: &str,
        value: bytes::Bytes,
        ttl_secs: Option<u64>,
    ) -> Result<(), CacheError> {
        let r_key = self.get_real_key(key);
        let mut conn = self.conn_manager.lock().await;
        if let Some(ttl) = ttl_secs {
            let _: () = redis::cmd("SETEX")
                .arg(&r_key)
                .arg(ttl)
                .arg(value.as_ref())
                .query_async(&mut *conn)
                .await?;
        } else {
            let _: () = redis::cmd("SET")
                .arg(&r_key)
                .arg(value.as_ref())
                .query_async(&mut *conn)
                .await?;
        }
        Ok(())
    }
    async fn set_nx(
        &self,
        key: &str,
        value: bytes::Bytes,
        ttl_secs: Option<u64>,
    ) -> Result<bool, CacheError> {
        let r_key = self.get_real_key(key);
        let mut conn = self.conn_manager.lock().await;
        let mut cmd = redis::cmd("SET");
        cmd.arg(&r_key).arg(value.as_ref()).arg("NX");
        if let Some(ttl) = ttl_secs {
            cmd.arg("EX").arg(ttl);
        }
        let result: Option<String> = cmd.query_async(&mut *conn).await?;
        Ok(result.is_some())
    }
    async fn del(&self, key: &str) -> Result<bool, CacheError> {
        let mut conn = self.conn_manager.lock().await;
        let count: i64 = redis::cmd("DEL")
            .arg(self.get_real_key(key))
            .query_async(&mut *conn)
            .await?;
        Ok(count > 0)
    }
    async fn exists(&self, key: &str) -> Result<bool, CacheError> {
        let mut conn = self.conn_manager.lock().await;
        let exists: bool = redis::cmd("EXISTS")
            .arg(self.get_real_key(key))
            .query_async(&mut *conn)
            .await?;
        Ok(exists)
    }
    async fn expire(&self, key: &str, ttl_secs: u64) -> Result<bool, CacheError> {
        let mut conn = self.conn_manager.lock().await;
        let success: bool = redis::cmd("EXPIRE")
            .arg(self.get_real_key(key))
            .arg(ttl_secs as i64)
            .query_async(&mut *conn)
            .await?;
        Ok(success)
    }
    async fn ttl(&self, key: &str) -> Result<Option<i64>, CacheError> {
        let mut conn = self.conn_manager.lock().await;
        let ttl: i64 = redis::cmd("TTL")
            .arg(self.get_real_key(key))
            .query_async(&mut *conn)
            .await?;
        Ok(if ttl >= 0 { Some(ttl) } else { None })
    }
    async fn incr(&self, key: &str) -> Result<i64, CacheError> {
        let mut conn = self.conn_manager.lock().await;
        let val: i64 = redis::cmd("INCR")
            .arg(self.get_real_key(key))
            .query_async(&mut *conn)
            .await?;
        self.record_op(true);
        Ok(val)
    }
    async fn incr_by(&self, key: &str, amount: i64) -> Result<i64, CacheError> {
        let mut conn = self.conn_manager.lock().await;
        let val: i64 = redis::cmd("INCRBY")
            .arg(self.get_real_key(key))
            .arg(amount)
            .query_async(&mut *conn)
            .await?;
        self.record_op(true);
        Ok(val)
    }
    async fn incr_ex(&self, key: &str, ttl_secs: u64) -> Result<i64, CacheError> {
        let r_key = self.get_real_key(key);
        let mut conn = self.conn_manager.lock().await;


        let script = redis::Script::new(
            r#"
            local current = redis.call('INCR', KEYS[1])
            if current == 1 then
                redis.call('EXPIRE', KEYS[1], ARGV[1])
            end
            return current
        "#,
        );
        let val: i64 = script
            .key(&r_key)
            .arg(ttl_secs)
            .invoke_async(&mut *conn)
            .await?;
        self.record_op(true);
        Ok(val)
    }
    async fn hset(
        &self,
        key: &str,
        field: &str,
        value: bytes::Bytes,
        ttl_secs: Option<u64>,
    ) -> Result<(), CacheError> {
        let r_key = self.get_real_key(key);
        let mut conn = self.conn_manager.lock().await;
        let _: () = redis::cmd("HSET")
            .arg(&r_key)
            .arg(field)
            .arg(value.as_ref())
            .query_async(&mut *conn)
            .await?;
        if let Some(ttl) = ttl_secs {
            match self.backend_type {
                BackendType::KeyDB => {
                    let _: () = redis::cmd("EXPIRMEMBER")
                        .arg(&r_key)
                        .arg(field)
                        .arg(ttl)
                        .query_async(&mut *conn)
                        .await?;
                }
                BackendType::Redis | BackendType::Valkey => {
                    let _: () = redis::cmd("HEXPIRE")
                        .arg(&r_key)
                        .arg(ttl)
                        .arg("FIELDS")
                        .arg(1)
                        .arg(field)
                        .query_async(&mut *conn)
                        .await?;
                }
                _ => {}
            }
        }
        Ok(())
    }
    async fn hget(&self, key: &str, field: &str) -> Result<Option<bytes::Bytes>, CacheError> {
        let mut conn = self.conn_manager.lock().await;
        let val: Option<bytes::Bytes> = redis::cmd("HGET")
            .arg(self.get_real_key(key))
            .arg(field)
            .query_async(&mut *conn)
            .await?;
        Ok(val)
    }
    async fn hgetall(&self, key: &str) -> Result<HashMap<String, bytes::Bytes>, CacheError> {
        let mut conn = self.conn_manager.lock().await;
        let map: HashMap<String, bytes::Bytes> = redis::cmd("HGETALL")
            .arg(self.get_real_key(key))
            .query_async(&mut *conn)
            .await?;
        Ok(map)
    }
    async fn hdel(&self, key: &str, field: &str) -> Result<bool, CacheError> {
        let mut conn = self.conn_manager.lock().await;
        let count: i64 = redis::cmd("HDEL")
            .arg(self.get_real_key(key))
            .arg(field)
            .query_async(&mut *conn)
            .await?;
        Ok(count > 0)
    }
    async fn hlen(&self, key: &str) -> Result<u64, CacheError> {
        let mut conn = self.conn_manager.lock().await;
        let len: u64 = redis::cmd("HLEN")
            .arg(self.get_real_key(key))
            .query_async(&mut *conn)
            .await?;
        Ok(len)
    }
    async fn hexists(&self, key: &str, field: &str) -> Result<bool, CacheError> {
        let mut conn = self.conn_manager.lock().await;
        let exists: bool = redis::cmd("HEXISTS")
            .arg(self.get_real_key(key))
            .arg(field)
            .query_async(&mut *conn)
            .await?;
        Ok(exists)
    }
    async fn clear(&self) -> Result<(), CacheError> {
        let pattern = format!("{}*", self.key_prefix);
        let mut conn = self.conn_manager.lock().await;
        let mut cursor: u64 = 0;
        loop {
            let (next_cursor, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg(&pattern)
                .arg("COUNT")
                .arg(100u64)
                .query_async(&mut *conn)
                .await?;
            if !keys.is_empty() {
                let _: () = redis::cmd("UNLINK")
                    .arg(keys)
                    .query_async(&mut *conn)
                    .await?;
            }
            cursor = next_cursor;
            if cursor == 0 {
                break;
            }
        }
        Ok(())
    }
    async fn scan_keys(&self, prefix: &str) -> Result<Vec<String>, CacheError> {
        let pattern = format!("{}{}", self.key_prefix, prefix);
        let mut conn = self.conn_manager.lock().await;
        let mut cursor: u64 = 0;
        let mut all_keys = Vec::new();
        loop {
            let (next_cursor, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg(format!("{}*", pattern))
                .arg("COUNT")
                .arg(100u64)
                .query_async(&mut *conn)
                .await?;
            for k in keys {
                if let Some(stripped) = k.strip_prefix(&self.key_prefix) {
                    all_keys.push(stripped.to_string());
                }
            }
            cursor = next_cursor;
            if cursor == 0 {
                break;
            }
        }
        Ok(all_keys)
    }
    async fn mget(&self, keys: &[String]) -> Result<Vec<Option<bytes::Bytes>>, CacheError> {
        if keys.is_empty() {
            return Ok(vec![]);
        }
        let mut conn = self.conn_manager.lock().await;
        let real_keys: Vec<String> = keys.iter().map(|k| self.get_real_key(k)).collect();
        let results: Vec<Option<bytes::Bytes>> = redis::cmd("MGET")
            .arg(real_keys)
            .query_async(&mut *conn)
            .await?;
        self.ops.fetch_add(keys.len() as u64, Ordering::Relaxed);
        Ok(results)
    }
    async fn stats(&self) -> Result<BackendStats, CacheError> {
        let ops = self.ops.load(Ordering::Relaxed);
        let hits = self.hits.load(Ordering::Relaxed);
        let mut conn = self.conn_manager.lock().await;
        let key_count: u64 = redis::cmd("DBSIZE")
            .query_async(&mut *conn)
            .await
            .map_err(|err| CacheError::BackendError(format!("Failed to query DBSIZE: {}", err)))?;
        Ok(BackendStats {
            backend_type: self.backend_type,
            key_count,
            memory_usage: 0,
            hit_rate: if ops > 0 {
                hits as f64 / ops as f64
            } else {
                0.0
            },
            total_operations: ops,
        })
    }
    fn get_backend_type(&self) -> BackendType {
        self.backend_type
    }
    async fn cleanup_expired(&self) -> (usize, usize) {
        (0, 0)
    }
    async fn shutdown(&self) -> Result<(), CacheError> {
        Ok(())
    }
    async fn execute_pipeline(&self, ops: Vec<CacheOp>) -> Result<Vec<CacheResult>, CacheError> {
        let mut conn = self.conn_manager.lock().await;
        let mut pipe = redis::pipe();
        for op in &ops {
            match op {
                CacheOp::Set(k, v, t) => {
                    let r_key = self.get_real_key(k);
                    if let Some(ttl) = t {
                        pipe.set_ex(r_key, v.as_ref(), *ttl);
                    } else {
                        pipe.set(r_key, v.as_ref());
                    }
                }
                CacheOp::Del(k) => {
                    pipe.del(self.get_real_key(k));
                }
                CacheOp::Incr(k) => {
                    pipe.incr(self.get_real_key(k), 1);
                }
                CacheOp::IncrEx(k, t) => {
                    let r_key = self.get_real_key(k);
                    pipe.incr(&r_key, 1).expire(&r_key, *t as i64);
                }
                CacheOp::Expire(k, t) => {
                    pipe.expire(self.get_real_key(k), *t as i64);
                }
            }
        }

        let raw_results: Vec<redis::Value> = pipe.query_async(&mut *conn).await?;

        let mut final_results = Vec::with_capacity(ops.len());
        let mut raw_idx = 0;

        for op in ops {
            match op {
                CacheOp::Set(_, _, _) => {
                    final_results.push(CacheResult::Success);
                    raw_idx += 1;
                }
                CacheOp::Del(_) => {
                    let val = match raw_results.get(raw_idx) {
                        Some(redis::Value::Int(i)) => *i > 0,
                        Some(v) => {
                            return Err(CacheError::BackendError(format!(
                                "Unexpected pipeline result for DEL at index {}: {:?}",
                                raw_idx, v
                            )));
                        }
                        None => {
                            return Err(CacheError::BackendError(format!(
                                "Missing pipeline result for DEL at index {}",
                                raw_idx
                            )));
                        }
                    };
                    final_results.push(CacheResult::Deleted(val));
                    raw_idx += 1;
                }
                CacheOp::Incr(_) => {
                    let val = match raw_results.get(raw_idx) {
                        Some(redis::Value::Int(i)) => *i,
                        Some(v) => {
                            return Err(CacheError::BackendError(format!(
                                "Unexpected pipeline result for INCR at index {}: {:?}",
                                raw_idx, v
                            )));
                        }
                        None => {
                            return Err(CacheError::BackendError(format!(
                                "Missing pipeline result for INCR at index {}",
                                raw_idx
                            )));
                        }
                    };
                    final_results.push(CacheResult::Value(val));
                    raw_idx += 1;
                }
                CacheOp::IncrEx(_, _) => {
                    let val = match raw_results.get(raw_idx) {
                        Some(redis::Value::Int(i)) => *i,
                        Some(v) => {
                            return Err(CacheError::BackendError(format!(
                                "Unexpected pipeline result for INCR_EX at index {}: {:?}",
                                raw_idx, v
                            )));
                        }
                        None => {
                            return Err(CacheError::BackendError(format!(
                                "Missing pipeline result for INCR_EX at index {}",
                                raw_idx
                            )));
                        }
                    };
                    final_results.push(CacheResult::Value(val));
                    raw_idx += 2;
                }
                CacheOp::Expire(_, _) => {
                    final_results.push(CacheResult::Success);
                    raw_idx += 1;
                }
            }
        }

        Ok(final_results)
    }
}
