use serde_json::Value as JsonValue;
use std::path::Path;
use tokio::fs;
use toml_edit::{DocumentMut, Item};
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

    async fn backup_config_if_exists(&self) {
        if !Path::new(&self.config_path).exists() {
            return;
        }

        let backup_path = format!(
            "{}.{}",
            self.config_path,
            chrono::Local::now().format("%Y%m%d%H%M%S%3f")
        );
        if let Err(e) = fs::copy(&self.config_path, &backup_path).await {
            yhlog(
                "error",
                &format!("Failed to create config backup at {}: {}", backup_path, e),
            );
        } else {
            yhlog("info", &format!("Config backup created: {}", backup_path));
        }
    }


    pub async fn get_config_as_json(&self) -> Result<JsonValue, String> {
        if !Path::new(&self.config_path).exists() {
            return Err("Config file not found".to_string());
        }
        let content = fs::read_to_string(&self.config_path)
            .await
            .map_err(|e| format!("Failed to read config file: {}", e))?;
        let toml_value: toml::Value =
            toml::from_str(&content).map_err(|e| format!("Failed to parse TOML: {}", e))?;
        let json_value: JsonValue = serde_json::to_value(toml_value)
            .map_err(|e| format!("Failed to convert to JSON: {}", e))?;
        Ok(json_value)
    }

    pub async fn update_config(
        &self,
        keys: Vec<String>,
        new_value: JsonValue,
    ) -> Result<(), String> {
        if keys.is_empty() {
            return Err("Keys path cannot be empty".to_string());
        }
        let content = fs::read_to_string(&self.config_path)
            .await
            .map_err(|e| format!("Failed to read config file: {}", e))?;
        let mut doc = content
            .parse::<DocumentMut>()
            .map_err(|e| format!("Failed to parse config document: {}", e))?;
        let mut current = doc.as_item_mut();
        for (i, key) in keys.iter().enumerate() {
            if i == keys.len() - 1 {
                break;
            }
            if !current.is_table() && !current.is_table_like() {
                return Err(format!("Path segment '{}' is not a table", key));
            }
            match current.get_mut(key) {
                Some(item) => current = item,
                None => return Err(format!("Config section '{}' not found", key)),
            }
        }
        let last_key = keys
            .last()
            .ok_or_else(|| "Keys path cannot be empty".to_string())?;

        fn json_to_toml_value(jv: &JsonValue) -> Result<toml_edit::Value, String> {
            match jv {
                JsonValue::String(s) => Ok(toml_edit::Value::from(s.as_str())),
                JsonValue::Number(n) => {
                    if let Some(i) = n.as_i64() {
                        Ok(toml_edit::Value::from(i))
                    } else if let Some(f) = n.as_f64() {
                        Ok(toml_edit::Value::from(f))
                    } else {
                        Ok(toml_edit::Value::from(n.to_string()))
                    }
                }
                JsonValue::Bool(b) => Ok(toml_edit::Value::from(*b)),
                JsonValue::Array(arr) => {
                    let mut toml_arr = toml_edit::Array::new();
                    for v in arr {
                        toml_arr.push(json_to_toml_value(v)?);
                    }
                    Ok(toml_edit::Value::Array(toml_arr))
                }
                _ => Err(format!(
                    "Type of '{}' not supported for direct update via admin API",
                    jv
                )),
            }
        }
        let item_to_set = Item::Value(json_to_toml_value(&new_value)?);
        if let Some(table) = current.as_table_mut() {
            table.insert(last_key, item_to_set);
        } else if let Some(inline_table) = current.as_inline_table_mut() {
            if let Item::Value(v) = item_to_set {
                inline_table.insert(last_key, v);
            } else {
                return Err("Cannot insert non-value item into inline table".to_string());
            }
        } else if current.is_none() {

            if let Some(table) = current.as_table_mut() {
                table.insert(last_key, item_to_set);
            } else {
                return Err(format!(
                    "Cannot set key '{}' on missing or invalid section",
                    last_key
                ));
            }
        } else {
            return Err(format!(
                "Cannot set key '{}' on non-table item type: {:?}",
                last_key,
                current.type_name()
            ));
        }
        self.backup_config_if_exists().await;
        fs::write(&self.config_path, doc.to_string())
            .await
            .map_err(|e| format!("Failed to write config file: {}", e))?;
        yhlog(
            "warn",
            &format!(
                "Config file updated: {}. A system restart may be required for some changes to take effect.",
                keys.join(".")
            ),
        );
        Ok(())
    }

    pub async fn get_config_raw(&self) -> Result<String, String> {
        if !Path::new(&self.config_path).exists() {
            return Err("Config file not found".to_string());
        }
        fs::read_to_string(&self.config_path)
            .await
            .map_err(|e| format!("Failed to read config file: {}", e))
    }

    pub async fn update_config_raw(&self, toml_content: &str) -> Result<(), String> {
        if toml_content.trim().is_empty() {
            return Err("TOML content cannot be empty".to_string());
        }
        if !self.config_path.ends_with(".toml") {
            return Err("Config file must use .toml extension".to_string());
        }
        if let Err(errors) = crate::orchestrator::run_config_test_with_content(toml_content).await {
            return Err(format_config_errors(errors));
        }
        self.backup_config_if_exists().await;
        let tmp_path = format!("{}.tmp", self.config_path);
        fs::write(&tmp_path, toml_content)
            .await
            .map_err(|e| format!("Failed to write temporary config file: {}", e))?;
        fs::rename(&tmp_path, &self.config_path)
            .await
            .map_err(|e| format!("Failed to replace config file: {}", e))?;
        yhlog(
            "warn",
            &format!(
                "Config file updated from raw content: {}. A system restart may be required for some changes to take effect.",
                self.config_path
            ),
        );
        Ok(())
    }
}
