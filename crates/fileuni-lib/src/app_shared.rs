use crate::{
    ManagedServiceCommandOptions, ServiceAction, ServiceInstallLevel,
    execute_managed_service_command,
};
use std::collections::HashMap;
use std::path::Path;
use yh_config_aggregator::admin::handler::ConfigNoteEntry;

pub const DEFAULT_WEB_UI_URL: &str = "http://localhost:19000/";
pub const TEMP_ACCESS_WEB_UI_URL: &str = "http://0.0.0.0:19000/";

#[derive(Debug, serde::Serialize)]
#[cfg_attr(debug_assertions, derive(utoipa::ToSchema))]
pub struct OSInfo {
    pub os_type: String,
    pub os_version: Option<String>,
    pub kernel_version: Option<String>,
    pub arch: String,
    pub logical_cpu_count: usize,
    pub physical_cpu_count: Option<usize>,
    pub total_memory_bytes: u64,
    pub suggested_performance_template: String,
    pub support_service: bool,
    pub nixos_hint: bool,
    pub is_mobile: bool,
}

#[derive(Debug, serde::Serialize)]
pub struct TempAccessStatus {
    pub enabled: bool,
    pub url: String,
}


pub fn get_os_info() -> OSInfo {
    let os_type = std::env::consts::OS.to_string();
    let arch = std::env::consts::ARCH.to_string();
    let is_mobile = matches!(os_type.as_str(), "ios" | "android");
    let os_version = detect_os_version(&os_type);
    let kernel_version = detect_kernel_version();
    let mut system = sysinfo::System::new_all();
    system.refresh_memory();
    system.refresh_cpu_all();
    let logical_cpu_count = system.cpus().len();
    let physical_cpu_count = system.physical_core_count();
    let total_memory_bytes = system.total_memory();
    let suggested_performance_template = suggest_performance_template(
        &os_type,
        &arch,
        total_memory_bytes,
        logical_cpu_count,
        physical_cpu_count,
    )
    .to_string();
    let nixos_hint = if os_type == "linux" {
        if Path::new("/etc/NIXOS").exists() {
            true
        } else {
            match std::fs::read_to_string("/etc/os-release") {
                Ok(content) => content.contains("ID=nixos"),
                Err(_) => false,
            }
        }
    } else {
        false
    };
    let support_service = matches!(os_type.as_str(), "linux" | "windows" | "macos" | "freebsd");
    OSInfo {
        os_type,
        os_version,
        kernel_version,
        arch,
        logical_cpu_count,
        physical_cpu_count,
        total_memory_bytes,
        suggested_performance_template,
        support_service,
        nixos_hint,
        is_mobile,
    }
}

fn suggest_performance_template(
    os_type: &str,
    arch: &str,
    total_memory_bytes: u64,
    logical_cpu_count: usize,
    physical_cpu_count: Option<usize>,
) -> &'static str {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

    let total_memory_gib = (total_memory_bytes as f64) / GIB;
    let physical_cores = physical_cpu_count.unwrap_or(logical_cpu_count);
    let is_x86_64 = arch == "x86_64";
    let is_apple_silicon = os_type == "macos" && matches!(arch, "aarch64" | "arm64");
    let allow_performance_template = is_x86_64 || is_apple_silicon;

    if !allow_performance_template {
        return if total_memory_gib >= 6.0 && logical_cpu_count >= 4 {
            "lightweight"
        } else {
            "constrained"
        };
    }

    if total_memory_gib >= 24.0 && logical_cpu_count >= 12 && physical_cores >= 8 {
        return "performance-high-concurrency";
    }

    if total_memory_gib >= 12.0 && logical_cpu_count >= 8 && physical_cores >= 4 {
        return "performance-low-concurrency";
    }

    if total_memory_gib >= 6.0 && logical_cpu_count >= 4 {
        return "lightweight";
    }

    "constrained"
}

fn detect_os_version(os_type: &str) -> Option<String> {

    if let Some(value) = sysinfo::System::long_os_version() {
        let trimmed = value.trim().to_string();
        if !trimmed.is_empty() {
            return Some(trimmed);
        }
    }
    if let Some(value) = sysinfo::System::os_version() {
        let trimmed = value.trim().to_string();
        if !trimmed.is_empty() {
            return Some(trimmed);
        }
    }


    if os_type == "linux"
        && let Ok(content) = std::fs::read_to_string("/etc/os-release")
        && let Some(value) = parse_os_release_pretty_name(&content)
    {
        return Some(value);
    }

    None
}

fn detect_kernel_version() -> Option<String> {
    sysinfo::System::kernel_version().and_then(|value| {
        let trimmed = value.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    })
}

fn parse_os_release_pretty_name(content: &str) -> Option<String> {
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if let Some(value) = line.strip_prefix("PRETTY_NAME=") {
            return Some(value.trim().trim_matches('"').to_string());
        }
    }
    None
}

