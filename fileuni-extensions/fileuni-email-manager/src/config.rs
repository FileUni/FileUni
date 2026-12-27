use serde::{Deserialize, Serialize};
use std::{path::Path, sync::Arc};
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginMailConfig {
    #[serde(alias = "encryption_key_base64")]
    pub encryption_key: String,
    pub sync_interval_minutes: u64,
    pub allow_insecure_imap: bool,
    pub enable_notifications: bool,
}

impl Default for PluginMailConfig {
    fn default() -> Self {
        Self {
            encryption_key: default_secret(),
            sync_interval_minutes: 5,
            allow_insecure_imap: false,
            enable_notifications: true,
        }
    }
}

impl PluginMailConfig {
    pub fn encryption_key(&self) -> Result<[u8; 32], String> {
        let bytes = self.encryption_key.as_bytes();
        if bytes.len() != 32 {
            return Err("plugin encryption_key must be exactly 32 ASCII bytes".to_string());
        }
        let mut key = [0_u8; 32];
        key.copy_from_slice(bytes);
        Ok(key)
    }
}

fn default_secret() -> String {
    uuid::Uuid::now_v7()
        .simple()
        .to_string()
        .chars()
        .take(32)
        .collect()
}

async fn write_default_config(path: &Path, config: &PluginMailConfig) -> Result<(), String> {
    let content = toml::to_string_pretty(config)
        .map_err(|error| format!("failed to serialize plugin config: {}", error))?;
    tokio::fs::write(path, content)
        .await
        .map_err(|error| format!("failed to write plugin config: {}", error))
}

pub async fn load_or_init_config(
    config_file: &str,
) -> Result<Arc<RwLock<PluginMailConfig>>, String> {

    let path = Path::new(config_file);
    if !tokio::fs::try_exists(path)
        .await
        .map_err(|error| format!("failed to check plugin config file: {}", error))?
    {
        let config = PluginMailConfig::default();
        write_default_config(path, &config).await?;
        return Ok(Arc::new(RwLock::new(config)));
    }

    let raw = tokio::fs::read_to_string(path)
        .await
        .map_err(|error| format!("failed to read plugin config: {}", error))?;
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "# plugin config" {
        let config = PluginMailConfig::default();
        write_default_config(path, &config).await?;
        return Ok(Arc::new(RwLock::new(config)));
    }

    let config: PluginMailConfig = toml::from_str(trimmed)
        .map_err(|error| format!("failed to parse plugin config: {}", error))?;
    config.encryption_key()?;
    Ok(Arc::new(RwLock::new(config)))
}
