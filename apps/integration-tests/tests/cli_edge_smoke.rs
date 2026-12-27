mod common;

use common::{TestServerOptions, apply_test_runtime_config, run_fileuni_command};

#[test]
fn cli_edge_smoke_rejects_unknown_config_action() -> Result<(), String> {
    let output = run_fileuni_command(&["config", "lint"])?;
    if output.status.success() {
        return Err("expected unknown config action to fail".to_string());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.contains("Unknown config action 'lint'. Supported: test") {
        return Err(format!(
            "missing unknown config action message:\n{}",
            stderr
        ));
    }

    Ok(())
}

#[test]
fn cli_edge_smoke_rejects_unknown_backup_action() -> Result<(), String> {
    let output = run_fileuni_command(&["backup", "verify", "/tmp/example.tar.gz"])?;
    if output.status.success() {
        return Err("expected unknown backup action to fail".to_string());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.contains("Unknown backup action 'verify'. Supported: export|import") {
        return Err(format!(
            "missing unknown backup action message:\n{}",
            stderr
        ));
    }

    Ok(())
}

#[test]
fn cli_edge_smoke_requires_backup_file_argument() -> Result<(), String> {
    let output = run_fileuni_command(&["backup", "export"])?;
    if output.status.success() {
        return Err("expected missing backup file argument to fail".to_string());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.contains("Missing value for backup export <FILE>") {
        return Err(format!(
            "missing backup export file argument validation:\n{}",
            stderr
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cli_edge_smoke_reports_missing_config_when_runtime_is_uninitialized() -> Result<(), String>
{
    let workspace = tempfile::tempdir()
        .map_err(|e| format!("failed to create temp dir for CLI config edge test: {e}"))?;
    let runtime_dir = workspace.path().join("runtime");
    std::fs::create_dir_all(&runtime_dir)
        .map_err(|e| format!("failed to create runtime dir for CLI config edge test: {e}"))?;

    let runtime_dir_str = runtime_dir.to_string_lossy().to_string();
    let output = run_fileuni_command(&["-R", runtime_dir_str.as_str(), "config", "test"])?;
    if output.status.success() {
        return Err("expected config test with missing config.toml to fail".to_string());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.contains("Runtime initialization is required before this operation can continue.") {
        return Err(format!(
            "missing runtime initialization error for config test:\n{}",
            stderr
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cli_edge_smoke_surfaces_missing_backup_archive_path() -> Result<(), String> {
    let workspace = tempfile::tempdir()
        .map_err(|e| format!("failed to create temp dir for CLI backup edge test: {e}"))?;
    let runtime_dir = workspace.path().join("runtime");
    apply_test_runtime_config(&runtime_dir, TestServerOptions::web_api()).await?;

    let runtime_dir_str = runtime_dir.to_string_lossy().to_string();
    let missing_archive = runtime_dir.join("missing-backup.tar.gz");
    let missing_archive_str = missing_archive.to_string_lossy().to_string();
    let output = run_fileuni_command(&[
        "-R",
        runtime_dir_str.as_str(),
        "backup",
        "import",
        missing_archive_str.as_str(),
    ])?;
    if output.status.success() {
        return Err("expected backup import with missing archive to fail".to_string());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.contains("Backup import failed") {
        return Err(format!(
            "missing backup import failure banner for missing archive:\n{}",
            stderr
        ));
    }
    if !stderr.contains("No such file") && !stderr.contains("os error 2") {
        return Err(format!(
            "missing missing-file detail for backup import:\n{}",
            stderr
        ));
    }

    Ok(())
}
