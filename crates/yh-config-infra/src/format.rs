use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigFormat {
    Yaml,
    Lua,
}

impl ConfigFormat {
    pub fn name(&self) -> &'static str {
        match self {
            ConfigFormat::Yaml => "yaml",
            ConfigFormat::Lua => "lua",
        }
    }

    pub fn from_extension(extension: &str) -> Option<Self> {
        match extension.to_ascii_lowercase().as_str() {
            "yml" | "yaml" => Some(ConfigFormat::Yaml),
            "lua" => Some(ConfigFormat::Lua),
            _ => None,
        }
    }

    pub fn from_path(path: &Path) -> Option<Self> {
        path.extension()
            .and_then(|value| value.to_str())
            .and_then(Self::from_extension)
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "yaml" | "yml" => Some(ConfigFormat::Yaml),
            "lua" => Some(ConfigFormat::Lua),
            _ => None,
        }
    }
}

fn sibling_with_extension(path: &Path, extension: &str) -> PathBuf {
    let stem = path
        .file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "config".to_string());
    let file_name = format!("{}.{}", stem, extension);
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(file_name),
        _ => PathBuf::from(file_name),
    }
}

pub fn resolve_config_path(path: &Path) -> Result<PathBuf, String> {
    let candidates: Vec<PathBuf> = ["yml", "yaml", "lua"]
        .iter()
        .map(|extension| sibling_with_extension(path, extension))
        .filter(|candidate| candidate.is_file())
        .collect();
    if candidates.len() > 1 {
        let names = candidates
            .iter()
            .map(|candidate| candidate.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "Multiple config files exist: {}. Keep only one of config.yml, config.yaml or config.lua and delete the others.",
            names
        ));
    }
    if let Some(candidate) = candidates.into_iter().next() {
        return Ok(candidate);
    }
    let toml_sibling = sibling_with_extension(path, "toml");
    let requested_toml = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.eq_ignore_ascii_case("toml"))
        .unwrap_or(false);
    if requested_toml || toml_sibling.is_file() {
        return Err(format!(
            "config.toml is no longer supported: {}. Convert it to config.yml (YAML) or config.lua (Lua).",
            toml_sibling.display()
        ));
    }
    if path.is_file() && ConfigFormat::from_path(path).is_none() {
        return Err(format!(
            "Unsupported config file format: {}. Only .yml, .yaml and .lua are supported.",
            path.display()
        ));
    }
    Ok(path.to_path_buf())
}

pub fn parse_config_content(content: &str, format: ConfigFormat) -> Result<Value, String> {
    if content.trim().is_empty() {
        return Err("Configuration content is empty".to_string());
    }
    let value = match format {
        ConfigFormat::Yaml => serde_norway::from_str::<Value>(content)
            .map_err(|error| format!("YAML parse error: {}", error))?,
        ConfigFormat::Lua => parse_lua_config(content)?,
    };
    if !value.is_object() {
        return Err(format!(
            "{} config must be a mapping/table at the top level",
            format.name()
        ));
    }
    Ok(value)
}

fn parse_lua_config(content: &str) -> Result<Value, String> {
    use mlua::{HookTriggers, Lua, LuaOptions, LuaSerdeExt, StdLib, Value as LuaValue, VmState};
    let lua = Lua::new_with(
        StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8,
        LuaOptions::default(),
    )
    .map_err(|error| format!("Lua init error: {}", error))?;
    lua.set_memory_limit(32 * 1024 * 1024)
        .map_err(|error| format!("Lua memory limit error: {}", error))?;
    let deadline = Instant::now() + Duration::from_secs(2);
    let instructions = std::cell::Cell::new(0u64);
    lua.set_hook(
        HookTriggers::new().every_nth_instruction(10000),
        move |_, _| {
            instructions.set(instructions.get() + 10000);
            if instructions.get() > 20_000_000 || Instant::now() > deadline {
                return Err(mlua::Error::RuntimeError(
                    "Lua config execution limit exceeded".to_string(),
                ));
            }
            Ok(VmState::Continue)
        },
    )
    .map_err(|error| format!("Lua hook error: {}", error))?;
    let value: LuaValue = lua
        .load(content)
        .set_name("config.lua")
        .eval()
        .map_err(|error| format!("Lua parse error: {}", error))?;
    if !matches!(value, LuaValue::Table(_)) {
        return Err("Lua config must return a table: return { ... }".to_string());
    }
    lua.from_value(value)
        .map_err(|error| format!("Lua config conversion error: {}", error))
}