pub fn get_temp_access_status(enabled: bool) -> TempAccessStatus {
    let url = if enabled {
        TEMP_ACCESS_WEB_UI_URL.to_string()
    } else {
        String::new()
    };
    TempAccessStatus { enabled, url }
}

pub fn create_temp_access_url(enabled: bool) -> std::result::Result<String, String> {
    if enabled {
        Ok(TEMP_ACCESS_WEB_UI_URL.to_string())
    } else {
        Err("Temporary access is not enabled. Please enable it first.".to_string())
    }
}

pub async fn require_existing_runtime_dir(
    runtime_dir: Option<&str>,
    auto_create: bool,
) -> std::result::Result<crate::startup_orchestrator::ResolvedRuntimePaths, String> {
    crate::resolve_runtime_paths(runtime_dir, auto_create).await
}

pub async fn install_service_with_default_label(
    runtime_dir: &str,
    service_level: ServiceInstallLevel,
    autostart: bool,
) -> std::result::Result<String, String> {
    let options = ManagedServiceCommandOptions {
        action: ServiceAction::Install,
        runtime_dir: Some(runtime_dir),
        service_label: None,
        service_user: None,
        service_level,
        service_autostart: autostart,
        service_working_dir: None,
    };
    execute_managed_service_command(options)
        .await
        .map_err(|e| format!("Failed to install service: {}", e))
}

pub async fn uninstall_service_with_default_label(
    _runtime_dir: Option<&str>,
) -> std::result::Result<String, String> {
    let options = ManagedServiceCommandOptions {
        action: ServiceAction::Uninstall,
        runtime_dir: None,
        service_label: None,
        service_user: None,
        service_level: ServiceInstallLevel::System,
        service_autostart: true,
        service_working_dir: None,
    };
    execute_managed_service_command(options)
        .await
        .map_err(|e| format!("Failed to uninstall service: {}", e))
}

pub async fn run_config_test_for_path(config_path: &str) -> std::result::Result<(), String> {
    yh_config_aggregator::run_config_test(config_path)
        .await
        .map_err(|e| e.to_string())
}

#[derive(Debug, serde::Serialize)]
pub struct ConfigDocumentPayload {
    pub config_path: String,
    pub content: String,
    pub format: String,
    pub yaml_content: String,
}

pub async fn load_config_document(
    config_path: &str,
) -> std::result::Result<ConfigDocumentPayload, String> {
    let resolved = yh_config_infra::format::resolve_config_path(Path::new(config_path))?;
    if !resolved.exists() {
        return Err(format!(
            "Configuration file does not exist: {}",
            resolved.display()
        ));
    }
    let content = tokio::fs::read_to_string(&resolved)
        .await
        .map_err(|e| format!("Failed to read config: {}", e))?;
    let format = yh_config_infra::format::ConfigFormat::from_path(&resolved)
        .ok_or_else(|| format!("Unsupported config file format: {}", resolved.display()))?;
    let yaml_content = if format == yh_config_infra::format::ConfigFormat::Yaml {
        content.clone()
    } else {
        let mut value = yh_config_infra::format::parse_config_content(&content, format)?;
        if let Ok(template) = yh_config_infra::format::parse_config_content(
            &yh_config_aggregator::export_full_example_config(),
            yh_config_infra::format::ConfigFormat::Yaml,
        ) {
            yh_config_infra::format::align_empty_containers(&mut value, &template);
        }
        yh_config_infra::format::serialize_yaml(&value)?
    };
    Ok(ConfigDocumentPayload {
        config_path: yh_config_infra::utils::path_to_string(&resolved),
        content,
        format: format.name().to_string(),
        yaml_content,
    })
}

pub async fn load_config_content(config_path: &str) -> std::result::Result<String, String> {
    let resolved = yh_config_infra::format::resolve_config_path(Path::new(config_path))?;
    if !resolved.exists() {
        return Err(format!(
            "Configuration file does not exist: {}",
            resolved.display()
        ));
    }
    let content = tokio::fs::read_to_string(&resolved)
        .await
        .map_err(|e| format!("Failed to read config: {}", e))?;
    let format = yh_config_infra::format::ConfigFormat::from_path(&resolved)
        .ok_or_else(|| format!("Unsupported config file format: {}", resolved.display()))?;
    if format == yh_config_infra::format::ConfigFormat::Yaml {
        return Ok(content);
    }
    let mut value = yh_config_infra::format::parse_config_content(&content, format)?;
    if let Ok(template) = yh_config_infra::format::parse_config_content(
        &yh_config_aggregator::export_full_example_config(),
        yh_config_infra::format::ConfigFormat::Yaml,
    ) {
        yh_config_infra::format::align_empty_containers(&mut value, &template);
    }
    yh_config_infra::format::serialize_yaml(&value)
}

