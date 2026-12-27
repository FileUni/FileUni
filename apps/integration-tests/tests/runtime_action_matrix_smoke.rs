mod common;

use fileuni_lib::{RuntimeAction, default_config_path_hint, preflight_runtime_action};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn runtime_action_matrix_smoke_requires_initialization_without_config() -> Result<(), String>
{
    let workspace = tempfile::tempdir()
        .map_err(|e| format!("failed to create temp dir for runtime matrix smoke: {e}"))?;
    let runtime_dir = workspace.path().join("runtime");
    std::fs::create_dir_all(&runtime_dir)
        .map_err(|e| format!("failed to create runtime dir for runtime matrix smoke: {e}"))?;
    let runtime_dir_str = runtime_dir.to_string_lossy().to_string();

    let run_preflight =
        preflight_runtime_action(RuntimeAction::Run, Some(&runtime_dir_str)).await?;
    if !run_preflight.requires_initialization || run_preflight.context.config_exists {
        return Err(format!(
            "run preflight should require initialization for empty runtime dir: {:?}",
            run_preflight
        ));
    }

    let backup_preflight =
        preflight_runtime_action(RuntimeAction::Backup, Some(&runtime_dir_str)).await?;
    if !backup_preflight.requires_initialization || backup_preflight.context.config_exists {
        return Err(format!(
            "backup preflight should require initialization for empty runtime dir: {:?}",
            backup_preflight
        ));
    }

    let service_install_preflight =
        preflight_runtime_action(RuntimeAction::ServiceInstall, Some(&runtime_dir_str)).await?;
    if !service_install_preflight.requires_initialization {
        return Err(format!(
            "service install preflight should require initialization for empty runtime dir: {:?}",
            service_install_preflight
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn runtime_action_matrix_smoke_accepts_initialized_runtime() -> Result<(), String> {
    let workspace = tempfile::tempdir().map_err(|e| {
        format!("failed to create temp dir for initialized runtime matrix smoke: {e}")
    })?;
    let runtime_dir = workspace.path().join("runtime");
    std::fs::create_dir_all(&runtime_dir).map_err(|e| {
        format!("failed to create runtime dir for initialized runtime matrix smoke: {e}")
    })?;
    let runtime_dir_str = runtime_dir.to_string_lossy().to_string();
    let config_path = default_config_path_hint(Some(&runtime_dir_str))?;

    tokio::fs::write(
        &config_path,
        yh_config_aggregator::export_full_example_config(),
    )
    .await
    .map_err(|e| format!("failed to create config for initialized runtime state: {e}"))?;

    let run_preflight =
        preflight_runtime_action(RuntimeAction::Run, Some(&runtime_dir_str)).await?;
    if run_preflight.requires_initialization || !run_preflight.context.config_exists {
        return Err(format!(
            "run preflight should accept initialized runtime state: {:?}",
            run_preflight
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn runtime_action_matrix_smoke_keeps_runtime_session_bound_to_selected_runtime_dir()
-> Result<(), String> {
    let workspace = tempfile::tempdir()
        .map_err(|e| format!("failed to create temp dir for runtime session matrix smoke: {e}"))?;
    let runtime_a = workspace.path().join("runtime-a");
    let runtime_b = workspace.path().join("runtime-b");

    common::apply_test_runtime_config(&runtime_a, common::TestServerOptions::web_api()).await?;
    let runtime_b_str = runtime_b.to_string_lossy().to_string();
    let session = fileuni_lib::SettingsCenterSession::prepare(Some(&runtime_b_str)).await?;
    let session_context = session.context().await?;
    if session_context.runtime_dir != runtime_b_str || session_context.config_exists {
        return Err(format!(
            "runtime session should stay bound to the explicitly selected runtime dir: {:?}",
            session_context
        ));
    }

    Ok(())
}
