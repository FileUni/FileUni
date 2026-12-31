use crate::traits::{ConfigApp, ConfigDocTrait};
use anyhow::Result;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::RwLock;


pub struct BaseConfigManager<T> {
    config_path: Arc<str>,
    config: Arc<RwLock<Arc<T>>>,
}

impl<T> BaseConfigManager<T>
where
    T: ConfigApp + ConfigDocTrait + PartialEq + Send + Sync + 'static,
{


    pub async fn new(config_path: &str) -> std::result::Result<Self, Box<dyn std::error::Error>> {
        let resolved = crate::format::resolve_config_path(Path::new(config_path))
            .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
        if !resolved.exists() {
            let err_msg = format!("Configuration file not found: {}", resolved.display());
            eprintln!("{}", err_msg);
            return Err(err_msg.into());
        }
        let content = tokio::fs::read_to_string(&resolved).await?;
        if content.trim().is_empty() {
            let err_msg = format!("Configuration file is empty: {}", resolved.display());
            eprintln!("{}", err_msg);
            return Err(err_msg.into());
        }
        let format = crate::format::ConfigFormat::from_path(&resolved).ok_or_else(|| {
            format!(
                "Unsupported config file format: {}. Only .yml, .yaml and .lua are supported.",
                resolved.display()
            )
        })?;
        let mut value = crate::format::parse_config_content(&content, format).map_err(
            |error| -> Box<dyn std::error::Error> {
                eprintln!("Failed to parse config file {}: {}", resolved.display(), error);
                error.into()
            },
        )?;
        if format == crate::format::ConfigFormat::Lua {
            if let Ok(example) = Self::export_example_config() {
                if let Ok(template) = crate::format::parse_config_content(
                    &example,
                    crate::format::ConfigFormat::Yaml,
                ) {
                    crate::format::align_empty_containers(&mut value, &template);
                }
            }
        }
        crate::utils::expand_runtime_dir_placeholders(&mut value);
        let config: T = serde_json::from_value(value).map_err(
            |error| -> Box<dyn std::error::Error> {
                eprintln!(
                    "Failed to parse config file {}: {}",
                    resolved.display(),
                    error
                );
                Box::new(error)
            },
        )?;
        Ok(Self {
            config_path: Arc::from(resolved.to_string_lossy().into_owned()),
            config: Arc::new(RwLock::new(Arc::new(config))),
        })
    }

    pub fn export_example_config() -> Result<String, String> {
        let mut metadata = T::get_config_metadata();
        metadata.sort_by(|a, b| {
            let a_parts: Vec<&str> = a.key.split('.').collect();
            let b_parts: Vec<&str> = b.key.split('.').collect();
            if a_parts.len() != b_parts.len() {
                return a_parts.len().cmp(&b_parts.len());
            }
            a.key.cmp(&b.key)
        });
        fn example_value(raw_example: &str) -> serde_json::Value {
            let raw_example = raw_example.trim();
            if raw_example.is_empty() || raw_example == "null" || raw_example == "None" {
                return serde_json::Value::String(String::new());
            }
            if raw_example == "true" {
                return serde_json::Value::Bool(true);
            }
            if raw_example == "false" {
                return serde_json::Value::Bool(false);
            }
            if raw_example.starts_with('"') && raw_example.ends_with('"') && raw_example.len() >= 2 {
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(raw_example) {
                    return value;
                }
                return serde_json::Value::String(
                    raw_example.trim_matches('"').to_string(),
                );
            }
            if let Ok(number) = raw_example.parse::<i64>() {
                if raw_example.starts_with('0') && raw_example.len() > 1 {
                    return serde_json::Value::String(raw_example.to_string());
                }
                return serde_json::Value::Number(number.into());
            }
            if let Ok(number) = raw_example.parse::<f64>() {
                if let Some(value) = serde_json::Number::from_f64(number) {
                    return serde_json::Value::Number(value);
                }
            }
            if (raw_example.starts_with('[') && raw_example.ends_with(']'))
                || (raw_example.starts_with('{') && raw_example.ends_with('}'))
            {
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(raw_example) {
                    return value;
                }
            }
            serde_json::Value::String(raw_example.to_string())
        }
        let section_name = T::get_section_name();
        let needs_section_prefix = !section_name.is_empty()
            && metadata
                .iter()
                .all(|item| !item.key.starts_with(&format!("{}.", section_name)));
        let mut root = serde_json::Value::Object(Default::default());
        for item in metadata {
            let mut keys: Vec<String> =
                item.key.split('.').map(|part| part.to_string()).collect();
            if needs_section_prefix {
                keys.insert(0, section_name.to_string());
            }
            if keys.is_empty() {
                continue;
            }
            if item.example.trim() == "{SECTION}" {
                let mut current = &mut root;
                for key in &keys {
                    current = current
                        .as_object_mut()
                        .ok_or_else(|| format!("Failed to create section: {}", item.key))?
                        .entry(key.clone())
                        .or_insert_with(|| serde_json::Value::Object(Default::default()));
                }
                continue;
            }
            crate::format::set_value_at_path(&mut root, &keys, example_value(&item.example))?;
        }
        crate::format::serialize_yaml(&root)
    }

    pub async fn with_config<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&T) -> R,
    {
        let guard = self.config.read().await;
        f(&**guard)
    }


    pub async fn get_config_snapshot(&self) -> Arc<T> {
        Arc::clone(&*self.config.read().await)
    }


    pub async fn get_field<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&T) -> R,
        R: Copy,
    {
        let guard = self.config.read().await;
        f(&**guard)
    }


    pub fn get_config_arc(&self) -> Arc<RwLock<Arc<T>>> {
        Arc::clone(&self.config)
    }


    pub fn get_config_arc_ref(&self) -> &Arc<RwLock<Arc<T>>> {
        &self.config
    }


    pub fn get_config_path(&self) -> &str {
        &self.config_path
    }


    pub async fn validate(&self) -> Result<(), String> {
        Ok(())
    }


    pub async fn write_back_field(&self, section: &str, field: &str, value: &str) -> Result<()> {
        self.write_back_value(
            section,
            field,
            serde_json::Value::String(value.to_string()),
        )
        .await
    }

    pub async fn write_back_bool(&self, section: &str, field: &str, value: bool) -> Result<()> {
        self.write_back_value(section, field, serde_json::Value::Bool(value))
            .await
    }

    async fn write_back_value(
        &self,
        section: &str,
        field: &str,
        value: serde_json::Value,
    ) -> Result<()> {
        let resolved =
            crate::format::resolve_config_path(Path::new(self.config_path.as_ref()))
                .map_err(|error| anyhow::anyhow!(error))?;
        let content = tokio::fs::read_to_string(&resolved).await?;
        let format = crate::format::ConfigFormat::from_path(&resolved)
            .ok_or_else(|| anyhow::anyhow!("Unsupported config file format: {}", resolved.display()))?;
        let mut root = crate::format::parse_config_content(&content, format)
            .map_err(|error| anyhow::anyhow!(error))?;
        let mut keys: Vec<String> = section
            .split('.')
            .filter(|part| !part.is_empty())
            .map(|part| part.to_string())
            .collect();
        keys.push(field.to_string());
        crate::format::set_value_at_path(&mut root, &keys, value)
            .map_err(|error| anyhow::anyhow!(error))?;
        let yaml = crate::format::serialize_yaml(&root).map_err(|error| anyhow::anyhow!(error))?;
        let written = crate::format::write_yaml_config(&resolved, &yaml)
            .await
            .map_err(|error| anyhow::anyhow!(error))?;
        eprintln!(
            "Successfully updated config item [{}] {} in {}",
            section,
            field,
            written.display()
        );
        Ok(())
    }
}

