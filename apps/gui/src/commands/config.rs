use crate::state::AppState;
use fileuni_lib::{
    FirstAdminSummary, InstallationStatusPayload, RuntimeDirInspectionPayload, RuntimeDirPayload,
    RuntimeDirPresetsPayload, SettingsCenterApplyError,
    apply_settings_center as shared_apply_settings_center, build_runtime_dir_inspection,
    build_runtime_dir_payload, build_runtime_dir_presets, default_runtime_dir_payload,
    get_config_notes as shared_get_config_notes, get_first_admin_summary, initialize_runtime,
    ConfigDocumentPayload, inspect_runtime_context, load_config_document,
    reset_admin_by_username as shared_reset_admin_by_username, save_config_content_format,
    test_config_content_detailed_format,
    validate_or_prepare_runtime_dir as validate_or_prepare_runtime_dir_shared,
    validate_runtime_dir_for_selection as validate_runtime_dir_for_selection_shared,
};
use std::collections::BTreeMap;
#[cfg(not(target_os = "linux"))]
use std::path::PathBuf;
#[cfg(target_os = "linux")]
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::process::Command;
#[cfg(any(target_os = "android", target_os = "ios"))]
use tauri::Manager;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use yh_config_aggregator;

#[cfg(any(target_os = "android", target_os = "ios"))]
fn normalize_runtime_dir(dir: PathBuf) -> Result<PathBuf, String> {
    if !dir.is_absolute() {
        return Err("Runtime directory must be an absolute path".to_string());
    }

    let mut normalized = PathBuf::new();
    for component in dir.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                return Err("Runtime directory must not contain '..'".to_string());
            }
            _ => normalized.push(component.as_os_str()),
        }
    }

    Ok(normalized)
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn ensure_mobile_runtime_dirs_are_default(
    app: &AppHandle,
    resolved: &RuntimeDirPayload,
) -> Result<(), String> {


    let base = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve mobile runtime base: {}", e))?;
    let base = normalize_runtime_dir(base)?;

    let runtime_dir = PathBuf::from(&resolved.runtime_dir);
    for (label, dir) in [("runtime_dir", &runtime_dir)] {
        if !dir.is_absolute() {
            return Err(format!(
                "On mobile, {} must be an absolute path inside the app sandbox.",
                label
            ));
        }
        if dir
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(format!("On mobile, {} must not contain '..'.", label));
        }
        if !dir.starts_with(&base) {
            return Err(format!(
                "On mobile, runtime directories must stay inside the app sandbox: {}",
                base.to_string_lossy()
            ));
        }
    }
    Ok(())
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn resolve_mobile_runtime_dirs_input(app: &AppHandle, runtime_dir: &str) -> Result<String, String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve mobile runtime base: {}", e))?;

    let make_absolute = |raw: &str| -> Result<PathBuf, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("Runtime directory path cannot be empty".to_string());
        }
        if trimmed.contains("://") {
            return Err(
                "On mobile, runtime directories must be filesystem paths inside the app sandbox; URI paths are not supported."
                    .to_string(),
            );
        }
        let candidate = PathBuf::from(trimmed);
        Ok(if candidate.is_absolute() {
            candidate
        } else {
            base.join(candidate)
        })
    };

    let runtime_trimmed = runtime_dir.trim();
    if runtime_trimmed.is_empty() {
        return Err("Runtime directory path cannot be empty".to_string());
    }
    let runtime_dir = make_absolute(runtime_trimmed)?;
    Ok(runtime_dir.to_string_lossy().to_string())
}

