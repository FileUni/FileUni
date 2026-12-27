use serde::Serialize;
use serde::de::DeserializeOwned;
use std::marker::PhantomData;
use yh_fast_kv_storage_hub::api::helpers as kv_helpers;
use yh_fast_kv_storage_hub::error::CacheError;

const NEXTCLOUD_SESSION_PREFIX: &str = "yh:sessions:nextcloud";

#[derive(Clone, Copy)]
pub enum NextcloudSessionNamespace {
    LoginV2,
    DirectEditing,
}

impl NextcloudSessionNamespace {
    const fn as_str(self) -> &'static str {
        match self {
            Self::LoginV2 => "login-v2",
            Self::DirectEditing => "direct-editing",
        }
    }
}

#[derive(Clone, Copy)]
pub struct KvSessionStore<T> {
    namespace: NextcloudSessionNamespace,
    ttl_secs: u64,
    _marker: PhantomData<T>,
}

impl<T> KvSessionStore<T>
where
    T: Serialize + DeserializeOwned,
{
    pub const fn new(namespace: NextcloudSessionNamespace, ttl_secs: u64) -> Self {
        Self {
            namespace,
            ttl_secs,
            _marker: PhantomData,
        }
    }

    pub fn key(&self, token: &str) -> String {
        format!(
            "{}:{}:{}",
            NEXTCLOUD_SESSION_PREFIX,
            self.namespace.as_str(),
            token
        )
    }

    pub async fn put(&self, token: &str, value: &T) -> Result<(), CacheError> {
        let key = self.key(token);
        kv_helpers::set_json(key.as_str(), value, Some(self.ttl_secs)).await
    }

    pub async fn get(&self, token: &str) -> Result<Option<T>, CacheError> {
        let key = self.key(token);
        kv_helpers::get_json(key.as_str()).await
    }

    pub async fn exists(&self, token: &str) -> Result<bool, CacheError> {
        let key = self.key(token);
        kv_helpers::exists(key.as_str()).await
    }

    pub async fn get_and_touch(&self, token: &str) -> Result<Option<T>, CacheError> {
        let key = self.key(token);
        let value = kv_helpers::get_json(key.as_str()).await?;
        if value.is_some() {
            kv_helpers::expire(key.as_str(), self.ttl_secs).await?;
        }
        Ok(value)
    }

    pub async fn take(&self, token: &str) -> Result<Option<T>, CacheError> {
        let key = self.key(token);
        let value = kv_helpers::get_json(key.as_str()).await?;
        if value.is_some() {
            let _ = kv_helpers::del(key.as_str()).await?;
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::{KvSessionStore, NextcloudSessionNamespace};

    #[test]
    fn session_key_uses_unified_namespace() {
        let key =
            KvSessionStore::<String>::new(NextcloudSessionNamespace::LoginV2, 60).key("token-1");
        assert_eq!(key, "yh:sessions:nextcloud:login-v2:token-1");
    }

    #[test]
    fn session_key_distinguishes_direct_editing() {
        let key = KvSessionStore::<String>::new(NextcloudSessionNamespace::DirectEditing, 60)
            .key("token-2");
        assert_eq!(key, "yh:sessions:nextcloud:direct-editing:token-2");
    }
}
