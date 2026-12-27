use crate::backend::{BackendType, CacheBackend};
pub(crate) use crate::config::{FastKvConfigManager, KvType};
use crate::error::CacheError;
use sea_orm::DatabaseConnection;
use std::sync::Arc;
use tokio::sync::{OnceCell, RwLock};
pub use yh_config_infra::{BaseConfigManager, ConfigApp};
#[derive(Clone)]
pub struct CacheManager {
    backend: Arc<RwLock<Box<dyn CacheBackend>>>,
}
static INSTANCE: OnceCell<Arc<RwLock<Option<CacheManager>>>> = OnceCell::const_new();
impl CacheManager {


    pub async fn init_with_manager(
        config_manager: &FastKvConfigManager,
        db: Option<Arc<DatabaseConnection>>,
    ) -> Result<(), CacheError> {
        let instance = INSTANCE
            .get_or_init(|| async { Arc::new(RwLock::new(None)) })
            .await;
        let mut guard = instance.write().await;
        let config = config_manager.get_config_arc();
        let config_guard = config.read().await;
        let backend =
            Self::create_backend_from_config(&config_guard.fast_kv_storage_hub, db).await?;
        *guard = Some(CacheManager {
            backend: Arc::new(RwLock::new(backend)),
        });
        Ok(())
    }


    pub async fn init(
        config: crate::config::FastKvConfig,
        db: Option<Arc<DatabaseConnection>>,
    ) -> Result<(), CacheError> {
        let instance = INSTANCE
            .get_or_init(|| async { Arc::new(RwLock::new(None)) })
            .await;
        let mut guard = instance.write().await;
        let backend = Self::create_backend_from_config(&config, db).await?;
        *guard = Some(CacheManager {
            backend: Arc::new(RwLock::new(backend)),
        });
        Ok(())
    }

    pub async fn get() -> Result<Arc<Self>, CacheError> {
        let instance = INSTANCE.get().ok_or(CacheError::NotInitialized)?;
        let guard = instance.read().await;
        guard
            .as_ref()
            .map(|m| {
                Arc::new(Self {
                    backend: Arc::clone(&m.backend),
                })
            })
            .ok_or(CacheError::NotInitialized)
    }
    pub async fn reset() -> Result<(), CacheError> {
        if let Some(instance) = INSTANCE.get() {
            let mut guard = instance.write().await;
            if let Some(manager) = guard.take() {
                manager.shutdown().await?;
            }
        }
        Ok(())
    }
    async fn create_backend_from_config(
        config: &crate::config::FastKvConfig,
        db: Option<Arc<DatabaseConnection>>,
    ) -> Result<Box<dyn CacheBackend>, CacheError> {
        match config.kv_type {
            Some(KvType::DashMap) => {
                let indexed_prefixes = config
                    .get_dashmap_indexed_prefixes()
                    .iter()
                    .map(|prefix| prefix.to_string())
                    .collect();
                let backend = crate::backend::dashmap::DashMapBackend::new(
                    config.get_effective_dashmap_mem_max_bytes(),
                    config.get_dashmap_mem_upper_limit_ratio(),
                    indexed_prefixes,
                );
                Ok(Box::new(backend))
            }
            Some(KvType::Database) => {
                let db_conn = db.ok_or_else(|| {
                    CacheError::ConfigError("Database connection required for SQL backend".into())
                })?;
                let sql_backend = crate::backend::sql::SqlBackend::new(db_conn).await?;
                Ok(Box::new(sql_backend))
            }
            Some(KvType::KeyDB) | Some(KvType::Redis) | Some(KvType::Valkey) => {
                let url = config.get_redis_url();
                let b_type = match config.kv_type {
                    Some(KvType::KeyDB) => BackendType::KeyDB,
                    Some(KvType::Redis) => BackendType::Redis,
                    Some(KvType::Valkey) => BackendType::Valkey,
                    _ => {
                        return Err(CacheError::ConfigError(
                            "kv_type must be one of: keydb, redis, valkey".into(),
                        ));
                    }
                };
                let redis = crate::backend::redis_and_redis_compatible::RedisBackend::new(
                    url.as_ref(),
                    config.get_key_prefix().to_string(),
                    b_type,
                )
                .await?;
                Ok(Box::new(redis))
            }
            None => Err(CacheError::ConfigError("kv_type is required".into())),
        }
    }
    pub async fn get_backend(&self) -> tokio::sync::RwLockReadGuard<'_, Box<dyn CacheBackend>> {
        self.backend.read().await
    }

    pub async fn health_check() -> Result<bool, CacheError> {
        match Self::get().await {
            Ok(manager) => {
                let backend = manager.get_backend().await;
                backend.stats().await.map(|_| true)
            }
            Err(_) => Ok(false),
        }
    }

    pub async fn shutdown(&self) -> Result<(), CacheError> {
        let backend = self.backend.read().await;
        backend.shutdown().await
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::FastKvConfig;
    use bytes::Bytes;
    #[tokio::test]
    async fn test_cache_manager_dashmap() -> Result<(), Box<dyn std::error::Error>> {

        CacheManager::reset().await?;
        let config = FastKvConfig {
            kv_type: Some(KvType::DashMap),
            dashmap_mem_max_bytes: Some(1024 * 1024),
            dashmap_mem_upper_limit_ratio: Some(0.8),
            key_prefix: Some(Arc::from("test:")),
            default_ttl: Some(60),
            condition_ttl: Some(10),
            dashmap_indexed_prefixes: Some(Arc::from([])),
            ..Default::default()
        };
        CacheManager::init(config, None).await?;
        let manager = CacheManager::get().await?;
        {
            let backend = manager.get_backend().await;
            backend.set("key1", Bytes::from("value1"), None).await?;
            let val = backend.get("key1").await?;
            assert_eq!(val, Some(Bytes::from("value1")));
            let exists = backend.exists("key1").await?;
            assert!(exists);
            backend.del("key1").await?;
            let val = backend.get("key1").await?;
            assert!(val.is_none());
        }
        CacheManager::reset().await?;
        Ok(())
    }
}