async fn ensure_service_stopped(state: &State<'_, AppState>) -> Result<(), String> {
    let handle = state.server_handle.lock().await.clone();
    if let Some(handle) = handle
        && handle.is_running().await
    {
        return Err(
            "Service is running. Stop it before modifying runtime directories or configuration."
                .to_string(),
        );
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn is_schema_dir(path: &Path) -> bool {
    path.join("gschemas.compiled").is_file()
        && path
            .join("org.gtk.Settings.FileChooser.gschema.xml")
            .is_file()
}
#[cfg(target_os = "linux")]
fn find_schema_in_root(root: &Path, max_depth: usize) -> Option<PathBuf> {
    if !root.is_dir() {
        return None;
    }
    if is_schema_dir(root) {
        return Some(root.to_path_buf());
    }
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if depth >= max_depth {
            continue;
        }
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(_) => continue,
            };
            let file_type = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(_) => continue,
            };
            if !file_type.is_dir() {
                continue;
            }
            let child = entry.path();
            if is_schema_dir(&child) {
                return Some(child);
            }
            stack.push((child, depth + 1));
        }
    }
    None
}
#[cfg(target_os = "linux")]
fn find_file_chooser_schema_dir() -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = vec![
        PathBuf::from("/run/current-system/sw/share/gsettings-schemas"),
        PathBuf::from("/run/current-system/sw/share/glib-2.0/schemas"),
        PathBuf::from("/nix/var/nix/profiles/system/sw/share/gsettings-schemas"),
        PathBuf::from("/nix/var/nix/profiles/system/sw/share/glib-2.0/schemas"),
    ];
    if let Some(profiles) = std::env::var_os("NIX_PROFILES") {
        for profile in std::env::split_paths(&profiles) {
            roots.push(profile.join("share/gsettings-schemas"));
            roots.push(profile.join("share/glib-2.0/schemas"));
        }
    }
    for root in roots {
        if let Some(found) = find_schema_in_root(&root, 6) {
            return Some(found);
        }
    }
    let store_entries = match std::fs::read_dir("/nix/store") {
        Ok(entries) => entries,
        Err(_) => return None,
    };
    for entry in store_entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        let package_name = entry.file_name();
        let package_name = package_name.to_string_lossy();
        if !package_name.contains("gtk+3-") && !package_name.contains("gtk4-") {
            continue;
        }
        let base = entry.path();
        if let Some(found) = find_schema_in_root(&base.join("share/gsettings-schemas"), 4) {
            return Some(found);
        }
        let direct = base.join("share/glib-2.0/schemas");
        if is_schema_dir(&direct) {
            return Some(direct);
        }
    }
    None
}
#[cfg(target_os = "linux")]
pub fn prepare_linux_webview_env() {
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_some() {
        return;
    }
    if std::env::var_os("APPIMAGE").is_none() && std::env::var_os("APPDIR").is_none() {
        return;
    }
    unsafe {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
}
#[cfg(not(target_os = "linux"))]
pub fn prepare_linux_webview_env() {}
#[cfg(target_os = "linux")]
pub fn prepare_native_file_dialog_env() -> bool {
    if std::env::var_os("GSETTINGS_SCHEMA_DIR").is_some() && file_chooser_schema_available() {
        return true;
    }
    unsafe {
        std::env::set_var("GTK_USE_PORTAL", "1");
    }
    if let Some(schema_dir) = find_file_chooser_schema_dir() {
        unsafe {
            std::env::set_var("GSETTINGS_SCHEMA_DIR", schema_dir);
        }
        return true;
    }
    false
}
#[cfg(target_os = "linux")]
fn file_chooser_schema_available() -> bool {
    let status = Command::new("gsettings")
        .arg("describe")
        .arg("org.gtk.Settings.FileChooser")
        .arg("date-format")
        .status();
    matches!(status, Ok(exit) if exit.success())
}
#[cfg(not(target_os = "linux"))]
pub fn prepare_native_file_dialog_env() -> bool {
    true
}

#[derive(serde::Serialize)]
pub struct RuntimeDirStatePayload {
    pub runtime_dir: Option<String>,
}

#[derive(serde::Serialize)]
pub struct RuntimeInitializationPayload {
    pub runtime_dir: String,
    pub config_path: String,
    pub config_created: bool,
    pub admin_username: Option<String>,
    pub admin_password: Option<String>,
    pub users_table_preexisting: bool,
}

#[derive(serde::Serialize)]
pub struct GuiAdminResetResult {
    pub username: String,
    pub action: String,
}

#[derive(serde::Deserialize)]
pub struct ExternalToolDiagnosePayload {
    pub configured_values: BTreeMap<String, String>,
}

#[tauri::command]
pub async fn set_runtime_dir(
    runtime_dir: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    ensure_service_stopped(&state).await?;

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let _ = &app;

    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        if runtime_dir.trim().is_empty() {
            let defaults = get_default_runtime_dir(app)?;
            yh_config_infra::utils::set_runtime_dir(&defaults.runtime_dir)?;
            *state.runtime_dir.lock().await = Some(defaults.runtime_dir);
            return Ok(());
        }
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    let resolved = {
        let runtime_dir = resolve_mobile_runtime_dirs_input(&app, runtime_dir.trim())?;
        build_runtime_dir_payload(&runtime_dir)?
    };

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let resolved = build_runtime_dir_payload(&runtime_dir)?;

    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        ensure_mobile_runtime_dirs_are_default(&app, &resolved)?;
    }

    yh_config_infra::utils::set_runtime_dir(&resolved.runtime_dir)?;
    *state.runtime_dir.lock().await = Some(resolved.runtime_dir);
    Ok(())
}

