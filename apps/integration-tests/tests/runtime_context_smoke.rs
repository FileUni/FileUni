mod common;

use common::{TestServerOptions, apply_test_runtime_config};
use fileuni_lib::{
    RuntimeAction, SettingsCenterSession, default_config_path_hint, inspect_runtime_context,
    preflight_runtime_action,
};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn runtime_context_smoke_tracks_runtime_initialization() -> Result<(), String> {
    let workspace = tempfile::tempdir()
        .map_err(|e| format!("failed to create temp dir for runtime context smoke: {e}"))?;
    let runtime_dir = workspace.path().join("runtime");
    std::fs::create_dir_all(&runtime_dir)
        .map_err(|e| format!("failed to create runtime dir for runtime context smoke: {e}"))?;
    let runtime_dir_str = runtime_dir.to_string_lossy().to_string();

    let initial = inspect_runtime_context(&runtime_dir_str)?;
    if initial.config_exists {
        return Err(format!(
            "unexpected initial runtime context before initialization: {:?}",
            initial
        ));
    }

    let session = SettingsCenterSession::prepare(Some(&runtime_dir_str)).await?;
    let session_context = session.context().await?;
    if session_context.config_exists {
        return Err(format!(
            "unexpected runtime session context before initialization: {:?}",
            session_context
        ));
    }

    apply_test_runtime_config(&runtime_dir, TestServerOptions::web_api()).await?;

    let hint = default_config_path_hint(Some(&runtime_dir_str))?;
    if !hint.ends_with("config.toml") {
        return Err(format!("unexpected default config path hint: {hint}"));
    }

    let ready = session.ready_context().await?;
    if !ready.config_exists {
        return Err(format!(
            "unexpected ready runtime context after initialization: {:?}",
            ready
        ));
    }

    if !session.is_completed().await? {
        return Err("runtime session should be marked completed after config exists".to_string());
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn runtime_context_smoke_requires_initialization_when_config_is_missing() -> Result<(), String>
{
    let workspace = tempfile::tempdir()
        .map_err(|e| format!("failed to create temp dir for runtime initialization smoke: {e}"))?;
    let runtime_dir = workspace.path().join("runtime");
    std::fs::create_dir_all(&runtime_dir).map_err(|e| {
        format!("failed to create runtime dir for runtime initialization smoke: {e}")
    })?;
    let runtime_dir_str = runtime_dir.to_string_lossy().to_string();

    let preflight = preflight_runtime_action(RuntimeAction::Run, Some(&runtime_dir_str)).await?;
    if !preflight.requires_initialization || preflight.context.config_exists {
        return Err(format!(
            "run preflight should require initialization for missing config.toml: {:?}",
            preflight
        ));
    }

    Ok(())
}
