mod common;

use common::{TestServerOptions, apply_test_runtime_config, run_fileuni_command};

#[test]
fn cli_runtime_smoke_service_install_requires_runtime_dir() -> Result<(), String> {
    let output = run_fileuni_command(&["service", "install"])?;

    if output.status.success() {
        return Err("expected `fileuni service install` without runtime dir to fail".to_string());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.contains("`service install` requires `--runtime-dir <DIR>`.") {
        return Err(format!(
            "missing runtime-dir validation message in stderr:\n{}",
            stderr
        ));
    }

    Ok(())
}

#[test]
fn cli_runtime_smoke_service_install_requires_completed_setup() -> Result<(), String> {
    let workspace = tempfile::tempdir()
        .map_err(|e| format!("failed to create temp dir for CLI setup test: {e}"))?;
    let runtime_dir = workspace.path().join("runtime");
    std::fs::create_dir_all(&runtime_dir)
        .map_err(|e| format!("failed to create runtime dir for CLI setup test: {e}"))?;

    let output = run_fileuni_command(&[
        "service",
        "install",
        "--runtime-dir",
        runtime_dir.to_string_lossy().as_ref(),
        "--service-level",
        "user",
        "--service-autostart",
        "false",
        "--service-label",
        "io.fileuni.integration-test",
    ])?;

    if output.status.success() {
        return Err(
            "expected `service install` to fail when initial settings are incomplete".to_string(),
        );
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.contains("Runtime initialization is required before this operation can continue.") {
        return Err(format!(
            "missing setup-required guidance in stderr:\n{}",
            stderr
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cli_runtime_smoke_config_test_passes_after_settings_center_apply() -> Result<(), String> {
    let workspace = tempfile::tempdir()
        .map_err(|e| format!("failed to create temp dir for CLI config test: {e}"))?;
    let runtime_dir = workspace.path().join("runtime");
    apply_test_runtime_config(&runtime_dir, TestServerOptions::web_api()).await?;

    let output = run_fileuni_command(&[
        "--runtime-dir",
        runtime_dir.to_string_lossy().as_ref(),
        "config",
        "test",
    ])?;

    if !output.status.success() {
        return Err(format!(
            "expected `fileuni config test` to pass after settings center apply\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    if !stdout.contains("Configuration test passed") {
        return Err(format!(
            "missing successful config test confirmation in stdout:\n{}",
            stdout
        ));
    }

    Ok(())
}