#[tauri::command]
pub fn inspect_runtime_dir(
    runtime_dir: String,
    app: AppHandle,
) -> Result<RuntimeDirInspectionPayload, String> {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let _ = &app;

    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let runtime_trimmed = runtime_dir.trim();
        if runtime_trimmed.is_empty() {
            let defaults = get_default_runtime_dir(app)?;
            return build_runtime_dir_inspection(&defaults.runtime_dir);
        }
        let runtime_dir = resolve_mobile_runtime_dirs_input(&app, runtime_trimmed)?;
        return build_runtime_dir_inspection(&runtime_dir);
    }

    build_runtime_dir_inspection(&runtime_dir)
}

#[tauri::command]
pub async fn ensure_runtime_config(
    runtime_dir: String,
    app: AppHandle,
) -> Result<RuntimeInitializationPayload, String> {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let _ = &app;

    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let runtime_trimmed = runtime_dir.trim();
        if runtime_trimmed.is_empty() {
            let defaults = get_default_runtime_dir(app.clone())?;
            let initialized = initialize_runtime(Some(&defaults.runtime_dir))
                .await
                .map_err(|e| e.to_string())?;
            return Ok(RuntimeInitializationPayload {
                runtime_dir: initialized.runtime_dir,
                config_path: initialized.config_path,
                config_created: initialized.config_created,
                admin_username: initialized.admin_username,
                admin_password: initialized.admin_password,
                users_table_preexisting: initialized.users_table_preexisting,
            });
        }
        let runtime_dir = resolve_mobile_runtime_dirs_input(&app, runtime_trimmed)?;
        let resolved = build_runtime_dir_payload(&runtime_dir)?;
        ensure_mobile_runtime_dirs_are_default(&app, &resolved)?;
        let initialized = initialize_runtime(Some(&resolved.runtime_dir))
            .await
            .map_err(|e| e.to_string())?;
        return Ok(RuntimeInitializationPayload {
            runtime_dir: initialized.runtime_dir,
            config_path: initialized.config_path,
            config_created: initialized.config_created,
            admin_username: initialized.admin_username,
            admin_password: initialized.admin_password,
            users_table_preexisting: initialized.users_table_preexisting,
        });
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let initialized = initialize_runtime(Some(&runtime_dir))
            .await
            .map_err(|e| e.to_string())?;
        Ok(RuntimeInitializationPayload {
            runtime_dir: initialized.runtime_dir,
            config_path: initialized.config_path,
            config_created: initialized.config_created,
            admin_username: initialized.admin_username,
            admin_password: initialized.admin_password,
            users_table_preexisting: initialized.users_table_preexisting,
        })
    }
}

