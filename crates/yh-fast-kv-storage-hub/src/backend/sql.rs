use crate::backend::r#trait::{CacheOp, CacheResult};
use crate::backend::{BackendStats, BackendType, CacheBackend};
use crate::error::CacheError;
use bytes::Bytes;
use chrono::Utc;
use sea_orm::{sea_query::Expr, sea_query::Index, *};
use std::collections::HashMap;
use std::sync::Arc;
pub mod sql_entity;

pub struct SqlBackend {
    db: Arc<DatabaseConnection>,
}
impl SqlBackend {
    pub async fn new(db: Arc<DatabaseConnection>) -> Result<Self, CacheError> {
        let backend = Self { db };
        backend.init_tables().await?;
        Ok(backend)
    }
    async fn init_tables(&self) -> Result<(), CacheError> {
        let db_backend = self.db.get_database_backend();
        let schema = Schema::new(db_backend);

        let stmt_kv = schema
            .create_table_from_entity(sql_entity::kv::Entity)
            .if_not_exists()
            .to_owned();
        self.db
            .execute(db_backend.build(&stmt_kv))
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;

        let stmt_hash = schema
            .create_table_from_entity(sql_entity::hash::Entity)
            .if_not_exists()
            .to_owned();
        self.db
            .execute(db_backend.build(&stmt_hash))
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;

        let stmt_bloom = schema
            .create_table_from_entity(sql_entity::bloom::Entity)
            .if_not_exists()
            .to_owned();
        self.db
            .execute(db_backend.build(&stmt_bloom))
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;

        let kv_expiry_idx = Index::create()
            .name("idx_yh_kv_store_expiry")
            .table(sql_entity::kv::Entity)
            .col(sql_entity::kv::Column::E)
            .if_not_exists()
            .to_owned();
        let hash_expiry_idx = Index::create()
            .name("idx_yh_kv_hash_store_expiry")
            .table(sql_entity::hash::Entity)
            .col(sql_entity::hash::Column::E)
            .if_not_exists()
            .to_owned();
        let bloom_k_idx = Index::create()
            .name("idx_yh_kv_bloom_k")
            .table(sql_entity::bloom::Entity)
            .col(sql_entity::bloom::Column::K)
            .if_not_exists()
            .to_owned();
        self.db
            .execute(db_backend.build(&kv_expiry_idx))
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        self.db
            .execute(db_backend.build(&hash_expiry_idx))
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        self.db
            .execute(db_backend.build(&bloom_k_idx))
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(())
    }