pub async fn save_config_content(
    config_path: &str,
    content: &str,
) -> std::result::Result<(), String> {
    save_config_content_format(config_path, content, "yaml")
        .await
        .map(|_| ())
}

pub async fn save_config_content_format(
    config_path: &str,
    content: &str,
    format: &str,
) -> std::result::Result<String, String> {
    let format = yh_config_infra::format::ConfigFormat::from_name(format)
        .ok_or_else(|| format!("Unsupported config format '{}'. Only yaml and lua are supported.", format))?;
    yh_config_aggregator::orchestrator::ConfigSaveManager::new(config_path)
        .save_config_format(content, format)
        .await
}


pub async fn test_config_content_detailed(
    content: &str,
) -> std::result::Result<Vec<yh_config_aggregator::orchestrator::ConfigError>, String> {
    test_config_content_detailed_format(content, "yaml").await
}

pub async fn test_config_content_detailed_format(
    content: &str,
    format: &str,
) -> std::result::Result<Vec<yh_config_aggregator::orchestrator::ConfigError>, String> {
    let format = yh_config_infra::format::ConfigFormat::from_name(format)
        .ok_or_else(|| format!("Unsupported config format '{}'. Only yaml and lua are supported.", format))?;
    match yh_config_aggregator::orchestrator::run_config_test_with_content_format(content, format).await {
        Ok(()) => Ok(Vec::new()),
        Err(errors) => Ok(errors),
    }
}

pub async fn test_config_content(content: &str) -> std::result::Result<Vec<String>, String> {
    let errors = test_config_content_detailed(content).await?;
    Ok(errors
        .into_iter()
        .map(|e| {
            if let Some(key) = e.key {
                format!("{} ({}:{}): {}", key, e.line, e.column, e.message)
            } else {
                format!("({}:{}): {}", e.line, e.column, e.message)
            }
        })
        .collect())
}

async fn validate_directory_for_selection(path: &str) -> std::result::Result<bool, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Ok(false);
    }
    let candidate = Path::new(trimmed);
    if candidate.exists() {
        let metadata = tokio::fs::metadata(candidate)
            .await
            .map_err(|e| format!("Failed to read selected path metadata: {}", e))?;
        Ok(metadata.is_dir())
    } else {
        match candidate.parent() {
            Some(parent) => {
                if parent.as_os_str().is_empty() {
                    Ok(true)
                } else {
                    Ok(parent.exists())
                }
            }
            None => Ok(false),
        }
    }
}

pub async fn validate_runtime_dir_path_for_selection(
    path: &str,
) -> std::result::Result<bool, String> {
    validate_directory_for_selection(path).await
}

pub fn get_config_notes() -> HashMap<String, ConfigNoteEntry> {
    let metadata = yh_config_aggregator::get_all_config_metadata();
    let mut notes = HashMap::new();
    for m in metadata {
        notes.insert(
            m.key.to_string(),
            ConfigNoteEntry {
                desc_zh: m.desc_zh.to_string(),
                desc_en: m.desc_en.to_string(),
                example: m.example.to_string(),
            },
        );
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_os_info() {
        let os_info = get_os_info();

        assert!(!os_info.os_type.is_empty());

        if os_info.os_type == "linux" {

            let _ = os_info.nixos_hint;
        }

        let supported = matches!(
            os_info.os_type.as_str(),
            "linux" | "windows" | "macos" | "freebsd"
        );
        assert_eq!(os_info.support_service, supported);
    }

    #[test]
    fn test_temp_access_status_disabled() {
        let status = get_temp_access_status(false);
        assert!(!status.enabled);
        assert!(status.url.is_empty());
    }

    #[test]
    fn test_temp_access_status_enabled() {
        let status = get_temp_access_status(true);
        assert!(status.enabled);
        assert_eq!(status.url, TEMP_ACCESS_WEB_UI_URL);
    }

    #[test]
    fn test_create_temp_access_url_disabled() {
        let result = create_temp_access_url(false);
        assert!(result.is_err());
        if let Err(err) = result {
            assert!(err.contains("not enabled"));
        }
    }
    #[test]
    fn test_create_temp_access_url_enabled() -> Result<(), String> {
        let url = create_temp_access_url(true)?;
        assert_eq!(url, TEMP_ACCESS_WEB_UI_URL);
        Ok(())
    }
    #[test]
    fn test_default_urls() {

        assert!(DEFAULT_WEB_UI_URL.starts_with("http://"));
        assert!(DEFAULT_WEB_UI_URL.contains(":19000"));
        assert!(DEFAULT_WEB_UI_URL.ends_with('/'));

        assert!(TEMP_ACCESS_WEB_UI_URL.starts_with("http://"));
        assert!(TEMP_ACCESS_WEB_UI_URL.contains("0.0.0.0"));
        assert!(TEMP_ACCESS_WEB_UI_URL.ends_with('/'));
    }
}