#[tauri::command]
pub async fn inspect_installation_status(
    runtime_dir: String,
    app: AppHandle,
) -> Result<InstallationStatusPayload, String> {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let _ = &app;

    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let runtime_trimmed = runtime_dir.trim();
        if runtime_trimmed.is_empty() {
            let defaults = get_default_runtime_dir(app)?;
            return inspect_runtime_context(&defaults.runtime_dir);
        }
        let runtime_dir = resolve_mobile_runtime_dirs_input(&app, runtime_trimmed)?;
        return inspect_runtime_context(&runtime_dir);
    }

    inspect_runtime_context(&runtime_dir)
}

#[tauri::command]
pub async fn get_first_admin_info(state: State<'_, AppState>) -> Result<FirstAdminSummary, String> {
    let runtime_dir = state.selected_runtime_dir().await?;
    let context = inspect_runtime_context(&runtime_dir)?;
    get_first_admin_summary(&context.config_path)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_runtime_dir(state: State<'_, AppState>) -> Result<RuntimeDirStatePayload, String> {
    Ok(RuntimeDirStatePayload {
        runtime_dir: state.runtime_dir.lock().await.clone(),
    })
}

#[tauri::command]
pub async fn get_config_content(
    state: State<'_, AppState>,
) -> Result<ConfigDocumentPayload, String> {
    ensure_service_stopped(&state).await?;
    let context = state.selected_ready_runtime_context().await?;
    load_config_document(&context.config_path).await
}

#[tauri::command]
pub async fn reset_admin_password(
    username: String,
    new_password: String,
    state: State<'_, AppState>,
) -> Result<GuiAdminResetResult, String> {
    let context = state.selected_ready_runtime_context().await?;
    let outcome = shared_reset_admin_by_username(&context.config_path, &username, &new_password)
        .await
        .map_err(|e| e.to_string())?;
    let action = match outcome.action {
        fileuni_lib::ResetAdminByUsernameAction::CreatedAdmin => "created_admin",
        fileuni_lib::ResetAdminByUsernameAction::ResetExistingAdmin => "reset_existing_admin",
        fileuni_lib::ResetAdminByUsernameAction::PromotedExistingUser => "promoted_existing_user",
    };
    Ok(GuiAdminResetResult {
        username: outcome.username,
        action: action.to_string(),
    })
}


#[tauri::command]
pub async fn get_config_template_content(
    state: State<'_, AppState>,
) -> Result<ConfigDocumentPayload, String> {
    ensure_service_stopped(&state).await?;
    let runtime_dir = state.selected_runtime_dir().await?;
    let context = inspect_runtime_context(&runtime_dir)?;
    if context.config_exists {
        return load_config_document(&context.config_path).await;
    }

    let exported = yh_config_aggregator::export_full_example_config();
    if exported.trim_start().starts_with("# Error:") {
        return Err(format!(
            "Failed to export example config: {}",
            exported.trim()
        ));
    }
    Ok(ConfigDocumentPayload {
        config_path: context.config_path.clone(),
        content: exported.clone(),
        format: "yaml".to_string(),
        yaml_content: exported,
    })
}
#[tauri::command]
pub async fn save_config(
    content: String,
    format: Option<String>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    ensure_service_stopped(&state).await?;
    let context = state.selected_ready_runtime_context().await?;
    save_config_content_format(
        &context.config_path,
        &content,
        format.as_deref().unwrap_or("yaml"),
    )
    .await
}
#[tauri::command]
pub async fn test_config(
    content: String,
    format: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<yh_config_aggregator::orchestrator::ConfigError>, String> {
    ensure_service_stopped(&state).await?;
    test_config_content_detailed_format(&content, format.as_deref().unwrap_or("yaml")).await
}

#[tauri::command]
pub async fn check_db_connection(db_type: String, connection_string: String) -> Result<(), String> {
    yh_config_aggregator::verify_database_roundtrip(&db_type, &connection_string).await
}

#[tauri::command]
pub async fn check_kv_connection(kv_type: String, connection_string: String) -> Result<(), String> {
    yh_config_aggregator::verify_kv_connection(&kv_type, &connection_string).await
}

#[tauri::command]
pub async fn diagnose_external_tools(
    payload: ExternalToolDiagnosePayload,
) -> Result<yh_config_aggregator::ExternalToolDiagnoseResponse, String> {
    Ok(yh_config_aggregator::diagnose_external_tools(&payload.configured_values).await)
}

#[derive(serde::Deserialize)]
pub struct ExternalToolProbePayload {
    pub tool_id: String,
    pub value: String,
}

#[tauri::command]
pub async fn probe_external_tool(
    payload: ExternalToolProbePayload,
) -> Result<yh_config_aggregator::ExternalToolProbeResponse, String> {
    Ok(
        yh_config_aggregator::probe_external_tool(&yh_config_aggregator::ExternalToolProbeReq {
            tool_id: payload.tool_id,
            value: payload.value,
        })
        .await,
    )
}

#[derive(serde::Deserialize)]
pub struct MediaBackendProbePayload {
    pub ffmpeg_path: String,
    pub backend: String,
    pub device: Option<String>,
}

#[tauri::command]
pub async fn probe_media_backend(
    payload: MediaBackendProbePayload,
) -> Result<yh_config_aggregator::MediaBackendProbeResponse, String> {
    Ok(
        yh_config_aggregator::probe_media_backend(&yh_config_aggregator::MediaBackendProbeReq {
            ffmpeg_path: payload.ffmpeg_path,
            backend: payload.backend,
            device: payload.device,
        })
        .await,
    )
}
#[tauri::command]
pub async fn validate_or_prepare_runtime_dir(
    runtime_dir: String,
    auto_create: bool,
    app: AppHandle,
) -> Result<bool, String> {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let runtime_trimmed = runtime_dir.trim();
        if runtime_trimmed.is_empty() {
            let defaults = get_default_runtime_dir(app.clone())?;
            return validate_or_prepare_runtime_dir_shared(&defaults.runtime_dir, auto_create)
                .await;
        }

        let runtime_dir = match resolve_mobile_runtime_dirs_input(&app, runtime_trimmed) {
            Ok(v) => v,
            Err(_) => return Ok(false),
        };
        let resolved_payload = match build_runtime_dir_payload(&runtime_dir) {
            Ok(v) => v,
            Err(_) => return Ok(false),
        };
        if ensure_mobile_runtime_dirs_are_default(&app, &resolved_payload).is_err() {
            return Ok(false);
        }
        return validate_or_prepare_runtime_dir_shared(&resolved_payload.runtime_dir, auto_create)
            .await;
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let _ = &app;
        validate_or_prepare_runtime_dir_shared(&runtime_dir, auto_create).await
    }
}
#[tauri::command]
pub async fn prepare_native_file_dialog() -> Result<bool, String> {
    #[cfg(target_os = "linux")]
    {
        if !prepare_native_file_dialog_env() {
            return Ok(false);
        }
        Ok(file_chooser_schema_available())
    }
    #[cfg(not(target_os = "linux"))]
    {
        Ok(true)
    }
}
#[tauri::command]
pub async fn apply_settings_center(
    content: String,
    password: String,
    state: State<'_, AppState>,
) -> Result<SettingsCenterResult, String> {
    ensure_service_stopped(&state).await?;
    let runtime_dir = state.selected_runtime_dir().await?;
    let context = inspect_runtime_context(&runtime_dir)?;

    match shared_apply_settings_center(&context.config_path, &content, &password).await {
        Ok(result) => Ok(SettingsCenterResult {
            admin_username: result.admin_username,
            admin_action: result.admin_action,
            password_hint: result.password_hint,
        }),
        Err(SettingsCenterApplyError::Validation(errors)) => {
            let mut msg = String::from("Configuration validation failed:\n");
            for err in errors {
                if let Some(key) = err.key.as_deref() {
                    msg.push_str(&format!(
                        "  - {} ({}:{}): {}\n",
                        key, err.line, err.column, err.message
                    ));
                } else {
                    msg.push_str(&format!(
                        "  - ({}:{}): {}\n",
                        err.line, err.column, err.message
                    ));
                }
            }
            Err(msg)
        }
        Err(SettingsCenterApplyError::Failed { message, .. }) => Err(message),
    }
}

#[tauri::command]
pub async fn validate_runtime_dir(runtime_dir: String, app: AppHandle) -> Result<bool, String> {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let runtime_trimmed = runtime_dir.trim();
        if runtime_trimmed.is_empty() {
            return Ok(true);
        }
        let runtime_dir = match resolve_mobile_runtime_dirs_input(&app, runtime_trimmed) {
            Ok(v) => v,
            Err(_) => return Ok(false),
        };
        let resolved_payload = match build_runtime_dir_payload(&runtime_dir) {
            Ok(v) => v,
            Err(_) => return Ok(false),
        };
        if ensure_mobile_runtime_dirs_are_default(&app, &resolved_payload).is_err() {
            return Ok(false);
        }
        return validate_runtime_dir_for_selection_shared(&resolved_payload.runtime_dir).await;
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let _ = &app;
        validate_runtime_dir_for_selection_shared(&runtime_dir).await
    }
}
#[tauri::command]
pub async fn get_config_notes() -> Result<
    std::collections::HashMap<String, yh_config_aggregator::admin::handler::ConfigNoteEntry>,
    String,
