use crate::handlers::{PluginAdminState, sanitize_fs_component, start_plugin_core, stop_plugin_core};
use crate::installer::{
    self, INSTALL_STATUS_INSTALLED, INSTALL_STATUS_PENDING, INSTALL_STATUS_RUNNING,
};
use crate::manager::get_plugin_runtime_manager;
use crate::manifest::{PluginManifest, PluginPermission, PluginUiManifest};
use crate::market;
use crate::permissions::{self, PluginPermissionGrantItem};
use crate::registry;
use axum::{
    Json,
    extract::{Path, State},
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use utoipa::ToSchema;
use yh_config_infra::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};

pub const OFFICIAL_PLUGIN_IDS: &[&str] = &["com.fileuni.ikuai-bypass"];

pub struct OfficialPluginEntry {
    pub plugin_id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub preset_permissions: &'static [PluginPermission],
}

pub const OFFICIAL_PLUGINS: &[OfficialPluginEntry] = &[OfficialPluginEntry {
    plugin_id: "com.fileuni.ikuai-bypass",
    name: "iKuai Bypass",
    summary: "Sync bypass rules to an iKuai router from FileUni",
    preset_permissions: &[
        PluginPermission::Network,
        PluginPermission::WebApi,
        PluginPermission::ProcessExecution,
        PluginPermission::AuthRead,
    ],
}];

pub fn is_official_plugin_id(plugin_id: &str) -> bool {
    OFFICIAL_PLUGIN_IDS.contains(&plugin_id)
}

pub fn official_entry(plugin_id: &str) -> Option<&'static OfficialPluginEntry> {
    OFFICIAL_PLUGINS
        .iter()
        .find(|entry| entry.plugin_id == plugin_id)
}

pub fn mount_allowed(plugin_id: &str, ui: Option<&PluginUiManifest>) -> bool {
    if !is_official_plugin_id(plugin_id) {
        return false;
    }
    let Some(ui) = ui else {
        return false;
    };
    ui.official == Some(true)
        && ui
            .mount_entry
            .as_deref()
            .is_some_and(|entry| !entry.trim().is_empty())
}

