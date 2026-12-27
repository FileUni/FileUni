use crate::services::FileManagerService;
use axum::{
    Extension, Json,
    extract::{Query, State},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::{IntoParams, ToSchema};
use yh_api_middlewares::request_context::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct AppsQuery {
    #[schema(example = "pdf")]
    pub ext: String,
}
#[derive(Debug, Serialize, ToSchema)]
pub struct AppInfo {
    #[schema(example = "internal")]
    pub id: String,
    #[schema(example = "Internal Preview")]
    pub name: String,
    pub app_type: AppType,
    #[schema(example = "vscode://file")]
    pub protocol: Option<String>,
    #[schema(example = "/api/v1/integration/wopi/open?path={path}")]
    pub url_template: Option<String>,
    #[schema(example = "lucide:file")]
    pub icon: Option<String>,
}
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum AppType {
    Internal,
    Web,
    Local,
}


#[utoipa::path(
    get,
    path = "/api/v1/file/integration/apps",
    params(AppsQuery),
    responses(
        (status = 200, description = "Available apps", body = Resp)
    ),
    security(("jwt" = []))
)]
pub async fn get_available_apps(
    State(service): State<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Query(query): Query<AppsQuery>,
) -> Result<Response, AppError> {
    let mut apps = Vec::new();
    let ext = query.ext.to_lowercase();


    apps.push(AppInfo {
        id: "internal".to_string(),
        name: "Internal Preview".to_string(),
        app_type: AppType::Internal,
        protocol: None,
        url_template: None,
        icon: None,
    });
    let office_exts = [
        "doc", "docx", "dotx", "docm", "odt", "rtf", "txt", "html", "htm", "xls", "xlsx", "xltx",
        "xlsm", "xlsb", "ods", "csv", "ppt", "pptx", "potx", "pptm", "ppsm", "odp", "pdf", "djvu",
        "xps",
    ];
    if office_exts.contains(&ext.as_str()) {
        apps.push(AppInfo {
            id: "office-lite".to_string(),
            name: "Office Lite".to_string(),
            app_type: AppType::Internal,
            protocol: None,
            url_template: None,
            icon: None,
        });
    }

    let config_arc = service.wopi_service.get_config_arc();
    let config_read = config_arc.read().await;
    let config = &config_read.external_apps;
    let wopi_enabled = config.is_enabled() && config.is_wopi_enabled();
    if wopi_enabled && office_exts.contains(&ext.as_str()) {

        apps.push(AppInfo {
            id: "wopi-office".to_string(),
            name: "Office Online".to_string(),
            app_type: AppType::Web,
            protocol: None,
            url_template: Some("/api/v1/integration/wopi/open?path={path}".to_string()),
            icon: None,
        });
    }

    if ["mp4", "mkv", "avi", "mov", "flv"].contains(&ext.as_str()) {
        apps.push(AppInfo {
            id: "potplayer".to_string(),
            name: "PotPlayer".to_string(),
            app_type: AppType::Local,
            protocol: Some("potplayer://".to_string()),
            url_template: None,
            icon: None,
        });
        apps.push(AppInfo {
            id: "vlc".to_string(),
            name: "VLC".to_string(),
            app_type: AppType::Local,
            protocol: Some("vlc://".to_string()),
            url_template: None,
            icon: None,
        });
        apps.push(AppInfo {
            id: "iina".to_string(),
            name: "IINA".to_string(),
            app_type: AppType::Local,
            protocol: Some("iina://weblink?url=".to_string()),
            url_template: None,
            icon: None,
        });
    }

    if ["rs", "ts", "js", "py", "json", "toml", "yaml", "md"].contains(&ext.as_str()) {
        apps.push(AppInfo {
            id: "vscode".to_string(),
            name: "VS Code".to_string(),
            app_type: AppType::Local,
            protocol: Some("vscode://file".to_string()),
            url_template: None,
            icon: None,
        });
    }
    let data = serde_json::to_value(apps).map_err(|e| {
        AppError::new(
            ErrorCode::SerializationFailed,
            format!("Serialize apps payload failed: {}", e),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    Ok(Json(Resp::ok(context.request_id, context.client_ip, data)).into_response())
}
