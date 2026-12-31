use serde_json::Value as JsonValue;
use std::path::{Path, PathBuf};
use tokio::fs;
use yh_config_infra::format::{ConfigFormat, parse_config_content, serialize_yaml, write_yaml_config};
use yh_console_log::yhlog;

fn format_config_errors(errors: Vec<crate::orchestrator::ConfigError>) -> String {
    let mut msg = String::from("Validation failed:\n");
    for err in errors {
        if let Some(key) = err.key {
            msg.push_str(&format!(
                "  - {} ({}:{}): {}\n",
                key, err.line, err.column, err.message
            ));
        } else {
            msg.push_str(&format!(
                "  - ({}:{}): {}\n",
                err.line, err.column, err.message
            ));
        }
    }
    msg
}

pub struct ConfigAdminService {
    config_path: String,
}

impl ConfigAdminService {
    pub fn new(config_path: &str) -> Self {
        Self {
            config_path: config_path.to_string(),
        }
    }

    pub fn get_config_path(&self) -> &str {
        &self.config_path
    }

    fn resolved_path(&self) -> Result<PathBuf, String> {
        yh_config_infra::format::resolve_config_path(Path::new(&self.config_path))
    }

    pub async fn get_config_as_json(&self) -> Result<JsonValue, String> {
        let resolved = self.resolved_path()?;
        let content = fs::read_to_string(&resolved)
            .await
            .map_err(|e| format!("Failed to read config file: {}", e))?;
        let format = ConfigFormat::from_path(&resolved)
            .ok_or_else(|| format!("Unsupported config file format: {}", resolved.display()))?;
        parse_config_content(&content, format)
    }

    pub async fn update_config(
        &self,
        keys: Vec<String>,
        new_value: JsonValue,
    ) -> Result<PathBuf, String> {
        if keys.is_empty() {
            return Err("Keys path cannot be empty".to_string());
        }
        let resolved = self.resolved_path()?;
        let content = fs::read_to_string(&resolved)
            .await
            .map_err(|e| format!("Failed to read config file: {}", e))?;
        let format = ConfigFormat::from_path(&resolved)
            .ok_or_else(|| format!("Unsupported config file format: {}", resolved.display()))?;
        let mut root = parse_config_content(&content, format)?;
        yh_config_infra::format::set_value_at_path(&mut root, &keys, new_value)?;
        let yaml = serialize_yaml(&root)?;
        if let Err(errors) = crate::orchestrator::run_config_test_with_content(&yaml).await {
            return Err(format_config_errors(errors));
        }
        let written = write_yaml_config(&resolved, &yaml).await?;
        yhlog(
            "warn",
            &format!(
                "Config file updated: {}. A system restart may be required for some changes to take effect.",
                keys.join(".")
            ),
        );
        Ok(written)
    }

    pub async fn get_config_raw(&self) -> Result<String, String> {
        let resolved = self.resolved_path()?;
        fs::read_to_string(&resolved)
            .await
            .map_err(|e| format!("Failed to read config file: {}", e))
    }

    pub async fn update_config_raw(
        &self,
        content: &str,
        format: ConfigFormat,
    ) -> Result<PathBuf, String> {
        if content.trim().is_empty() {
            return Err("Config content cannot be empty".to_string());
        }
        if let Err(errors) =
            crate::orchestrator::run_config_test_with_content_format(content, format).await
        {
            return Err(format_config_errors(errors));
        }
        let resolved = self.resolved_path()?;
        let current_format = ConfigFormat::from_path(&resolved);
        let yaml_content =
            if current_format == Some(ConfigFormat::Yaml) && format == ConfigFormat::Yaml {
                content.to_string()
            } else {
                serialize_yaml(&parse_config_content(content, format)?)?
            };
        let written = write_yaml_config(&resolved, &yaml_content).await?;
        yhlog(
            "warn",
            &format!(
                "Config file updated from raw content: {}. A system restart may be required for some changes to take effect.",
                written.display()
            ),
        );
        Ok(written)
    }
}