> {
    Ok(shared_get_config_notes())
}
#[tauri::command]
pub async fn open_runtime_dir(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    ensure_service_stopped(&state).await?;
    let runtime_dir = state.selected_runtime_dir().await?;
    let runtime_dir = std::path::PathBuf::from(runtime_dir);

    tokio::fs::create_dir_all(&runtime_dir)
        .await
        .map_err(|e| format!("Failed to create runtime directory: {}", e))?;
    app.opener()
        .open_path(runtime_dir.to_string_lossy(), None::<String>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_default_runtime_dir(app: AppHandle) -> Result<RuntimeDirPayload, String> {

    #[cfg(any(target_os = "android", target_os = "ios"))]
    {


        let base = app
            .path()
            .app_data_dir()
            .map_err(|e| format!("Failed to resolve mobile runtime base: {}", e))?;
        let runtime_dir = base.join("runtime");
        build_runtime_dir_payload(&runtime_dir.to_string_lossy())
    }


    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let _ = &app;
        default_runtime_dir_payload()
    }
}

#[tauri::command]
pub async fn get_runtime_dir_presets(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<RuntimeDirPresetsPayload, String> {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let _ = &app;
        let current_runtime_dir = state.runtime_dir.lock().await.clone();
        build_runtime_dir_presets(current_runtime_dir.as_deref())
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let defaults = get_default_runtime_dir(app)?;
        let current_runtime_dir = state.runtime_dir.lock().await.clone();
        let current = match current_runtime_dir {
            Some(runtime_dir) if !runtime_dir.trim().is_empty() => {
                build_runtime_dir_payload(&runtime_dir)?
            }
            _ => defaults.clone(),
        };

        Ok(RuntimeDirPresetsPayload {
            current_runtime_dir: current.runtime_dir,
            default_runtime_dir: defaults.runtime_dir,
        })
    }
}
#[derive(serde::Serialize)]
pub struct SettingsCenterResult {
    pub admin_username: String,
    pub admin_action: String,
    pub password_hint: Option<String>,
}