pub fn align_empty_containers(value: &mut Value, template: &Value) {
    if value.as_object().is_some_and(|map| map.is_empty()) && template.is_array() {
        *value = Value::Array(Vec::new());
        return;
    }
    if value.as_array().is_some_and(|items| items.is_empty()) && template.is_object() {
        *value = Value::Object(Default::default());
        return;
    }
    match (value, template) {
        (Value::Object(map), Value::Object(template_map)) => {
            for (key, child) in map.iter_mut() {
                if let Some(template_child) = template_map.get(key) {
                    align_empty_containers(child, template_child);
                }
            }
        }
        (Value::Array(items), Value::Array(template_items)) => {
            if let Some(template_child) = template_items.first() {
                for child in items.iter_mut() {
                    align_empty_containers(child, template_child);
                }
            }
        }
        _ => {}
    }
}

pub fn serialize_yaml(value: &Value) -> Result<String, String> {
    serde_norway::to_string(value).map_err(|error| format!("YAML serialize error: {}", error))
}

pub fn set_value_at_path(value: &mut Value, keys: &[String], new_value: Value) -> Result<(), String> {
    if keys.is_empty() {
        return Err("Config key path cannot be empty".to_string());
    }
    let mut current = value;
    for key in &keys[..keys.len() - 1] {
        if !current.is_object() {
            return Err(format!("Config path segment '{}' is not a table", key));
        }
        current = current
            .as_object_mut()
            .expect("checked object")
            .entry(key.clone())
            .or_insert_with(|| Value::Object(Default::default()));
    }
    let last = &keys[keys.len() - 1];
    match current.as_object_mut() {
        Some(map) => {
            map.insert(last.clone(), new_value);
            Ok(())
        }
        None => Err(format!("Config path segment '{}' is not a table", last)),
    }
}

pub fn remove_value_at_path(value: &mut Value, keys: &[&str]) {
    if keys.is_empty() {
        return;
    }
    let mut current = value;
    for key in &keys[..keys.len() - 1] {
        match current.get_mut(*key) {
            Some(next) => current = next,
            None => return,
        }
    }
    if let Some(map) = current.as_object_mut() {
        map.remove(keys[keys.len() - 1]);
    }
}