    fn parse_i64_from_bytes(bytes: &[u8]) -> i64 {
        match std::str::from_utf8(bytes) {
            Ok(s) => match s.parse::<i64>() {
                Ok(v) => v,
                Err(_) => {
                    yh_console_log::yhlog(
                        "warn",
                        "Failed to parse counter value as i64 (SQL backend), defaulting to 0",
                    );
                    0
                }
            },
            Err(_) => {
                yh_console_log::yhlog(
                    "warn",
                    "Failed to parse counter value as UTF-8 (SQL backend), defaulting to 0",
                );
                0
            }
        }
    }
}
#[async_trait::async_trait]
impl CacheBackend for SqlBackend {
    async fn bf_reserve(
        &self,
        _key: &str,
        _error_rate: f64,
        _capacity: u32,
    ) -> Result<(), CacheError> {

        Ok(())
    }
    async fn bf_add(&self, key: &str, item: &str) -> Result<bool, CacheError> {
        let active_model = sql_entity::bloom::ActiveModel {
            k: Set(key.to_string()),
            v: Set(item.to_string()),
        };
        let res = sql_entity::bloom::Entity::insert(active_model)
            .on_conflict(
                sea_orm::sea_query::OnConflict::columns([
                    sql_entity::bloom::Column::K,
                    sql_entity::bloom::Column::V,
                ])
                .do_nothing()
                .to_owned(),
            )
            .exec(&*self.db)
            .await;

        match res {
            Ok(_) => Ok(true),
            Err(DbErr::RecordNotInserted) => Ok(false),
            Err(e) => Err(CacheError::Internal(e.to_string())),
        }
    }
    async fn bf_exists(&self, key: &str, item: &str) -> Result<bool, CacheError> {
        let count = sql_entity::bloom::Entity::find()
            .filter(sql_entity::bloom::Column::K.eq(key))
            .filter(sql_entity::bloom::Column::V.eq(item))
            .count(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(count > 0)
    }
    async fn bf_mexists(&self, key: &str, items: &[String]) -> Result<Vec<bool>, CacheError> {

        let items_count = items.len();
        if items_count == 0 {
            return Ok(vec![]);
        }
        let found_items = sql_entity::bloom::Entity::find()
            .filter(sql_entity::bloom::Column::K.eq(key))
            .filter(sql_entity::bloom::Column::V.is_in(items.iter().map(String::as_str)))
            .all(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        let found_set: std::collections::HashSet<String> =
            found_items.into_iter().map(|m| m.v).collect();
        Ok(items.iter().map(|item| found_set.contains(item)).collect())
    }
    async fn get(&self, key: &str) -> Result<Option<Bytes>, CacheError> {
        let now = Utc::now().timestamp();
        let item = sql_entity::kv::Entity::find_by_id(key.to_string())
            .filter(
                Condition::any()
                    .add(sql_entity::kv::Column::E.is_null())
                    .add(sql_entity::kv::Column::E.gt(now)),
            )
            .one(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(item.map(|m| Bytes::from(m.v)))
    }
    async fn set(&self, key: &str, value: Bytes, ttl_secs: Option<u64>) -> Result<(), CacheError> {
        let expires_at = ttl_secs.map(|s| Utc::now().timestamp() + s as i64);
        let active_model = sql_entity::kv::ActiveModel {
            k: Set(key.to_string()),
            v: Set(value.to_vec()),
            e: Set(expires_at),
        };
        sql_entity::kv::Entity::insert(active_model)
            .on_conflict(
                sea_orm::sea_query::OnConflict::column(sql_entity::kv::Column::K)
                    .update_columns([sql_entity::kv::Column::V, sql_entity::kv::Column::E])
                    .to_owned(),
            )
            .exec(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(())
    }
    async fn set_nx(
        &self,
        key: &str,
        value: Bytes,
        ttl_secs: Option<u64>,
    ) -> Result<bool, CacheError> {
        let expires_at = ttl_secs.map(|s| Utc::now().timestamp() + s as i64);
        let active_model = sql_entity::kv::ActiveModel {
            k: Set(key.to_string()),
            v: Set(value.to_vec()),
            e: Set(expires_at),
        };
        let res = sql_entity::kv::Entity::insert(active_model)
            .on_conflict(
                sea_orm::sea_query::OnConflict::column(sql_entity::kv::Column::K)
                    .do_nothing()
                    .to_owned(),
            )
            .exec(&*self.db)
            .await;
        match res {
            Ok(_) => Ok(true),
            Err(DbErr::RecordNotInserted) => Ok(false),
            Err(e) => Err(CacheError::Internal(e.to_string())),
        }
    }
    async fn del(&self, key: &str) -> Result<bool, CacheError> {
        let res = sql_entity::kv::Entity::delete_by_id(key.to_string())
            .exec(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(res.rows_affected > 0)
    }
    async fn exists(&self, key: &str) -> Result<bool, CacheError> {
        let now = Utc::now().timestamp();
        let count = sql_entity::kv::Entity::find_by_id(key.to_string())
            .filter(
                Condition::any()
                    .add(sql_entity::kv::Column::E.is_null())
                    .add(sql_entity::kv::Column::E.gt(now)),
            )
            .count(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(count > 0)
    }
    async fn expire(&self, key: &str, ttl_secs: u64) -> Result<bool, CacheError> {
        let expires_at = Utc::now().timestamp() + ttl_secs as i64;
        let res = sql_entity::kv::Entity::update_many()
            .col_expr(sql_entity::kv::Column::E, Expr::value(expires_at))
            .filter(sql_entity::kv::Column::K.eq(key))
            .exec(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(res.rows_affected > 0)
    }
    async fn ttl(&self, key: &str) -> Result<Option<i64>, CacheError> {
        let item = sql_entity::kv::Entity::find_by_id(key.to_string())
            .one(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        if let Some(m) = item {
            if let Some(e) = m.e {
                let now = Utc::now().timestamp();
                if e > now {
                    return Ok(Some(e - now));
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
        let txn = self
            .db
            .begin()
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        let item = sql_entity::kv::Entity::find_by_id(key.to_string())
            .one(&txn)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        let mut val: i64 = 0;
        if let Some(m) = item {
            val = Self::parse_i64_from_bytes(&m.v);
        }
        val += amount;
        let val_str = val.to_string();
        sql_entity::kv::Entity::insert(sql_entity::kv::ActiveModel {
            k: Set(key.to_string()),
            v: Set(val_str.into_bytes()),
            e: Set(None),
        })
        .on_conflict(
            sea_orm::sea_query::OnConflict::column(sql_entity::kv::Column::K)
                .update_column(sql_entity::kv::Column::V)
                .to_owned(),
        )
        .exec(&txn)
        .await
        .map_err(|e| CacheError::Internal(e.to_string()))?;
        txn.commit()
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(val)
    }
    async fn incr_ex(&self, key: &str, ttl_secs: u64) -> Result<i64, CacheError> {
        let now = Utc::now().timestamp();
        let txn = self
            .db
            .begin()
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        let item = sql_entity::kv::Entity::find_by_id(key.to_string())
            .one(&txn)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        let mut val: i64 = 0;
        let mut is_new = true;
        let mut expires_at = Some(now + ttl_secs as i64);
        if let Some(m) = item {
            if let Some(expiry) = m.e
                && now > expiry
            {
                val = 0;
            } else {
                val = Self::parse_i64_from_bytes(&m.v);
                is_new = false;
                expires_at = m.e;
            }
        }
        val += 1;
        let val_str = val.to_string();
        let final_e = if is_new {
            Some(now + ttl_secs as i64)
        } else {
            expires_at
        };
        sql_entity::kv::Entity::insert(sql_entity::kv::ActiveModel {
            k: Set(key.to_string()),
            v: Set(val_str.into_bytes()),
            e: Set(final_e),
        })
        .on_conflict(
            sea_orm::sea_query::OnConflict::column(sql_entity::kv::Column::K)
                .update_columns([sql_entity::kv::Column::V, sql_entity::kv::Column::E])
                .to_owned(),
        )
        .exec(&txn)
        .await
        .map_err(|e| CacheError::Internal(e.to_string()))?;
        txn.commit()
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(val)
    }
    async fn hset(
        &self,
        key: &str,
        field: &str,
        value: Bytes,
        ttl_secs: Option<u64>,
    ) -> Result<(), CacheError> {
        let expires_at = ttl_secs.map(|s| Utc::now().timestamp() + s as i64);
        let active_model = sql_entity::hash::ActiveModel {
            k: Set(key.to_string()),
            sk: Set(field.to_string()),
            v: Set(value.to_vec()),
            e: Set(expires_at),
        };
        sql_entity::hash::Entity::insert(active_model)
            .on_conflict(
                sea_orm::sea_query::OnConflict::columns([
                    sql_entity::hash::Column::K,
                    sql_entity::hash::Column::Sk,
                ])
                .update_columns([sql_entity::hash::Column::V, sql_entity::hash::Column::E])
                .to_owned(),
            )
            .exec(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(())
    }
    async fn hget(&self, key: &str, field: &str) -> Result<Option<Bytes>, CacheError> {
        let now = Utc::now().timestamp();
        let item = sql_entity::hash::Entity::find_by_id((key.to_string(), field.to_string()))
            .filter(
                Condition::any()
                    .add(sql_entity::hash::Column::E.is_null())
                    .add(sql_entity::hash::Column::E.gt(now)),
            )
            .one(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(item.map(|m| Bytes::from(m.v)))
    }
    async fn hgetall(&self, key: &str) -> Result<HashMap<String, Bytes>, CacheError> {
        let now = Utc::now().timestamp();
        let items = sql_entity::hash::Entity::find()
            .filter(sql_entity::hash::Column::K.eq(key))
            .filter(
                Condition::any()
                    .add(sql_entity::hash::Column::E.is_null())
                    .add(sql_entity::hash::Column::E.gt(now)),
            )
            .all(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        let mut map = HashMap::with_capacity(items.len());
        for m in items {
            map.insert(m.sk, Bytes::from(m.v));
        }
        Ok(map)
    }
    async fn hdel(&self, key: &str, field: &str) -> Result<bool, CacheError> {
        let res = sql_entity::hash::Entity::delete_by_id((key.to_string(), field.to_string()))
            .exec(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(res.rows_affected > 0)
    }
    async fn hlen(&self, key: &str) -> Result<u64, CacheError> {
        let now = Utc::now().timestamp();
        let count = sql_entity::hash::Entity::find()
            .filter(sql_entity::hash::Column::K.eq(key))
            .filter(
                Condition::any()
                    .add(sql_entity::hash::Column::E.is_null())
                    .add(sql_entity::hash::Column::E.gt(now)),
            )
            .count(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(count)
    }
    async fn hexists(&self, key: &str, field: &str) -> Result<bool, CacheError> {
        let now = Utc::now().timestamp();
        let count = sql_entity::hash::Entity::find_by_id((key.to_string(), field.to_string()))
            .filter(
                Condition::any()
                    .add(sql_entity::hash::Column::E.is_null())
                    .add(sql_entity::hash::Column::E.gt(now)),
            )
            .count(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(count > 0)
    }
    async fn clear(&self) -> Result<(), CacheError> {
        sql_entity::kv::Entity::delete_many()
            .exec(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        sql_entity::hash::Entity::delete_many()
            .exec(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(())
    }
    async fn scan_keys(&self, prefix: &str) -> Result<Vec<String>, CacheError> {
        let mut pattern = String::with_capacity(prefix.len() + 1);
        pattern.push_str(prefix);
        pattern.push('%');
        let items = sql_entity::kv::Entity::find()
            .filter(sql_entity::kv::Column::K.like(pattern))
            .all(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(items.into_iter().map(|m| m.k).collect())
    }
    async fn mget(&self, keys: &[String]) -> Result<Vec<Option<Bytes>>, CacheError> {
        if keys.is_empty() {
            return Ok(vec![]);
        }
        let now = Utc::now().timestamp();
        let items = sql_entity::kv::Entity::find()
            .filter(sql_entity::kv::Column::K.is_in(keys.iter().map(String::as_str)))
            .filter(
                Condition::any()
                    .add(sql_entity::kv::Column::E.is_null())
                    .add(sql_entity::kv::Column::E.gt(now)),
            )
            .all(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;

        let mut value_by_key: std::collections::HashMap<String, Bytes> =
            items.into_iter().map(|m| (m.k, Bytes::from(m.v))).collect();
        Ok(keys.iter().map(|key| value_by_key.remove(key)).collect())
    }
    async fn stats(&self) -> Result<BackendStats, CacheError> {
        let count = sql_entity::kv::Entity::find()
            .count(&*self.db)
            .await
            .map_err(|e| CacheError::Internal(e.to_string()))?;
        Ok(BackendStats {
            backend_type: self.get_backend_type(),
            key_count: count,
            memory_usage: 0,
            hit_rate: 0.0,
            total_operations: 0,
        })
    }
    async fn cleanup_expired(&self) -> (usize, usize) {
        let now = Utc::now().timestamp();

        let res_kv = sql_entity::kv::Entity::delete_many()
            .filter(sql_entity::kv::Column::E.is_not_null())
            .filter(sql_entity::kv::Column::E.lt(now))
            .exec(&*self.db)
            .await;
        let res_hash = sql_entity::hash::Entity::delete_many()
            .filter(sql_entity::hash::Column::E.is_not_null())
            .filter(sql_entity::hash::Column::E.lt(now))
            .exec(&*self.db)
            .await;
        let kv_count = match res_kv {
            Ok(r) => r.rows_affected as usize,
            Err(_) => 0,
        };
        let hash_count = match res_hash {
            Ok(r) => r.rows_affected as usize,
            Err(_) => 0,
        };
        (kv_count + hash_count, 0)
    }
    fn get_backend_type(&self) -> BackendType {
        BackendType::Database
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
