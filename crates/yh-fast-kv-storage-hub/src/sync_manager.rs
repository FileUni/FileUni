use crate::error::Result;
use crate::warmup::smart_warmup_hash;
use async_trait::async_trait;
use bytes::Bytes;
use std::sync::Arc;

#[async_trait]
pub trait CacheSync: Send + Sync {

    type Source: Send + Sync;

    fn cache_key(&self) -> String;


    async fn load_from_db(
        &self,
    ) -> std::result::Result<Vec<Self::Source>, Box<dyn std::error::Error + Send + Sync>>;

    fn to_cache_item(&self, item: Self::Source) -> (Arc<str>, Bytes, Option<u64>);


    async fn warmup(&self) -> Result<usize> {
        let key = self.cache_key();
        smart_warmup_hash(&key, || async {
            let items = self.load_from_db().await?;
            let mut cache_items = Vec::with_capacity(items.len());
            for item in items {
                cache_items.push(self.to_cache_item(item));
            }
            Ok(cache_items)
        })
        .await
    }
}
