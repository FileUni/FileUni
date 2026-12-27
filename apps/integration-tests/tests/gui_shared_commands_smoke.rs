mod common;

use fileuni_lib::{ensure_runtime_dir_inspection, validate_or_prepare_runtime_dir};
use yh_config_aggregator::{verify_database_roundtrip, verify_kv_connection};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gui_shared_commands_smoke_validates_and_prepares_runtime_dir() -> Result<(), String> {
    let workspace = tempfile::tempdir()
        .map_err(|e| format!("failed to create temp dir for GUI shared runtime test: {e}"))?;
    let runtime_dir = workspace.path().join("runtime");
    let runtime_dir_str = runtime_dir.to_string_lossy().to_string();

    if validate_or_prepare_runtime_dir(&runtime_dir_str, false).await? {
        return Err("runtime dir should not validate before it exists".to_string());
    }

    if !validate_or_prepare_runtime_dir(&runtime_dir_str, true).await? {
        return Err("runtime dir should be creatable with auto_create=true".to_string());
    }

    let inspection = ensure_runtime_dir_inspection(&runtime_dir_str).await?;
    if !inspection.runtime_dir_exists || inspection.config_exists {
        return Err(format!(
            "unexpected runtime dir inspection after GUI-style prepare: {:?}",
            inspection
        ));
    }
    if !inspection.config_path.ends_with("config.toml") {
        return Err(format!(
            "unexpected GUI runtime config path after prepare: {}",
            inspection.config_path
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gui_shared_commands_smoke_checks_database_and_kv_connectivity() -> Result<(), String> {
    let workspace = tempfile::tempdir().map_err(|e| {
        format!("failed to create temp dir for GUI shared DB/KV connectivity test: {e}")
    })?;
    let sqlite_path = workspace.path().join("gui-shared-check.db");
    let sqlite_dsn = format!("sqlite://{}", sqlite_path.to_string_lossy());

    verify_database_roundtrip("sqlite", &sqlite_dsn).await?;

    let kv_error = verify_kv_connection("redis", "not-a-redis-url").await;
    match kv_error {
        Ok(()) => {
            return Err(
                "expected invalid Redis URL to fail GUI shared KV connectivity check".to_string(),
            );
        }
        Err(error) => {
            if !error.contains("Invalid Redis URL") {
                return Err(format!(
                    "unexpected GUI shared KV connectivity error message: {}",
                    error
                ));
            }
        }
    }

    Ok(())
}
