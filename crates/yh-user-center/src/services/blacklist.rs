use crate::models::{BlacklistActiveModel, BlacklistColumn, BlacklistEntity, BlacklistItem};
use async_trait::async_trait;
use bytes::Bytes;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, Set,
};
use std::sync::Arc;
use yh_console_log::yhlog;
use yh_database::{DbPool, DbResult};
use yh_fast_kv_storage_hub::api::{hdel, hexists, hset};
use yh_fast_kv_storage_hub::sync_manager::CacheSync;
const GLOBAL_BLACKLIST_KEY: &str = "global_blacklist";
const HIGH_RISK_LIST_KEY: &str = "high_risk_list";
pub struct BlacklistService;

pub struct BlacklistCacheSyncer(pub Arc<DbPool>);
#[async_trait]
impl CacheSync for BlacklistCacheSyncer {
    type Source = BlacklistItem;
    fn cache_key(&self) -> String {
        GLOBAL_BLACKLIST_KEY.to_string()
    }
    async fn load_from_db(
        &self,
    ) -> std::result::Result<Vec<Self::Source>, Box<dyn std::error::Error + Send + Sync>> {
        let now = chrono::Utc::now();
        let active_items = BlacklistEntity::find()
            .filter(BlacklistColumn::GuardType.eq("blacklist"))
            .filter(
                sea_orm::Condition::any()
                    .add(BlacklistColumn::ExpiresAt.is_null())
                    .add(BlacklistColumn::ExpiresAt.gt(now)),
            )
            .all(self.0.as_ref())
            .await?;
        Ok(active_items)
    }
    fn to_cache_item(&self, item: Self::Source) -> (Arc<str>, Bytes, Option<u64>) {
        let field = BlacklistService::make_field(&item.blacklist_type, &item.value);
        let now = chrono::Utc::now();
        let ttl_secs = if let Some(exp) = item.expires_at {
            let duration = exp.signed_duration_since(now);
            if duration.num_seconds() > 0 {
                Some(duration.num_seconds() as u64)
            } else {
                Some(1)
            }
        } else {
            None
        };
        let blacklist_info = serde_json::json!({
            "type": item.blacklist_type,
            "value": item.value,
            "created_by": item.created_by,
            "created_at": item.created_at,
            "reason": item.reason.as_deref().unwrap_or(""),
            "expires_at": item.expires_at
        });
        let bytes = match serde_json::to_vec(&blacklist_info) {
            Ok(v) => Bytes::from(v),
            Err(e) => {
                yhlog(
                    "error",
                    &format!("Failed to serialize blacklist info: {}", e),
                );
                Bytes::new()
            }
        };
        (field.into(), bytes, ttl_secs)
    }
}

pub struct HighRiskCacheSyncer(pub Arc<DbPool>);
#[async_trait]
impl CacheSync for HighRiskCacheSyncer {
    type Source = BlacklistItem;
    fn cache_key(&self) -> String {
        HIGH_RISK_LIST_KEY.to_string()
    }
    async fn load_from_db(
        &self,
    ) -> std::result::Result<Vec<Self::Source>, Box<dyn std::error::Error + Send + Sync>> {
        let now = chrono::Utc::now();
        let active_items = BlacklistEntity::find()
            .filter(BlacklistColumn::GuardType.eq("high_risk"))
            .filter(
                sea_orm::Condition::any()
                    .add(BlacklistColumn::ExpiresAt.is_null())
                    .add(BlacklistColumn::ExpiresAt.gt(now)),
            )
            .all(self.0.as_ref())
            .await?;
        Ok(active_items)
    }
    fn to_cache_item(&self, item: Self::Source) -> (Arc<str>, Bytes, Option<u64>) {
        let field = BlacklistService::make_field(&item.blacklist_type, &item.value);
        let now = chrono::Utc::now();
        let ttl_secs = if let Some(exp) = item.expires_at {
            let duration = exp.signed_duration_since(now);
            if duration.num_seconds() > 0 {
                Some(duration.num_seconds() as u64)
            } else {
                Some(1)
            }
        } else {
            None
        };
        let info = serde_json::json!({
            "type": item.blacklist_type,
            "value": item.value,
            "created_by": item.created_by,
            "created_at": item.created_at,
            "reason": item.reason.as_deref().unwrap_or(""),
            "expires_at": item.expires_at
        });
        let bytes = match serde_json::to_vec(&info) {
            Ok(v) => Bytes::from(v),
            Err(e) => {
                yhlog(
                    "error",
                    &format!("Failed to serialize high risk info: {}", e),
                );
                Bytes::new()
            }
        };
        (field.into(), bytes, ttl_secs)
    }
}
impl BlacklistService {

