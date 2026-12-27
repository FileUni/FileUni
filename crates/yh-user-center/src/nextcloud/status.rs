use axum::Json;
use axum::response::IntoResponse;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct StatusPayload {
    pub installed: bool,
    pub maintenance: bool,
    #[serde(rename = "needsDbUpgrade")]
    pub needs_db_upgrade: bool,
    pub version: String,
    pub versionstring: String,
    pub edition: String,
    pub productname: String,
    #[serde(rename = "extendedSupport")]
    pub extended_support: bool,
}

impl StatusPayload {
    pub fn nextcloud_compatible() -> Self {
        Self {
            installed: true,
            maintenance: false,
            needs_db_upgrade: false,
            version: "31.0.0.0".to_string(),
            versionstring: "31.0.0".to_string(),
            edition: String::new(),
            productname: "FileUni".to_string(),
            extended_support: false,
        }
    }
}

pub async fn get_status() -> impl IntoResponse {
    Json(StatusPayload::nextcloud_compatible())
}
