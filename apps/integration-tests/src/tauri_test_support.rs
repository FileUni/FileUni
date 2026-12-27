use std::path::{Path, PathBuf};

use fileuni_lib::apply_settings_center;
use tempfile::TempDir;
use toml_edit::{DocumentMut, value};

const TAURI_TEST_ADMIN_PASSWORD: &str = "Admin12345!";
const TAURI_TEST_WEB_UI_PORT: i64 = 19000;

pub struct TauriRuntimeFixture {
    _workspace: TempDir,
    pub runtime_dir: PathBuf,
}

impl TauriRuntimeFixture {
    pub fn path(&self) -> &Path {
        &self.runtime_dir
    }
}

pub async fn create_tauri_runtime_fixture() -> Result<TauriRuntimeFixture, String> {
    let workspace = tempfile::tempdir()
        .map_err(|e| format!("failed to create tauri runtime fixture workspace: {e}"))?;
    let runtime_dir = workspace.path().join("runtime");
    create_tauri_runtime_fixture_at(&runtime_dir).await?;
    Ok(TauriRuntimeFixture {
        _workspace: workspace,
        runtime_dir,
    })
}

pub async fn create_tauri_runtime_fixture_at(runtime_dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(runtime_dir).map_err(|e| {
        format!(
            "failed to create tauri runtime fixture dir '{}': {e}",
            runtime_dir.display()
        )
    })?;

    let raw = yh_config_aggregator::export_full_example_config();
    if raw.trim_start().starts_with("# Error:") {
        return Err(format!(
            "failed to export example config for tauri fixture: {raw}"
        ));
    }

    let mut doc: DocumentMut = raw
        .parse()
        .map_err(|e| format!("failed to parse example config for tauri fixture: {e}"))?;

    doc["server"]["main_ip"] = value("127.0.0.1");
    doc["server"]["main_port"] = value(TAURI_TEST_WEB_UI_PORT);
    doc["database"]["db_type"] = value("sqlite");
    doc["database"]["sqlite_config"]["database_dsn"] = value(format!(
        "sqlite://{}",
        runtime_dir.join("tauri-launcher.db").to_string_lossy()
    ));
    doc["fast_kv_storage_hub"]["kv_type"] = value("database");
    doc["file_manager_webdav"]["enabled"] = value(false);
    doc["file_manager_sftp"]["enabled"] = value(false);
    doc["file_manager_ftp"]["enabled"] = value(false);
    doc["file_manager_s3"]["enabled"] = value(false);
    doc["vfs_storage_hub"]["thumbnail"]["enabled"] = value(false);
    doc["vfs_storage_hub"]["thumbnail"]["image"]["enabled"] = value(false);
    doc["vfs_storage_hub"]["thumbnail"]["video"]["enabled"] = value(false);
    doc["vfs_storage_hub"]["thumbnail"]["pdf"]["enabled"] = value(false);
    doc["vfs_storage_hub"]["thumbnail"]["office"]["enabled"] = value(false);
    doc["vfs_storage_hub"]["thumbnail"]["text"]["enabled"] = value(false);
    doc["vfs_storage_hub"]["thumbnail"]["model3d"]["enabled"] = value(false);
    doc["vfs_storage_hub"]["media_transcoding"]["enabled"] = value(false);
    doc["vfs_storage_hub"]["media_transcoding"]["video"]["enabled"] = value(false);
    doc["external_apps"]["enabled"] = value(false);
    doc["external_apps"]["wopi_enabled"] = value(false);
    doc["external_apps"]["microsoft_viewer_enabled"] = value(false);
    doc["external_apps"]["google_viewer_enabled"] = value(false);
    doc["externalize_net"]["enabled"] = value(false);
    doc["externalize_net"]["hosting_enabled"] = value(false);
    doc["externalize_net"]["automation_enabled"] = value(false);
    doc["externalize_net"]["admin_api_enabled"] = value(false);
    doc["system"]["temp_dir"] = value("{RUNTIMEDIR}/tmp");
    doc["extension_manager_v2"]["enabled"] = value(false);
    doc["extension_manager_v2"]["root_dir"] = value("{RUNTIMEDIR}/plugins");
    doc["extension_manager_v2"]["temp_dir"] = value("{TEMPDIR}/extension");
    doc["extension_manager_v2"]["market_request_timeout_sec"] = value(30);
    doc["extension_manager_v2"]["allow_sideload"] = value(true);
    doc["extension_manager_v2"]["enable_wasm_runtime"] = value(true);
    doc["extension_manager_v2"]["enable_process_runtime"] = value(true);
    doc["extension_manager_v2"]["enable_docker_runtime"] = value(false);
    doc["extension_manager_v2"]["docker_engine_command"] = value("docker");

    let runtime_dir_str = runtime_dir.to_string_lossy();
    let content = doc
        .to_string()
        .replace("{RUNTIMEDIR}", &runtime_dir_str.replace("\\", "/"));
    let config_path = runtime_dir.join("config.toml");
    let config_path_str = config_path.to_string_lossy().to_string();

    apply_settings_center(&config_path_str, &content, TAURI_TEST_ADMIN_PASSWORD)
        .await
        .map_err(|e| format!("failed to apply tauri runtime fixture: {e:?}"))?;

    Ok(())
}