    pub(crate) fn make_field(blacklist_type: &str, value: &str) -> String {
        format!("{}:{}", blacklist_type, value)
    }

    pub async fn add_to_blacklist(
        db: &impl ConnectionTrait,
        guard_type: &str,
        blacklist_type: &str,
        value: &str,
        created_by: i64,
        reason: Option<&str>,
        expires_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    ) -> DbResult<bool> {
        let g_type_arc: Arc<str> = guard_type.into();
        let b_type_arc: Arc<str> = blacklist_type.into();
        let val_arc: Arc<str> = value.into();
        let reason_arc: Option<Arc<str>> = reason.map(|s| s.into());

        let g_type_for_cache = Arc::clone(&g_type_arc);
        let b_type_for_cache = Arc::clone(&b_type_arc);
        let val_for_cache = Arc::clone(&val_arc);
        let reason_for_cache = reason_arc.as_ref().map(Arc::clone);

        let result = yh_fast_kv_storage_hub::consistency::write_through(
            "add_blacklist",
            || async {
                let now = chrono::Utc::now();
                let active_model = BlacklistActiveModel {
                    guard_type: Set(g_type_arc.to_string()),
                    blacklist_type: Set(b_type_arc.to_string()),
                    value: Set(val_arc.to_string()),
                    created_by: Set(created_by),
                    created_at: Set(now.into()),
                    reason: Set(reason_arc.as_ref().map(|s| s.to_string())),
                    expires_at: Set(expires_at),
                    ..Default::default()
                };
                let exists = BlacklistEntity::find()
                    .filter(BlacklistColumn::GuardType.eq(g_type_arc.as_ref()))
                    .filter(BlacklistColumn::BlacklistType.eq(b_type_arc.as_ref()))
                    .filter(BlacklistColumn::Value.eq(val_arc.as_ref()))
                    .one(db)
                    .await?;
                if exists.is_none() {
                    active_model.insert(db).await?;
                }
                Ok(true)
            },
            move || {
                let g_type = Arc::clone(&g_type_for_cache);
                let b_type = Arc::clone(&b_type_for_cache);
                let val = Arc::clone(&val_for_cache);
                let reason = reason_for_cache.as_ref().map(Arc::clone);
                async move {
                    let cache_key = if g_type.as_ref() == "high_risk" {
                        HIGH_RISK_LIST_KEY
                    } else {
                        GLOBAL_BLACKLIST_KEY
                    };
                    let field = Self::make_field(&b_type, &val);
                    let now = chrono::Utc::now();
                    let ttl_secs = if let Some(exp) = expires_at {
                        let duration = exp.signed_duration_since(now);
                        if duration.num_seconds() > 0 {
                            Some(duration.num_seconds() as u64)
                        } else {
                            Some(1)
                        }
                    } else {
                        None
                    };
                    let info = serde_json::json!({
                        "type": b_type.as_ref(),
                        "value": val.as_ref(),
                        "created_by": created_by,
                        "created_at": now,
                        "reason": reason.as_deref().unwrap_or(""),
                        "expires_at": expires_at
                    });
                    let info_bytes = match serde_json::to_vec(&info) {
                        Ok(v) => v,
                        Err(e) => {
                            yhlog(
                                "error",
                                &format!(
                                    "Failed to serialize blacklist info in add_to_blacklist: {}",
                                    e
                                ),
                            );
                            Vec::new()
                        }
                    };
                    hset(cache_key, &field, info_bytes.into(), ttl_secs)
                        .await
                        .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync>)?;
                    yhlog(
                        "info",
                        &format!(
                            "Added to global {} cache: {} (TTL: {:?})",
                            g_type, field, ttl_secs
                        ),
                    );
                    Ok(())
                }
            },
        )
        .await;
        result.map_err(|e| sea_orm::DbErr::Custom(e.to_string()))
    }

    pub async fn remove_from_blacklist(
        db: &impl ConnectionTrait,
        guard_type: &str,
        blacklist_type: &str,
        value: &str,
    ) -> DbResult<bool> {
        let g_type_arc: Arc<str> = guard_type.into();
        let b_type_arc: Arc<str> = blacklist_type.into();
        let val_arc: Arc<str> = value.into();
        let g_type_for_cache = Arc::clone(&g_type_arc);
        let b_type_for_cache = Arc::clone(&b_type_arc);
        let val_for_cache = Arc::clone(&val_arc);
        let result = yh_fast_kv_storage_hub::consistency::cache_evict(
            "remove_blacklist",
            || async {
                let res = BlacklistEntity::delete_many()
                    .filter(BlacklistColumn::GuardType.eq(g_type_arc.as_ref()))
                    .filter(BlacklistColumn::BlacklistType.eq(b_type_arc.as_ref()))
                    .filter(BlacklistColumn::Value.eq(val_arc.as_ref()))
                    .exec(db)
                    .await?;
                Ok(res.rows_affected > 0)
            },
            move || {
                let g_type = Arc::clone(&g_type_for_cache);
                let b_type = Arc::clone(&b_type_for_cache);
                let val = Arc::clone(&val_for_cache);
                async move {
                    let cache_key = if g_type.as_ref() == "high_risk" {
                        HIGH_RISK_LIST_KEY
                    } else {
                        GLOBAL_BLACKLIST_KEY
                    };
                    let field = Self::make_field(&b_type, &val);
                    let _ = hdel(cache_key, &field)
                        .await
                        .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync>)?;
                    yhlog(
                        "info",
                        &format!("Removed from global {} cache: {}", g_type, field),
                    );
                    Ok(())
                }
            },
        )
        .await;
        match result {
            Ok(v) => Ok(v),
            Err(e) => Err(sea_orm::DbErr::Custom(e.to_string())),
        }
    }

    pub async fn sync_db_to_cache(db: Arc<DbPool>) -> DbResult<usize> {
        let syncer1 = BlacklistCacheSyncer(Arc::clone(&db));
        let count1 = syncer1
            .warmup()
            .await
            .map_err(|e| sea_orm::DbErr::Custom(format!("Blacklist warm-up failed: {}", e)))?;
        let syncer2 = HighRiskCacheSyncer(db);
        let count2 = syncer2
            .warmup()
            .await
            .map_err(|e| sea_orm::DbErr::Custom(format!("High risk warm-up failed: {}", e)))?;
        Ok(count1 + count2)
    }

    pub async fn check_blacklist(
        _db: &impl ConnectionTrait,
        blacklist_type: &str,
        value: &str,
    ) -> DbResult<bool> {
        if let Some(guard) = yh_safeaccess_guard::get_global_service() {
            let s_type = match blacklist_type {
                "ip" => yh_safeaccess_guard::SubjectType::Ip,
                "user_id" => yh_safeaccess_guard::SubjectType::Uid,
                "client_id" => yh_safeaccess_guard::SubjectType::Cid,
                _ => return Ok(false),
            };
            return Ok(guard
                .is_in_list(yh_safeaccess_guard::GuardListType::Blacklist, s_type, value)
                .await);
        }
        let field = Self::make_field(blacklist_type, value);
        hexists(GLOBAL_BLACKLIST_KEY, &field)
            .await
            .map_err(|e| sea_orm::DbErr::Custom(format!("Cache error: {}", e)))
    }
    pub async fn remove_from_blacklist_cache(
        guard_type: &str,
        blacklist_type: &str,
        value: &str,
    ) -> bool {
        let cache_key = if guard_type == "high_risk" {
            HIGH_RISK_LIST_KEY
        } else {
            GLOBAL_BLACKLIST_KEY
        };
        let field = Self::make_field(blacklist_type, value);
        hdel(cache_key, &field).await.is_ok()
    }

    pub async fn get_blacklist(
        db: &impl ConnectionTrait,
        guard_type: Option<&str>,
        type_filter: Option<&str>,
        page: u64,
        page_size: u64,
    ) -> DbResult<(Vec<BlacklistItem>, u64)> {
        let mut query = BlacklistEntity::find().order_by_desc(BlacklistColumn::CreatedAt);
        if let Some(gt) = guard_type {
            query = query.filter(BlacklistColumn::GuardType.eq(gt));
        }
        if let Some(tf) = type_filter {
            query = query.filter(BlacklistColumn::BlacklistType.eq(tf));
        }
        let paginator = query.paginate(db, page_size);
        let total = paginator.num_items().await?;
        let items = paginator.fetch_page(page.saturating_sub(1)).await?;
        Ok((items, total))
    }
}
