use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::startup_orchestrator::RUN_DATA_CONFIG_FILE_NAME;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeDirPayload {
    pub runtime_dir: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RuntimeDirInspectionPayload {
    pub runtime_dir: String,
    pub config_path: String,
    pub config_exists: bool,
    pub runtime_dir_exists: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstallationStatusPayload {
    pub runtime_dir: String,
    pub config_path: String,
    pub config_exists: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RuntimeDirPresetsPayload {
    pub current_runtime_dir: String,
    pub default_runtime_dir: String,
}

fn normalize_runtime_dir(path: PathBuf) -> Result<PathBuf, String> {
    let absolute = if path.is_absolute() {
        path
    } else {
        std::env::current_dir()
            .map_err(|e| format!("Failed to resolve current working directory: {}", e))?
            .join(path)
    };

    if absolute.exists() {
        std::fs::canonicalize(&absolute).map_err(|e| {
            format!(
                "Failed to canonicalize runtime directory '{}': {}",
                absolute.display(),
                e
            )
        })
    } else {
        Ok(absolute)
    }
}

pub fn default_runtime_dir_payload() -> Result<RuntimeDirPayload, String> {
    let runtime_dir_path = yh_config_infra::utils::resolve_runtime_dir(None)?;
    Ok(RuntimeDirPayload {
        runtime_dir: yh_config_infra::utils::path_to_string(&runtime_dir_path),
    })
}

pub fn build_runtime_dir_payload(runtime_dir: &str) -> Result<RuntimeDirPayload, String> {
    let runtime_dir_path = yh_config_infra::utils::resolve_runtime_dir(Some(runtime_dir))?;
    let runtime_dir = normalize_runtime_dir(runtime_dir_path)?;

    Ok(RuntimeDirPayload {
        runtime_dir: yh_config_infra::utils::path_to_string(&runtime_dir),
    })
}

pub fn build_runtime_dir_inspection(
    runtime_dir: &str,
) -> Result<RuntimeDirInspectionPayload, String> {
    let payload = build_runtime_dir_payload(runtime_dir)?;
    let runtime_dir_path = PathBuf::from(&payload.runtime_dir);
    let config_path = runtime_dir_path.join(RUN_DATA_CONFIG_FILE_NAME);

    Ok(RuntimeDirInspectionPayload {
        runtime_dir: payload.runtime_dir,
        config_path: yh_config_infra::utils::path_to_string(&config_path),
        config_exists: config_path.is_file(),
        runtime_dir_exists: runtime_dir_path.is_dir(),
    })
}

pub fn build_installation_status(runtime_dir: &str) -> Result<InstallationStatusPayload, String> {
    let inspected = build_runtime_dir_inspection(runtime_dir)?;

    Ok(InstallationStatusPayload {
        runtime_dir: inspected.runtime_dir,
        config_path: inspected.config_path,
        config_exists: inspected.config_exists,
    })
}

pub fn build_runtime_dir_presets(
    current_runtime_dir: Option<&str>,
) -> Result<RuntimeDirPresetsPayload, String> {
    let current = build_runtime_dir_payload(current_runtime_dir.unwrap_or(""))?;
    let defaults = default_runtime_dir_payload()?;

    Ok(RuntimeDirPresetsPayload {
        current_runtime_dir: current.runtime_dir,
        default_runtime_dir: defaults.runtime_dir,
    })
}

pub async fn ensure_runtime_dir_inspection(
    runtime_dir: &str,
) -> Result<RuntimeDirInspectionPayload, String> {
    let resolved = crate::prepare_runtime_paths(Some(runtime_dir), true).await?;
    let config_exists = Path::new(&resolved.config_path).is_file();
    let runtime_dir_exists = Path::new(&resolved.runtime_dir).is_dir();

    Ok(RuntimeDirInspectionPayload {
        runtime_dir: resolved.runtime_dir,
        config_path: resolved.config_path,
        config_exists,
        runtime_dir_exists,
    })
}

pub async fn validate_runtime_dir_for_selection(runtime_dir: &str) -> Result<bool, String> {
    let runtime_trimmed = runtime_dir.trim();
    if runtime_trimmed.is_empty() {
        return Ok(true);
    }
    let resolved = yh_config_infra::utils::resolve_runtime_dir(Some(runtime_trimmed))?;
    let runtime_path_str = yh_config_infra::utils::path_to_string(&resolved);
    crate::validate_runtime_dir_path_for_selection(&runtime_path_str).await
}

pub async fn validate_or_prepare_runtime_dir(
    runtime_dir: &str,
    auto_create: bool,
) -> Result<bool, String> {
    let runtime_trimmed = runtime_dir.trim();
    let runtime_path = yh_config_infra::utils::resolve_runtime_dir(Some(runtime_trimmed))?;

    if !auto_create {
        if !runtime_path.exists() {
            return Ok(false);
        }
        let runtime_meta = tokio::fs::metadata(&runtime_path)
            .await
            .map_err(|e| format!("Failed to read runtime directory metadata: {}", e))?;
        if !runtime_meta.is_dir() {
            return Ok(false);
        }


        crate::prepare_runtime_paths(Some(runtime_trimmed), false).await?;
        return Ok(true);
    }

    let valid = validate_runtime_dir_for_selection(runtime_trimmed).await?;
    if !valid {
        return Ok(false);
    }
    crate::prepare_runtime_paths(Some(runtime_trimmed), true)
        .await
        .map(|_| true)
}
