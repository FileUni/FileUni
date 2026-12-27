mod common;

use common::{
    TestServerOptions, apply_test_runtime_config, run_fileuni_command,
    run_fileuni_command_with_envs,
};
use serde_json::Value;

fn normalize_path_for_assertion(path: &std::path::Path) -> String {
    #[cfg(windows)]
    {
        let raw = path.as_os_str().to_string_lossy();
        if let Some(stripped) = raw.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{}", stripped);
        }
        if let Some(stripped) = raw.strip_prefix(r"\\?\") {
            let bytes = stripped.as_bytes();
            if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
                return stripped.to_string();
            }
        }
        raw.to_string()
    }

    #[cfg(not(windows))]
    {
        path.to_string_lossy().to_string()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn service_manager_smoke_fake_install_records_runtime_dir_and_args() -> Result<(), String> {
    let workspace = tempfile::tempdir()
        .map_err(|e| format!("failed to create temp dir for fake service install smoke: {e}"))?;
    let runtime_dir = workspace.path().join("runtime");
    apply_test_runtime_config(&runtime_dir, TestServerOptions::web_api()).await?;

    let record_path = workspace.path().join("service-install-record.json");
    let runtime_dir_str = runtime_dir.to_string_lossy().to_string();
    let record_path_str = record_path.to_string_lossy().to_string();
    let output = run_fileuni_command_with_envs(
        &[
            "service",
            "install",
            "--runtime-dir",
            runtime_dir_str.as_str(),
            "--service-level",
            "user",
            "--service-autostart",
            "false",
            "--service-label",
            "io.fileuni.integration.fake-install",
        ],
        &[(
            "FILEUNI_TEST_FAKE_SERVICE_MANAGER_RECORD",
            record_path_str.as_str(),
        )],
    )?;

    if !output.status.success() {
        return Err(format!(
            "expected fake service install to succeed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let record = read_service_record(&record_path)?;
    let canonical_runtime = std::fs::canonicalize(&runtime_dir)
        .map_err(|e| format!("failed to canonicalize runtime dir for assertion: {e}"))?;
    let canonical_runtime = normalize_path_for_assertion(&canonical_runtime);
    assert_json_str(&record, "action", "install")?;
    assert_json_str(&record, "level", "user")?;
    assert_json_str(&record, "label", "io.fileuni.integration.fake-install")?;
    assert_json_bool(&record, "autostart", false)?;
    assert_json_str(&record, "runtime_dir", canonical_runtime.as_str())?;
    assert_json_str(&record, "working_dir", canonical_runtime.as_str())?;
    let args = record["args"]
        .as_array()
        .ok_or_else(|| format!("service install record args is not an array: {record}"))?;
    let expected_args = ["--runtime-dir", canonical_runtime.as_str()];
    let actual_args = args
        .iter()
        .map(|value| value.as_str().unwrap_or_default())
        .collect::<Vec<_>>();
    if actual_args != expected_args {
        return Err(format!(
            "unexpected fake service install args: {:?}",
            actual_args
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn service_manager_smoke_accepts_deprecated_service_workdir_alias() -> Result<(), String> {
    let workspace = tempfile::tempdir()
        .map_err(|e| format!("failed to create temp dir for service-workdir alias smoke: {e}"))?;
    let runtime_dir = workspace.path().join("runtime");
    apply_test_runtime_config(&runtime_dir, TestServerOptions::web_api()).await?;

    let record_path = workspace.path().join("service-install-alias-record.json");
    let runtime_dir_str = runtime_dir.to_string_lossy().to_string();
    let record_path_str = record_path.to_string_lossy().to_string();
    let output = run_fileuni_command_with_envs(
        &[
            "service",
            "install",
            "--service-workdir",
            runtime_dir_str.as_str(),
            "--service-level",
            "user",
            "--service-autostart",
            "false",
            "--service-label",
            "io.fileuni.integration.fake-alias",
        ],
        &[(
            "FILEUNI_TEST_FAKE_SERVICE_MANAGER_RECORD",
            record_path_str.as_str(),
        )],
    )?;

    if !output.status.success() {
        return Err(format!(
            "expected service install via deprecated alias to succeed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let record = read_service_record(&record_path)?;
    let canonical_runtime = std::fs::canonicalize(&runtime_dir)
        .map_err(|e| format!("failed to canonicalize runtime dir for alias assertion: {e}"))?;
    let canonical_runtime = normalize_path_for_assertion(&canonical_runtime);
    assert_json_str(&record, "runtime_dir", canonical_runtime.as_str())?;
    assert_json_str(&record, "working_dir", canonical_runtime.as_str())?;

    Ok(())
}

#[test]
fn service_manager_smoke_rejects_runtime_dir_for_non_install_actions() -> Result<(), String> {
    let output = run_fileuni_command(&["--runtime-dir", "/tmp/fileuni-test", "service", "status"])?;

    if output.status.success() {
        return Err("expected service status with runtime dir to fail".to_string());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.contains("do not accept a runtime directory flag") {
        return Err(format!(
            "missing non-install runtime-dir validation message:\n{}",
            stderr
        ));
    }

    Ok(())
}

#[test]
fn service_manager_smoke_rejects_conflicting_runtime_dirs() -> Result<(), String> {
    let output = run_fileuni_command(&[
        "--runtime-dir",
        "/tmp/fileuni-a",
        "service",
        "install",
        "--service-workdir",
        "/tmp/fileuni-b",
    ])?;

    if output.status.success() {
        return Err("expected conflicting runtime dirs to fail".to_string());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.contains("Conflicting runtime directories were provided") {
        return Err(format!(
            "missing conflicting runtime dir validation message:\n{}",
            stderr
        ));
    }

    Ok(())
}

#[test]
fn service_manager_smoke_rejects_service_workdir_before_service_action() -> Result<(), String> {
    let output = run_fileuni_command(&[
        "--service-workdir",
        "/tmp/fileuni-test",
        "service",
        "install",
    ])?;

    if output.status.success() {
        return Err("expected early --service-workdir usage to fail".to_string());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.contains("deprecated alias of `--runtime-dir`") {
        return Err(format!("missing deprecated alias guidance:\n{}", stderr));
    }

    Ok(())
}

fn read_service_record(path: &std::path::Path) -> Result<Value, String> {
    let content = std::fs::read_to_string(path).map_err(|e| {
        format!(
            "failed to read fake service manager record '{}': {e}",
            path.display()
        )
    })?;
    serde_json::from_str(&content).map_err(|e| {
        format!(
            "failed to parse fake service manager record '{}': {e}",
            path.display()
        )
    })
}

fn assert_json_str(record: &Value, key: &str, expected: &str) -> Result<(), String> {
    if record[key].as_str() != Some(expected) {
        return Err(format!(
            "unexpected fake service manager record field '{}': expected '{}', got {}",
            key, expected, record[key]
        ));
    }
    Ok(())
}

fn assert_json_bool(record: &Value, key: &str, expected: bool) -> Result<(), String> {
    if record[key].as_bool() != Some(expected) {
        return Err(format!(
            "unexpected fake service manager record field '{}': expected '{}', got {}",
            key, expected, record[key]
        ));
    }
    Ok(())
}
