use crate::config::get_extension_manager_v2_config;
use crate::installer::{
    InstallPluginOptions, InstallPluginResult, register_plugin_from_zip_bytes,
    INSTALL_STATUS_PENDING,
};
use crate::manager::get_runtime_status_snapshot;
use crate::registry::{self, RegistryStats};
use sea_orm::DatabaseConnection;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use utoipa::ToSchema;

pub const DEFAULT_PLUGIN_MARKET_BASE_URL: &str = "https://fileuni.com/plugins.json";
pub const DEFAULT_PLUGIN_PACKAGE_SUFFIX: &str = ".zip.fupkg";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct MarketInstallFromUrlRequest {
    pub download_url: String,
    pub actor_user_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct MarketInstallFromUrlResponse {
    pub plugin_id: String,
    pub version: String,
    pub package_dir: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct MarketCatalogResponse {
    pub schema_version: u64,
    pub source: String,
    pub generated_at: String,
    pub plugin_count: usize,
    pub stats: RegistryStats,
}

pub async fn market_catalog_url() -> Result<String, String> {
    let config_arc = get_extension_manager_v2_config()
        .ok_or_else(|| "extension_manager_v2 config is not initialized".to_string())?;
    let guard = config_arc.read().await;
    Ok(guard.extension_manager_v2.get_market_catalog_url())
}

async fn market_client() -> Result<reqwest::Client, String> {
    let config_arc = get_extension_manager_v2_config()
        .ok_or_else(|| "extension_manager_v2 config is not initialized".to_string())?;
    let timeout_sec = {
        let guard = config_arc.read().await;
        guard.extension_manager_v2.get_market_request_timeout_sec()
    };
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_sec))
        .build()
        .map_err(|e| format!("failed to build plugin market client: {}", e))
}

pub async fn fetch_catalog_from(catalog_url: &str) -> Result<serde_json::Value, String> {
    let response = market_client()
        .await?
        .get(catalog_url)
        .send()
        .await
        .map_err(|e| format!("failed to fetch plugin market catalog: {}", e))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!(
            "plugin market catalog request failed with status {}",
            status
        ));
    }
    response
        .json::<serde_json::Value>()
        .await
        .map_err(|e| format!("failed to parse plugin market catalog: {}", e))
}

pub async fn fetch_catalog() -> Result<serde_json::Value, String> {
    let catalog_url = market_catalog_url().await?;
    fetch_catalog_from(&catalog_url).await
}

pub fn find_catalog_download_url(catalog: &serde_json::Value, plugin_id: &str) -> Option<String> {
    catalog
        .get("plugins")?
        .as_array()?
        .iter()
        .find(|plugin| plugin.get("id").and_then(|value| value.as_str()) == Some(plugin_id))?
        .get("downloadUrl")?
        .as_str()
        .map(str::to_string)
        .filter(|url| !url.trim().is_empty())
}

pub async fn install_package_from_download_url(
    db: &DatabaseConnection,
    packages_root: &std::path::Path,
    request: MarketInstallFromUrlRequest,
) -> Result<InstallPluginResult, String> {
    if !request
        .download_url
        .ends_with(DEFAULT_PLUGIN_PACKAGE_SUFFIX)
    {
        return Err(format!(
            "plugin package download URL must end with {}",
            DEFAULT_PLUGIN_PACKAGE_SUFFIX
        ));
    }
    let response = market_client()
        .await?
        .get(&request.download_url)
        .send()
        .await
        .map_err(|e| format!("failed to download plugin package: {}", e))?;
    if !response.status().is_success() {
        return Err(format!(
            "plugin package download failed with status {}",
            response.status()
        ));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("failed to read plugin package response body: {}", e))?;
    register_plugin_from_zip_bytes(
        db,
        packages_root,
        &bytes,
        InstallPluginOptions {
            source_kind: "market".to_string(),
            market_origin: Some(request.download_url.clone()),
            actor_user_id: request.actor_user_id,
        },
    )
    .await
}

pub async fn install_from_download_url(
    db: &DatabaseConnection,
    packages_root: &std::path::Path,
    request: MarketInstallFromUrlRequest,
) -> Result<serde_json::Value, String> {
    let result = install_package_from_download_url(db, packages_root, request).await?;
    serde_json::to_value(MarketInstallFromUrlResponse {
        plugin_id: result.plugin_id,
        version: result.version,
        package_dir: result.package_dir,
        status: INSTALL_STATUS_PENDING.to_string(),
    })
    .map_err(|e| e.to_string())
}

pub async fn market_catalog_snapshot(
    db: &DatabaseConnection,
) -> Result<MarketCatalogResponse, sea_orm::DbErr> {
    let stats = registry::collect_stats(db).await?;
    get_runtime_status_snapshot().await.map_err(|e| {
        sea_orm::DbErr::Custom(format!("plugin runtime status snapshot failed: {}", e))
    })?;
    let source = market_catalog_url()
        .await
        .map_err(sea_orm::DbErr::Custom)?;
    Ok(MarketCatalogResponse {
        schema_version: 1,
        source,
        generated_at: chrono::Utc::now().to_rfc3339(),
        plugin_count: stats.plugin_count as usize,
        stats,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_download_url_by_plugin_id() {
        let catalog = serde_json::json!({
            "plugins": [
                {"id": "com.example.other", "downloadUrl": "https://example.com/other.zip.fupkg"},
                {"id": "com.fileuni.ikuai-bypass", "downloadUrl": "http://127.0.0.1:18080/ikuai.zip.fupkg"}
            ]
        });
        assert_eq!(
            find_catalog_download_url(&catalog, "com.fileuni.ikuai-bypass"),
            Some("http://127.0.0.1:18080/ikuai.zip.fupkg".to_string())
        );
        assert_eq!(
            find_catalog_download_url(&catalog, "com.example.missing"),
            None
        );
    }

    #[test]
    fn catalog_without_plugins_has_no_download_url() {
        assert_eq!(
            find_catalog_download_url(&serde_json::json!({}), "com.fileuni.ikuai-bypass"),
            None
        );
    }
}
