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
        if !Path::new(config_path).exists() {
            let err_msg = format!("Configuration file not found: {}", config_path);
            eprintln!("{}", err_msg);
            return Err(err_msg.into());
        }
        let content = tokio::fs::read_to_string(config_path).await?;
        if content.trim().is_empty() {
            let err_msg = format!("Configuration file is empty: {}", config_path);
            eprintln!("{}", err_msg);
            return Err(err_msg.into());
        }
        let mut toml_value: toml::Value = match toml::from_str(&content) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("Failed to parse config file {}: {}", config_path, e);
                return Err(Box::new(e));
            }
        };
        crate::utils::expand_runtime_dir_placeholders(&mut toml_value);
        let config: T = match toml_value.try_into() {
            Ok(cfg) => cfg,
            Err(e) => {
                eprintln!("Failed to parse config file {}: {}", config_path, e);
                return Err(Box::new(e));
            }
        };
        Ok(Self {
            config_path: Arc::from(config_path),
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

        let mut doc = toml_edit::DocumentMut::new();
        for m in metadata {
            let keys: Vec<&str> = m.key.split('.').collect();
            if keys.is_empty() {
                continue;
            }

            let mut current_table = doc.as_table_mut();
            for (i, key) in keys.iter().enumerate() {
                if i == keys.len() - 1 {

                    let raw_example = m.example.trim();
                    if raw_example == "{SECTION}" {

                        if !current_table.contains_key(key) {
                            current_table
                                .insert(key, toml_edit::Item::Table(toml_edit::Table::new()));
                        }
                        continue;
                    }

                    let value =
                        if raw_example.is_empty() || raw_example == "null" || raw_example == "None"
                        {
                            toml_edit::Value::from("")
                        } else if raw_example == "true" {
                            toml_edit::Value::from(true)
                        } else if raw_example == "false" {
                            toml_edit::Value::from(false)
                        } else if raw_example.starts_with('"') && raw_example.ends_with('"') {

                            toml_edit::Value::from(raw_example.trim_matches('"'))
                        } else if let Ok(n) = raw_example.parse::<i64>() {


                            if raw_example.starts_with('0') && raw_example.len() > 1 {
                                toml_edit::Value::from(raw_example)
                            } else {
                                toml_edit::Value::from(n)
                            }
                        } else if let Ok(f) = raw_example.parse::<f64>() {
                            toml_edit::Value::from(f)
                        } else if (raw_example.starts_with('[') && raw_example.ends_with(']'))
                            || (raw_example.starts_with('{') && raw_example.ends_with('}'))
                        {

                            match raw_example.parse::<toml_edit::Value>() {
                                Ok(v) => v,
                                Err(_) => toml_edit::Value::from(raw_example),
                            }
                        } else {
                            toml_edit::Value::from(raw_example)
                        };

                    current_table.insert(key, toml_edit::Item::Value(value));
                } else {

                    if !current_table.contains_key(key) {
                        current_table.insert(key, toml_edit::Item::Table(toml_edit::Table::new()));
                    }

                    let item = current_table
                        .get_mut(key)
                        .ok_or_else(|| format!("Failed to get table key: {}", key))?;

                    if item.is_none() {
                        *item = toml_edit::Item::Table(toml_edit::Table::new());
                    }

                    if item.is_table() {
                        current_table = item
                            .as_table_mut()
                            .ok_or_else(|| format!("Failed to access nested table: {}", key))?;
                    } else if item.is_inline_table() {
                        return Err(format!("Cannot nest section under inline table: {}", key));
                    } else {

                        *item = toml_edit::Item::Table(toml_edit::Table::new());
                        current_table = item
                            .as_table_mut()
                            .ok_or_else(|| format!("Failed to create nested table: {}", key))?;
                    }
                }
            }
        }
        Ok(doc.to_string())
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
        use toml_edit::value as toml_value;
        self.write_back_item(section, field, toml_value(value))
            .await
    }


    pub async fn write_back_bool(&self, section: &str, field: &str, value: bool) -> Result<()> {
        use toml_edit::value as toml_value;
        self.write_back_item(section, field, toml_value(value))
            .await
    }


    async fn write_back_item(
        &self,
        section: &str,
        field: &str,
        value: toml_edit::Item,
    ) -> Result<()> {
        use toml_edit::DocumentMut;
        let content = tokio::fs::read_to_string(self.config_path.as_ref()).await?;


        let now = chrono::Local::now().format("%Y%m%d%H%M%S").to_string();
        let backup_path = format!("{}.{}", self.config_path.as_ref(), now);
        if let Err(e) = tokio::fs::copy(self.config_path.as_ref(), &backup_path).await {
            eprintln!("Failed to create config backup at {}: {}", backup_path, e);
        } else {
            eprintln!("Created config backup: {}", backup_path);
        }

        let mut doc = content.parse::<DocumentMut>()?;
        let parts: Vec<&str> = section.split('.').collect();
        let mut current_table = doc.as_table_mut();

        for part in parts {
            if !current_table.contains_key(part) {
                current_table.insert(part, toml_edit::Item::Table(toml_edit::Table::new()));
            }
            let item = current_table
                .get_mut(part)
                .ok_or_else(|| anyhow::anyhow!("Missing section part: {}", part))?;
            if item.is_none() {
                *item = toml_edit::Item::Table(toml_edit::Table::new());
            }
            if !item.is_table() {
                return Err(anyhow::anyhow!("Path conflict at section part: {}", part));
            }
            current_table = item.as_table_mut().ok_or_else(|| {
                anyhow::anyhow!("Failed to access nested table for section part: {}", part)
            })?;
        }

        current_table.insert(field, value);


        let tmp_path = format!("{}.tmp", self.config_path.as_ref());
        tokio::fs::write(&tmp_path, doc.to_string())
            .await
            .map_err(|e| anyhow::anyhow!("Failed to write temporary config file: {}", e))?;

        if let Err(e) = tokio::fs::rename(&tmp_path, self.config_path.as_ref()).await {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(anyhow::anyhow!(
                "Failed to rename temporary config file: {}",
                e
            ));
        }

        eprintln!(
            "Successfully updated config item [{}] {} in {}",
            section, field, self.config_path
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
        "host = \"127.0.0.1\"\nport = 8080\nmultiline = \"hello\"\n"
    }

    #[tokio::test]
    async fn test_base_config_manager_new_with_str()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let tmp_dir = std::env::temp_dir();
        let config_path_buf = tmp_dir.join("test_config_infra_str.toml");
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
        let config_path_buf = tmp_dir.join("test_config_infra_new.toml");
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
        let parsed: toml::Value = toml::from_str(&output)?;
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

        let wrapped = format!("[sftp_test]\n{}", output);
        let parsed: toml::Value = toml::from_str(&wrapped)?;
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