impl<T> BaseConfigManager<T>
where
    T: ConfigApp + ConfigDocTrait + PartialEq + Send + Sync + 'static,
{

    pub async fn get_config_cloned(&self) -> Arc<T> {
        self.get_config_snapshot().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::traits::{ConfigApp, ConfigDocTrait, ConfigMetadata};
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Serialize, Deserialize, PartialEq)]
    struct DummyConfig {
        pub host: Arc<str>,
        pub port: u16,
        pub multiline: Arc<str>,
    }

    impl ConfigApp for DummyConfig {
        fn get_section_name() -> &'static str {
            "dummy"
        }
    }

    impl ConfigDocTrait for DummyConfig {
        fn get_config_metadata() -> Vec<ConfigMetadata> {
            vec![
                ConfigMetadata {
                    key: "dummy.host".into(),
                    desc_zh: "Host".into(),
                    desc_en: "Host".into(),
                    example: "127.0.0.1".into(),
                },
                ConfigMetadata {
                    key: "dummy.port".into(),
                    desc_zh: "Port".into(),
                    desc_en: "Port".into(),
                    example: "8080".into(),
                },
                ConfigMetadata {
                    key: "dummy.multiline".into(),
                    desc_zh: "Multiline string".into(),
                    desc_en: "Multiline string".into(),
                    example: "line1\nline2\nline3".into(),
                },
            ]
        }
    }

    fn create_test_config_content() -> &'static str {
        "host: 127.0.0.1\nport: 8080\nmultiline: hello\n"
    }

    #[tokio::test]
    async fn test_base_config_manager_new_with_str()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let tmp_dir = std::env::temp_dir();
        let config_path_buf = tmp_dir.join("test_config_infra_str.yml");
        let config_path_str = config_path_buf.to_string_lossy();

        tokio::fs::write(&config_path_buf, create_test_config_content()).await?;


        let manager_result = BaseConfigManager::<DummyConfig>::new(&config_path_str).await;
        assert!(
            manager_result.is_ok(),
            "failed to create BaseConfigManager: {:?}",
            manager_result.err()
        );

        let _ = tokio::fs::remove_file(&config_path_buf).await;
        Ok(())
    }

    #[tokio::test]
    async fn test_base_config_manager_basic() -> std::result::Result<(), Box<dyn std::error::Error>>
    {
        let tmp_dir = std::env::temp_dir();
        let config_path_buf = tmp_dir.join("test_config_infra_new.yml");
        let config_path = config_path_buf.to_string_lossy().into_owned();

        tokio::fs::write(&config_path_buf, create_test_config_content()).await?;

        let manager = BaseConfigManager::<DummyConfig>::new(&config_path).await?;

        manager
            .with_config(|config| {
                assert_eq!(&*config.host, "127.0.0.1");
                assert_eq!(config.port, 8080);
            })
            .await;

        let example = BaseConfigManager::<DummyConfig>::export_example_config()
            .map_err(|e| anyhow::anyhow!(e))?;
        assert!(example.contains("127.0.0.1"));
        assert!(example.contains("8080"));
        assert!(!example.contains("# Host"));

        let _ = tokio::fs::remove_file(&config_path_buf).await;
        Ok(())
    }

    #[test]
    fn test_export_example_config_multiline() -> std::result::Result<(), Box<dyn std::error::Error>>
    {
        let output = BaseConfigManager::<DummyConfig>::export_example_config()
            .map_err(|e| anyhow::anyhow!(e))?;
        assert!(output.contains("multiline"));
        let parsed = crate::format::parse_config_content(
            &output,
            crate::format::ConfigFormat::Yaml,
        )
        .map_err(|error| anyhow::anyhow!(error))?;
        let dummy = parsed
            .get("dummy")
            .ok_or_else(|| anyhow::anyhow!("should have 'dummy' section"))?;
        assert!(dummy.get("multiline").is_some());
        Ok(())
    }

    #[test]
    fn test_export_example_config_sftp_key() -> std::result::Result<(), Box<dyn std::error::Error>>
    {
        use crate::ConfigDoc;
        #[derive(Debug, serde::Deserialize, serde::Serialize, PartialEq, ConfigDoc)]
        struct SftpTestConfig {
            #[config(
                desc_zh = "主机密钥",
                desc_en = "Host key",
                example = "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQAAAAAAAAABAAAAMwAAAAtzc2gtZWQyNTUxOQAAACChNEgRM882AJQo/HlmdrY/oHXJTCLWIVbvEcsAPDhnZQAAAJDWBZPt1gWT7QAAAAtzc2gtZWQyNTUxOQAAACChNEgRM882AJQo/HlmdrY/oHXJTCLWIVbvEcsAPDhnZQAAAECPSECdnoVK4oDBLn0sJp8J/A7xu1WxJjEj9yh0WKIAE6E0SBEzzzYAlCj8eWZ2tj+gdclMItYhVu8RywA8OGdlAAAAC3lAdGhpbmtib29rAQI=\n-----END OPENSSH PRIVATE KEY-----"
            )]
            pub host_key: Arc<str>,
        }

        impl ConfigApp for SftpTestConfig {
            fn get_section_name() -> &'static str {
                "sftp_test"
            }
        }

        let output = BaseConfigManager::<SftpTestConfig>::export_example_config()
            .map_err(|e| anyhow::anyhow!(e))?;

        assert!(output.contains("BEGIN OPENSSH PRIVATE KEY"));
        assert!(output.contains("END OPENSSH PRIVATE KEY"));

        let parsed = crate::format::parse_config_content(
            &output,
            crate::format::ConfigFormat::Yaml,
        )
        .map_err(|error| anyhow::anyhow!(error))?;
        let section = parsed
            .get("sftp_test")
            .ok_or_else(|| anyhow::anyhow!("should have 'sftp_test' section"))?;
        let host_key = section
            .get("host_key")
            .ok_or_else(|| anyhow::anyhow!("should have 'host_key' field"))?;
        let key = host_key
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("'host_key' should be a string"))?;
        assert!(key.contains("BEGIN OPENSSH PRIVATE KEY"));
        assert!(key.contains("END OPENSSH PRIVATE KEY"));
        Ok(())
    }
}
