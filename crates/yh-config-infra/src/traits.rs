use serde::{Deserialize, Serialize};
use std::sync::Arc;


pub trait ConfigApp: Serialize + for<'de> Deserialize<'de> + Send + Sync + 'static {

    fn get_section_name() -> &'static str;
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigMetadata {

    pub key: Arc<str>,

    pub desc_zh: Arc<str>,

    pub desc_en: Arc<str>,

    pub example: Arc<str>,
}


pub trait ConfigDocTrait {

    fn get_config_metadata() -> Vec<ConfigMetadata>;
}


macro_rules! impl_empty_config_doc {
    ($($t:ty),*) => {
        $(
            impl ConfigDocTrait for $t {
                fn get_config_metadata() -> Vec<ConfigMetadata> {
                    vec![]
                }
            }
        )*
    };
}

impl_empty_config_doc!(
    String,
    Arc<str>,
    u8,
    u16,
    u32,
    u64,
    usize,
    i16,
    i32,
    i64,
    bool,
    f32,
    f64
);

impl<T: ConfigDocTrait> ConfigDocTrait for Option<T> {
    fn get_config_metadata() -> Vec<ConfigMetadata> {
        T::get_config_metadata()
    }
}

impl<T> ConfigDocTrait for Vec<T> {
    fn get_config_metadata() -> Vec<ConfigMetadata> {
        vec![]
    }
}

impl<K, V> ConfigDocTrait for std::collections::HashMap<K, V>
where
    K: Serialize + for<'de> Deserialize<'de>,
    V: Serialize + for<'de> Deserialize<'de>,
{
    fn get_config_metadata() -> Vec<ConfigMetadata> {
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_metadata_serialization() -> Result<(), serde_json::Error> {
        let meta = ConfigMetadata {
            key: Arc::from("db.host"),
            desc_zh: Arc::from("数据库主机"),
            desc_en: Arc::from("Database host"),
            example: Arc::from("localhost"),
        };
        let json = serde_json::to_string(&meta)?;
        assert!(json.contains("\"key\":\"db.host\""));
        Ok(())
    }

    #[test]
    fn test_default_trait_implementations() {
        assert!(String::get_config_metadata().is_empty());
        assert!(Arc::<str>::get_config_metadata().is_empty());
        assert!(u32::get_config_metadata().is_empty());
        assert!(Option::<String>::get_config_metadata().is_empty());
    }
}
