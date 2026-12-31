use std::sync::Arc;
use tokio::sync::RwLock;

pub struct ConfigManager {
    config_path: Arc<RwLock<Option<Arc<str>>>>,
}
impl ConfigManager {

    pub fn new() -> Self {
        Self {
            config_path: Arc::new(RwLock::new(None)),
        }
    }

    pub async fn set_config_path(&self, path: impl Into<Arc<str>>) {
        *self.config_path.write().await = Some(path.into());
    }

    pub async fn get_config_path(&self) -> Option<Arc<str>> {
        self.config_path.read().await.as_ref().map(Arc::clone)
    }

    pub async fn test_config(&self, content: &str) -> crate::Result<Vec<ConfigError>> {
        match yh_config_aggregator::orchestrator::run_config_test_with_content(content).await {
            Ok(()) => Ok(Vec::new()),
            Err(errors) => {
                let config_errors: Vec<ConfigError> = errors
                    .into_iter()
                    .map(|err| ConfigError {
                        line: err.line,
                        column: err.column,
                        message: Arc::from(err.message),
                        key: err.key.map(Arc::from),
                    })
                    .collect();
                Ok(config_errors)
            }
        }
    }

    pub async fn save_config(&self, content: &str) -> crate::Result<()> {
        if let Some(path) = self.config_path.read().await.as_ref() {

            let errors = self.test_config(content).await?;
            if !errors.is_empty() {
                return Err(crate::YhCoreError::Config(format!(
                    "Config validation failed with {} errors",
                    errors.len()
                )));
            }

            let written = yh_config_infra::format::write_yaml_config(
                std::path::Path::new(path.as_ref()),
                content,
            )
            .await
            .map_err(crate::YhCoreError::Config)?;
            *self.config_path.write().await =
                Some(Arc::from(yh_config_infra::utils::path_to_string(&written)));
            Ok(())
        } else {
            Err(crate::YhCoreError::Config("No config path set".to_string()))
        }
    }

    pub async fn load_config(&self) -> crate::Result<String> {
        if let Some(path) = self.config_path.read().await.as_ref() {
            let resolved = yh_config_infra::format::resolve_config_path(std::path::Path::new(
                path.as_ref(),
            ))
            .map_err(crate::YhCoreError::Config)?;
            tokio::fs::read_to_string(&resolved)
                .await
                .map_err(crate::YhCoreError::Io)
        } else {
            Err(crate::YhCoreError::Config("No config path set".to_string()))
        }
    }

    pub async fn save_requires_restart(&self) -> crate::Result<()> {
        if self.config_path.read().await.is_none() {
            return Err(crate::YhCoreError::Config("No config path set".to_string()));
        }
        Err(crate::YhCoreError::Config(
            "Runtime config reload is disabled. Restart the backend after saving configuration."
                .to_string(),
        ))
    }

    pub fn get_config_metadata() -> Vec<ConfigMetadata> {
        yh_config_aggregator::get_all_config_metadata()
            .into_iter()
            .map(|m| ConfigMetadata {
                key: m.key,
                desc_zh: m.desc_zh,
                desc_en: m.desc_en,
                example: m.example,
            })
            .collect()
    }
}
impl Default for ConfigManager {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, serde::Serialize)]
pub struct ConfigError {
    pub line: usize,
    pub column: usize,
    pub message: Arc<str>,
    pub key: Option<Arc<str>>,
}

#[derive(Debug)]
pub struct ConfigMetadata {
    pub key: Arc<str>,
    pub desc_zh: Arc<str>,
    pub desc_en: Arc<str>,
    pub example: Arc<str>,
}
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn config_manager_tracks_config_path() {
        let manager = ConfigManager::new();
        assert!(manager.get_config_path().await.is_none());
        manager
            .set_config_path("/first/path/config.yml".to_string())
            .await;
        assert_eq!(
            manager.get_config_path().await,
            Some(Arc::<str>::from("/first/path/config.yml"))
        );
        manager
            .set_config_path("/second/path/config.yml".to_string())
            .await;
        assert_eq!(
            manager.get_config_path().await,
            Some(Arc::<str>::from("/second/path/config.yml"))
        );
    }

    #[test]
    fn config_error_serializes() -> Result<(), Box<dyn std::error::Error>> {
        let error = ConfigError {
            line: 10,
            column: 5,
            message: Arc::from("Test error"),
            key: Some(Arc::from("key")),
        };
        let json_str = serde_json::to_string(&error)?;
        assert!(json_str.contains("line"));
        assert!(json_str.contains("10"));
        Ok(())
    }

    #[test]
    fn config_metadata_is_exported() {
        let metadata = ConfigManager::get_config_metadata();
        assert!(!metadata.is_empty());
        for item in &metadata {
            assert!(!item.key.is_empty());
        }
    }

    #[tokio::test]
    async fn config_manager_requires_path_for_file_operations() {
        let manager = ConfigManager::default();
        assert!(manager.load_config().await.is_err());
        assert!(manager.save_config("test: true").await.is_err());
        assert!(manager.save_requires_restart().await.is_err());
    }
}