pub async fn write_yaml_config(path: &Path, yaml_content: &str) -> Result<PathBuf, String> {
    let resolved = resolve_config_path(path)?;
    let format = ConfigFormat::from_path(&resolved);
    match format {
        Some(ConfigFormat::Lua) => {
            let yaml_path = sibling_with_extension(&resolved, "yml");
            let tmp_path = PathBuf::from(format!("{}.tmp", yaml_path.display()));
            tokio::fs::write(&tmp_path, yaml_content)
                .await
                .map_err(|error| format!("Failed to write temporary config file: {}", error))?;
            let backup_path = PathBuf::from(format!("{}.backup", resolved.display()));
            if backup_path.exists() {
                tokio::fs::remove_file(&backup_path).await.map_err(|error| {
                    format!("Failed to replace {}: {}", backup_path.display(), error)
                })?;
            }
            if let Err(error) = tokio::fs::rename(&resolved, &backup_path).await {
                let _ = tokio::fs::remove_file(&tmp_path).await;
                return Err(format!(
                    "Failed to rename {} to {}: {}",
                    resolved.display(),
                    backup_path.display(),
                    error
                ));
            }
            if let Err(error) = tokio::fs::rename(&tmp_path, &yaml_path).await {
                let _ = tokio::fs::rename(&backup_path, &resolved).await;
                return Err(format!("Failed to replace config file: {}", error));
            }
            Ok(yaml_path)
        }
        _ => {
            let target = if resolved.is_file() {
                resolved
            } else {
                sibling_with_extension(&resolved, "yml")
            };
            crate::utils::atomic_write_file(&target, yaml_content).await?;
            Ok(target)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaml_and_lua_parse_to_same_value() {
        let yaml = parse_config_content(
            "server:\n  main_port: 8080\n  hosts:\n    - a\n    - b\nflag: true\n",
            ConfigFormat::Yaml,
        )
        .expect("yaml parses");
        let lua = parse_config_content(
            "local port = 8000 + 80\nreturn { server = { main_port = port, hosts = { 'a', 'b' } }, flag = true }",
            ConfigFormat::Lua,
        )
        .expect("lua parses");
        assert_eq!(yaml, lua);
    }

    #[test]
    fn lua_sandbox_blocks_os_io_package_debug() {
        for source in [
            "return { value = os.execute('echo hi') }",
            "return { value = io.open('/etc/passwd') }",
            "return { value = require('os') }",
            "return { value = debug.getinfo(1) }",
            "return { value = loadstring('return 1') }",
        ] {
            assert!(
                parse_config_content(source, ConfigFormat::Lua).is_err(),
                "should be blocked: {}",
                source
            );
        }
    }

    #[test]
    fn lua_infinite_loop_is_stopped() {
        let result = parse_config_content("while true do end", ConfigFormat::Lua);
        assert!(result.is_err());
    }

    #[test]
    fn resolve_rejects_yaml_and_lua_together() {
        let dir = std::env::temp_dir().join(format!("fileuni-cfg-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create dir");
        std::fs::write(dir.join("config.yml"), "a: 1\n").expect("write yml");
        std::fs::write(dir.join("config.lua"), "return { a = 1 }").expect("write lua");
        let result = resolve_config_path(&dir.join("config.yml"));
        assert!(result.is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_reports_toml_unsupported_and_yaml_wins() {
        let dir = std::env::temp_dir().join(format!("fileuni-cfg-test2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create dir");
        std::fs::write(dir.join("config.toml"), "a = 1\n").expect("write toml");
        let result = resolve_config_path(&dir.join("config.yml"));
        assert!(result.unwrap_err().contains("no longer supported"));
        std::fs::write(dir.join("config.yml"), "a: 1\n").expect("write yml");
        let resolved = resolve_config_path(&dir.join("config.toml")).expect("yaml wins");
        assert!(resolved.ends_with("config.yml"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn align_empty_containers_uses_template_shape() {
        let mut value = parse_config_content(
            "return { items = {}, opts = {}, nested = { { options = {} } } }",
            ConfigFormat::Lua,
        )
        .expect("lua parses");
        let template = parse_config_content(
            "items: []\nopts: {}\nnested:\n  - options: {}\n",
            ConfigFormat::Yaml,
        )
        .expect("yaml parses");
        align_empty_containers(&mut value, &template);
        assert_eq!(value["items"], Value::Array(Vec::new()));
        assert_eq!(value["opts"], Value::Object(Default::default()));
        assert_eq!(
            value["nested"][0]["options"],
            Value::Object(Default::default())
        );
    }

    #[tokio::test]
    async fn write_yaml_over_lua_renames_backup() {
        let dir = std::env::temp_dir().join(format!("fileuni-cfg-test3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create dir");
        std::fs::write(dir.join("config.lua"), "return { a = 1 }").expect("write lua");
        std::fs::write(dir.join("config.lua.backup"), "old").expect("write old backup");
        let written = write_yaml_config(&dir.join("config.lua"), "a: 2\n")
            .await
            .expect("write yaml");
        assert!(written.ends_with("config.yml"));
        assert_eq!(
            std::fs::read_to_string(dir.join("config.yml")).expect("read yml"),
            "a: 2\n"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("config.lua.backup")).expect("read backup"),
            "return { a = 1 }"
        );
        assert!(!dir.join("config.lua").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[tokio::test]
    async fn write_yaml_over_yaml_makes_no_backup() {
        let dir = std::env::temp_dir().join(format!("fileuni-cfg-test4-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create dir");
        std::fs::write(dir.join("config.yml"), "a: 1
").expect("write yml");
        write_yaml_config(&dir.join("config.yml"), "a: 2
")
            .await
            .expect("write yaml");
        let names: Vec<String> = std::fs::read_dir(&dir)
            .expect("read dir")
            .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["config.yml".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
