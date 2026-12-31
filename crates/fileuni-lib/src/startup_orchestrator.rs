use crate::{ServerCore, ServerHandle};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

pub const RUN_DATA_CONFIG_FILE_NAME: &str = yh_config_infra::DEFAULT_CONFIG_FILE;

async fn ensure_runtime_dir_exists(
    target: &Path,
    display: &str,
    auto_create: bool,
) -> std::result::Result<(), String> {
    match tokio::fs::metadata(target).await {
        Ok(metadata) => {
            if !metadata.is_dir() {
                return Err(format!("Path is not a directory: {}", display));
            }
        }
        Err(_) => {
            if !auto_create {
                return Err(format!(
                    "RUNTIME_INIT_REQUIRED: directory does not exist: {}",
                    display
                ));
            }
            tokio::fs::create_dir_all(target)
                .await
                .map_err(|e| format!("Failed to create directory '{}': {}", display, e))?;
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ResolvedRuntimePaths {
    pub config_path: String,
    pub runtime_dir: String,
}


pub async fn prepare_runtime_paths(
    runtime_dir: Option<&str>,
    auto_create: bool,
) -> std::result::Result<ResolvedRuntimePaths, String> {
    let runtime_dir_path = yh_config_infra::utils::resolve_runtime_dir(runtime_dir)?;
    if runtime_dir_path.as_os_str().is_empty() {
        return Err("Runtime directory path cannot be empty".to_string());
    }

    let runtime_dir_display = yh_config_infra::utils::path_to_string(&runtime_dir_path);
    ensure_runtime_dir_exists(&runtime_dir_path, &runtime_dir_display, auto_create).await?;

    let canonical_runtime_dir = tokio::fs::canonicalize(&runtime_dir_path)
        .await
        .unwrap_or(runtime_dir_path);
    let runtime_dir_str = yh_config_infra::utils::path_to_string(&canonical_runtime_dir);


    yh_config_infra::utils::set_runtime_dir(&runtime_dir_str)?;

    let requested_config_path = canonical_runtime_dir.join(RUN_DATA_CONFIG_FILE_NAME);
    let config_path =
        yh_config_infra::format::resolve_config_path(&requested_config_path)?;
    Ok(ResolvedRuntimePaths {
        config_path: yh_config_infra::utils::path_to_string(&config_path),
        runtime_dir: runtime_dir_str,
    })
}

pub async fn is_setup_completed(runtime_dir: Option<&str>) -> std::result::Result<bool, String> {
    let prepared = prepare_runtime_paths(runtime_dir, true).await?;
    Ok(std::path::Path::new(&prepared.config_path).is_file())
}

pub async fn resolve_runtime_paths(
    runtime_dir: Option<&str>,
    auto_create: bool,
) -> std::result::Result<ResolvedRuntimePaths, String> {
    let prepared = prepare_runtime_paths(runtime_dir, auto_create).await?;
    let config_path = std::path::PathBuf::from(&prepared.config_path);
    let config_path_display = yh_config_infra::utils::path_to_string(&config_path);
    if !config_path.exists() {
        return Err(format!(
            "RUNTIME_INIT_REQUIRED: missing config file: {}",
            config_path_display
        ));
    }

    let canonical_config = tokio::fs::canonicalize(&config_path).await.map_err(|e| {
        format!(
            "Failed to canonicalize config path '{}': {}",
            config_path_display, e
        )
    })?;
    let canonical_config_str = yh_config_infra::utils::path_to_string(&canonical_config);

    yh_config_aggregator::run_config_test(&canonical_config_str)
        .await
        .map_err(|e| format!("Config business validation failed: {}", e))?;

    let canonical_runtime_dir = canonical_config
        .parent()
        .ok_or_else(|| "Failed to derive canonical runtime directory".to_string())?
        .to_path_buf();

    Ok(ResolvedRuntimePaths {
        config_path: canonical_config_str,
        runtime_dir: yh_config_infra::utils::path_to_string(&canonical_runtime_dir),
    })
}

pub async fn resolve_config_path(
    runtime_dir: Option<&str>,
    auto_create: bool,
) -> std::result::Result<String, String> {
    resolve_runtime_paths(runtime_dir, auto_create)
        .await
        .map(|v| v.config_path)
}


pub async fn validate_config_path_strict(config_path: &str) -> std::result::Result<String, String> {
    let trimmed = config_path.trim();
    if trimmed.is_empty() {
        return Err("Config path cannot be empty".to_string());
    }
    let path = std::path::Path::new(trimmed);
    let resolved = yh_config_infra::format::resolve_config_path(path)?;
    let metadata = tokio::fs::metadata(&resolved)
        .await
        .map_err(|_| format!("Config file does not exist: {}", trimmed))?;
    if !metadata.is_file() {
        return Err(format!("Config path is not a file: {}", trimmed));
    }
    if metadata.len() == 0 {
        return Err("Config file is empty".to_string());
    }
    let canonical = tokio::fs::canonicalize(&resolved)
        .await
        .map_err(|e| format!("Failed to canonicalize config path: {}", e))?;
    let canonical_str = yh_config_infra::utils::path_to_string(&canonical);
    yh_config_aggregator::run_config_test(&canonical_str)
        .await
        .map_err(|e| format!("Config business validation failed: {}", e))?;
    Ok(canonical_str)
}


pub async fn start_server_with_timeout(
    config_path: &str,
    startup_timeout: Duration,
) -> std::result::Result<(Arc<ServerCore>, Arc<ServerHandle>), String> {
    let validated_config_path = validate_config_path_strict(config_path).await?;
    let server = Arc::new(ServerCore::new(&validated_config_path));
    let handle = server.handle();
    let (tx, rx) = tokio::sync::oneshot::channel();
    handle.set_startup_notifier(tx).await;
    let server_clone = Arc::clone(&server);
    tokio::spawn(async move {
        match tokio::time::timeout(Duration::from_secs(24 * 3600), server_clone.start()).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                yh_console_log::yhlog("error", &format!("Server error: {}", e));
            }
            Err(_) => {
                yh_console_log::yhlog("error", "Server task timed out after 24 hours");
            }
        }
    });
    match tokio::time::timeout(startup_timeout, rx).await {
        Ok(Ok(Ok(()))) => Ok((server, handle)),
        Ok(Ok(Err(e))) => Err(format!("Server startup failed: {}", e)),
        Ok(Err(_)) => Err("Startup notification channel closed unexpectedly".to_string()),
        Err(_) => Err(format!(
            "Server startup timed out after {} seconds",
            startup_timeout.as_secs()
        )),
    }
}