pub fn preset_permission_grants(entry: &OfficialPluginEntry) -> Vec<PluginPermissionGrantItem> {
    entry
        .preset_permissions
        .iter()
        .map(|permission| PluginPermissionGrantItem {
            permission_key: permission.as_key().to_string(),
            granted: true,
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct OfficialPluginItem {
    pub plugin_id: String,
    pub name: String,
    pub summary: String,
    pub preset_permissions: Vec<String>,
    pub installed: bool,
    pub running: bool,
    pub enabled: bool,
    pub install_status: Option<String>,
    pub current_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct OfficialPluginListResponse {
    pub plugins: Vec<OfficialPluginItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct OfficialPluginActionResponse {
    pub plugin: OfficialPluginItem,
}

async fn official_item(
    db: &sea_orm::DatabaseConnection,
    entry: &OfficialPluginEntry,
) -> Result<OfficialPluginItem, sea_orm::DbErr> {
    let registry_row = registry::get_registry_by_id(db, entry.plugin_id).await?;
    let running = get_plugin_runtime_manager()
        .is_some_and(|manager| manager.get_runtime_handle(entry.plugin_id).is_some());
    Ok(OfficialPluginItem {
        plugin_id: entry.plugin_id.to_string(),
        name: entry.name.to_string(),
        summary: entry.summary.to_string(),
        preset_permissions: entry
            .preset_permissions
            .iter()
            .map(|permission| permission.as_key().to_string())
            .collect(),
        installed: registry_row.is_some(),
        running,
        enabled: registry_row.as_ref().is_some_and(|row| row.enabled),
        install_status: registry_row
            .as_ref()
            .map(|row| row.install_status.clone()),
        current_version: registry_row.and_then(|row| row.current_version),
    })
}

fn app_error(ctx: &RequestContext, code: ErrorCode, message: String) -> AppError {
    AppError::new(
        code,
        message,
        ctx.request_id.to_owned(),
        ctx.client_ip.to_owned(),
    )
}

fn require_official_entry(
    ctx: &RequestContext,
    plugin_id: &str,
) -> Result<&'static OfficialPluginEntry, AppError> {
    official_entry(plugin_id).ok_or_else(|| {
        app_error(
            ctx,
            ErrorCode::NotFound,
            format!("Plugin '{}' is not an official plugin", plugin_id),
        )
    })
}

async fn item_response(
    db: &sea_orm::DatabaseConnection,
    entry: &OfficialPluginEntry,
    ctx: &RequestContext,
) -> Result<Json<Resp>, AppError> {
    let plugin = official_item(db, entry)
        .await
        .map_err(|e| app_error(ctx, ErrorCode::InternalError, e.to_string()))?;
    let data = serde_json::to_value(OfficialPluginActionResponse { plugin })
        .map_err(|e| app_error(ctx, ErrorCode::SerializationFailed, e.to_string()))?;
    Ok(Json(Resp::ok(
        ctx.request_id.to_owned(),
        ctx.client_ip.to_owned(),
        data,
    )))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/plugins/official",
    responses((status = 200, description = "List official plugins and their install state", body = OfficialPluginListResponse)),
    security(("jwt" = [])),
    tag = "Plugins V2"
)]
pub async fn list_official_plugins(
    State(state): State<PluginAdminState>,
    axum::Extension(ctx): axum::Extension<RequestContext>,
) -> Result<impl IntoResponse, AppError> {
    let mut plugins = Vec::new();
    for entry in OFFICIAL_PLUGINS {
        plugins.push(
            official_item(state.db.as_ref(), entry)
                .await
                .map_err(|e| app_error(&ctx, ErrorCode::InternalError, e.to_string()))?,
        );
    }
    let data = serde_json::to_value(OfficialPluginListResponse { plugins })
        .map_err(|e| app_error(&ctx, ErrorCode::SerializationFailed, e.to_string()))?;
    Ok(Json(Resp::ok(ctx.request_id, ctx.client_ip, data)))
}

async fn grant_preset_permissions(
    db: &sea_orm::DatabaseConnection,
    entry: &OfficialPluginEntry,
    manifest: &PluginManifest,
) -> Result<(), String> {
    let declared: Vec<String> = manifest
        .permissions
        .iter()
        .map(|permission| permission.as_key().to_string())
        .collect();
    let grants: Vec<PluginPermissionGrantItem> = preset_permission_grants(entry)
        .into_iter()
        .filter(|grant| declared.contains(&grant.permission_key))
        .collect();
    permissions::replace_plugin_permission_grants(db, entry.plugin_id, &grants)
        .await
        .map_err(|e| format!("failed to grant preset permissions: {}", e))
}

async fn load_installed_manifest(
    db: &sea_orm::DatabaseConnection,
    plugin_id: &str,
) -> Result<Option<(String, PluginManifest)>, String> {
    let Some(row) = registry::get_registry_by_id(db, plugin_id)
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(None);
    };
    let Some(version) = row.current_version.clone() else {
        return Ok(None);
    };
    let Some(version_row) = registry::get_version_by_plugin_and_version(db, plugin_id, &version)
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(None);
    };
    let manifest =
        installer::read_manifest_from_package_dir(&PathBuf::from(version_row.package_path))
            .await?;
    Ok(Some((row.install_status, manifest)))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/plugins/official/{plugin_id}/enable",
    params(("plugin_id" = String, Path, description = "Plugin ID")),
    responses((status = 200, description = "Install, grant preset permissions and start an official plugin", body = OfficialPluginActionResponse)),
    security(("jwt" = [])),
    tag = "Plugins V2"
)]
pub async fn enable_official_plugin(
    State(state): State<PluginAdminState>,
    Path(plugin_id): Path<String>,
    axum::Extension(ctx): axum::Extension<RequestContext>,
) -> Result<impl IntoResponse, AppError> {
    let entry = require_official_entry(&ctx, &plugin_id)?;
    let db = state.db.as_ref();
    let actor_user_id = ctx.user_id.as_ref().map(|value| value.to_string());
    let runtime = crate::manager::get_runtime_status_snapshot()
        .await
        .map_err(|e| app_error(&ctx, ErrorCode::ConfigReadFailed, e))?;
    let packages_root = PathBuf::from(&runtime.layout.packages_dir);

    let existing = load_installed_manifest(db, &plugin_id)
        .await
        .map_err(|e| app_error(&ctx, ErrorCode::BadRequest, e))?;
    let manifest = match existing {
        Some((status, manifest))
            if status == INSTALL_STATUS_RUNNING
                && get_plugin_runtime_manager()
                    .is_some_and(|manager| manager.get_runtime_handle(&plugin_id).is_some()) =>
        {
            grant_preset_permissions(db, entry, &manifest)
                .await
                .map_err(|e| app_error(&ctx, ErrorCode::InternalError, e))?;
            return item_response(db, entry, &ctx).await;
        }
        Some((status, manifest)) if status == INSTALL_STATUS_RUNNING => manifest,
        Some((status, manifest)) if status == INSTALL_STATUS_INSTALLED => manifest,
        Some((status, manifest)) if status == INSTALL_STATUS_PENDING => {
            installer::materialize_plugin_from_zip(
                db,
                &packages_root,
                &plugin_id,
                &manifest.version,
                &HashMap::new(),
                actor_user_id.clone(),
            )
            .await
            .map_err(|e| app_error(&ctx, ErrorCode::BadRequest, e))?;
            manifest
        }
        _ => {
            let catalog = market::fetch_catalog()
                .await
                .map_err(|e| app_error(&ctx, ErrorCode::InternalError, e))?;
            let download_url = market::find_catalog_download_url(&catalog, &plugin_id)
                .ok_or_else(|| {
                    app_error(
                        &ctx,
                        ErrorCode::NotFound,
                        format!(
                            "Plugin '{}' is not available in the plugin market catalog yet",
                            plugin_id
                        ),
                    )
                })?;
            let installed = market::install_package_from_download_url(
                db,
                &packages_root,
                market::MarketInstallFromUrlRequest {
                    download_url,
                    actor_user_id: actor_user_id.clone(),
                },
            )
            .await
            .map_err(|e| app_error(&ctx, ErrorCode::BadRequest, e))?;
            if installed.plugin_id != plugin_id {
                return Err(app_error(
                    &ctx,
                    ErrorCode::BadRequest,
                    format!(
                        "Market package contains plugin '{}' instead of '{}'",
                        installed.plugin_id, plugin_id
                    ),
                ));
            }
            installer::materialize_plugin_from_zip(
                db,
                &packages_root,
                &plugin_id,
                &installed.version,
                &HashMap::new(),
                actor_user_id.clone(),
            )
            .await
            .map_err(|e| app_error(&ctx, ErrorCode::BadRequest, e))?;
            let (_, manifest) = load_installed_manifest(db, &plugin_id)
                .await
                .map_err(|e| app_error(&ctx, ErrorCode::InternalError, e))?
                .ok_or_else(|| {
                    app_error(
                        &ctx,
                        ErrorCode::InternalError,
                        format!("Plugin '{}' was not registered after install", plugin_id),
                    )
                })?;
            manifest
        }
    };

    grant_preset_permissions(db, entry, &manifest)
        .await
        .map_err(|e| app_error(&ctx, ErrorCode::InternalError, e))?;
    start_plugin_core(db, &plugin_id, actor_user_id)
        .await
        .map_err(|e| app_error(&ctx, ErrorCode::InternalError, e))?;
    item_response(db, entry, &ctx).await
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/plugins/official/{plugin_id}/disable",
    params(("plugin_id" = String, Path, description = "Plugin ID")),
    responses((status = 200, description = "Stop and uninstall an official plugin while keeping its data", body = OfficialPluginActionResponse)),
    security(("jwt" = [])),
    tag = "Plugins V2"
)]
pub async fn disable_official_plugin(
    State(state): State<PluginAdminState>,
    Path(plugin_id): Path<String>,
    axum::Extension(ctx): axum::Extension<RequestContext>,
) -> Result<impl IntoResponse, AppError> {
    let entry = require_official_entry(&ctx, &plugin_id)?;
    let db = state.db.as_ref();
    let actor_user_id = ctx.user_id.as_ref().map(|value| value.to_string());
    let Some(row) = registry::get_registry_by_id(db, &plugin_id)
        .await
        .map_err(|e| app_error(&ctx, ErrorCode::InternalError, e.to_string()))?
    else {
        return item_response(db, entry, &ctx).await;
    };

    if row.install_status == INSTALL_STATUS_RUNNING {
        stop_plugin_core(db, &plugin_id, actor_user_id.clone())
            .await
            .map_err(|e| app_error(&ctx, ErrorCode::InternalError, e))?;
    } else if let Some(manager) = get_plugin_runtime_manager()
        && manager.get_runtime_handle(&plugin_id).is_some()
    {
        stop_plugin_core(db, &plugin_id, actor_user_id.clone())
            .await
            .map_err(|e| app_error(&ctx, ErrorCode::InternalError, e))?;
    }

    if let Some(version) = row.current_version.as_ref()
        && let Some(version_row) =
            registry::get_version_by_plugin_and_version(db, &plugin_id, version)
                .await
                .map_err(|e| app_error(&ctx, ErrorCode::InternalError, e.to_string()))?
    {
        let package_dir = PathBuf::from(version_row.package_path);
        if tokio::fs::try_exists(&package_dir).await.unwrap_or(false) {
            tokio::fs::remove_dir_all(&package_dir).await.map_err(|e| {
                app_error(
                    &ctx,
                    ErrorCode::InternalError,
                    format!("failed to remove plugin package: {}", e),
                )
            })?;
        }
    }
    if let Some(manager) = get_plugin_runtime_manager() {
        let layout = manager.status_snapshot().layout;
        let component = sanitize_fs_component(&plugin_id);
        for dir in [
            PathBuf::from(&layout.packages_dir).join(&component),
            PathBuf::from(&layout.runtime_dir).join(&component),
        ] {
            if tokio::fs::try_exists(&dir).await.unwrap_or(false) {
                let _ = tokio::fs::remove_dir_all(&dir).await;
            }
        }
    }

    let _ = registry::delete_plugin_permission_grants_all(db, &plugin_id).await;
    let _ = registry::delete_plugin_versions(db, &plugin_id).await;
    let _ = registry::delete_plugin_nav_items(db, &plugin_id).await;
    let _ = registry::delete_plugin_registry(db, &plugin_id).await;
    let _ = registry::append_audit_log(
        db,
        &plugin_id,
        "official-disable",
        format!(
            "Disabled official plugin {} and kept its data",
            plugin_id
        ),
        actor_user_id,
    )
    .await;
    item_response(db, entry, &ctx).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ui(mount_entry: Option<&str>, official: Option<bool>) -> PluginUiManifest {
        PluginUiManifest {
            root: "index.html".to_string(),
            mount_path: None,
            sandboxed: None,
            mount_entry: mount_entry.map(str::to_string),
            official,
        }
    }

    #[test]
    fn whitelisted_official_plugin_with_mount_entry_can_mount() {
        assert!(mount_allowed(
            "com.fileuni.ikuai-bypass",
            Some(&ui(Some("mount.js"), Some(true)))
        ));
    }

    #[test]
    fn non_whitelisted_plugin_cannot_mount_even_when_declaring_official() {
        assert!(!mount_allowed(
            "com.example.fake",
            Some(&ui(Some("mount.js"), Some(true)))
        ));
    }

    #[test]
    fn whitelisted_plugin_without_official_flag_or_mount_entry_cannot_mount() {
        assert!(!mount_allowed(
            "com.fileuni.ikuai-bypass",
            Some(&ui(Some("mount.js"), None))
        ));
        assert!(!mount_allowed(
            "com.fileuni.ikuai-bypass",
            Some(&ui(None, Some(true)))
        ));
        assert!(!mount_allowed("com.fileuni.ikuai-bypass", None));
    }

    #[test]
    fn ikuai_preset_permissions_are_the_four_declared_permissions() -> Result<(), String> {
        let entry = official_entry("com.fileuni.ikuai-bypass")
            .ok_or_else(|| "official entry missing".to_string())?;
        let keys: Vec<String> = preset_permission_grants(entry)
            .into_iter()
            .map(|grant| {
                assert!(grant.granted);
                grant.permission_key
            })
            .collect();
        assert_eq!(
            keys,
            vec![
                "network".to_string(),
                "web-api".to_string(),
                "process-execution".to_string(),
                "auth-read".to_string()
            ]
        );
        Ok(())
    }

    #[test]
    fn manifest_without_mount_fields_still_parses() -> Result<(), String> {
        let manifest: PluginManifest = serde_json::from_str(
            r#"{
                "id": "com.example.old",
                "name": "Old",
                "version": "0.1.0",
                "summary": "s",
                "description": "d",
                "author": "a",
                "runtime": {"kind": "process", "program": "runtime/server"},
                "permissions": [],
                "tags": [],
                "ui": {"root": "index.html", "mount_path": null, "sandboxed": true},
                "market": null,
                "homepage_url": null,
                "repository_url": null,
                "checksum_sha256": null,
                "install_commands": null,
                "upgrade_commands": null,
                "uninstall_commands": null,
                "config_schema": null
            }"#,
        )
        .map_err(|e| e.to_string())?;
        let ui = manifest.ui.ok_or_else(|| "ui missing".to_string())?;
        assert_eq!(ui.mount_entry, None);
        Ok(())
    }

    #[test]
    fn manifest_with_mount_entry_parses_and_validates() -> Result<(), String> {
        let manifest: PluginManifest = serde_json::from_str(
            r#"{
                "id": "com.fileuni.ikuai-bypass",
                "name": "iKuai Bypass",
                "version": "0.1.0",
                "summary": "s",
                "description": "d",
                "author": "FileUni",
                "runtime": {"kind": "process", "program": "runtime/server"},
                "permissions": ["network", "web-api", "process-execution", "auth-read"],
                "tags": [],
                "ui": {"root": "index.html", "mount_path": null, "sandboxed": false, "mount_entry": "mount.js", "official": true},
                "market": null,
                "homepage_url": null,
                "repository_url": null,
                "checksum_sha256": null,
                "install_commands": null,
                "upgrade_commands": null,
                "uninstall_commands": null,
                "config_schema": null
            }"#,
        )
        .map_err(|e| e.to_string())?;
        manifest.validate()?;
        assert!(mount_allowed(&manifest.id, manifest.ui.as_ref()));
        Ok(())
    }
}
