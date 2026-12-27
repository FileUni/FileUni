use super::auth::{AuthenticatedUser, authenticate_basic};
use super::status::StatusPayload;
use axum::Json;
use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use sea_orm::DatabaseConnection;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Deserialize)]
pub struct OcsFormatQuery {
    pub format: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub enum OcsFormat {
    Json,
    Xml,
}

pub fn select_ocs_format(headers: &HeaderMap, format_query: Option<&str>) -> OcsFormat {
    if format_query.is_some_and(|value| value.eq_ignore_ascii_case("json")) {
        return OcsFormat::Json;
    }
    if headers
        .get(header::ACCEPT)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains("application/json"))
    {
        return OcsFormat::Json;
    }
    OcsFormat::Xml
}

pub async fn get_current_user(
    db: &DatabaseConnection,
    headers: &HeaderMap,
    format_query: Option<&str>,
) -> Response {
    let format = select_ocs_format(headers, format_query);
    let auth = match authenticate_basic(db, headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let data = json!({
        "id": auth.user.username,
        "enabled": true,
        "display-name": auth.user.full_name,
        "email": auth.user.email,
        "backend": "fileuni",
        "storageLocation": format!("/remote.php/dav/files/{}/", auth.user.username),
    });
    match format {
        OcsFormat::Json => ocs_json_response(StatusCode::OK, "ok", 100, "OK", data),
        OcsFormat::Xml => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
            render_user_xml(&data),
        )
            .into_response(),
    }
}

pub async fn get_app_password(
    db: &DatabaseConnection,
    headers: &HeaderMap,
    format_query: Option<&str>,
) -> Response {
    let format = select_ocs_format(headers, format_query);
    let auth = match authenticate_basic(db, headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };

    let data = json!({
        "apppassword": auth.password,
        "loginName": auth.user.username,
    });
    match format {
        OcsFormat::Json => ocs_json_response(StatusCode::OK, "ok", 200, "OK", data),
        OcsFormat::Xml => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
            render_app_password_xml(&data),
        )
            .into_response(),
    }
}

pub async fn delete_app_password() -> Response {


    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ocs><meta><status>ok</status><statuscode>200</statuscode><message>OK</message></meta><data/></ocs>",
    )
        .into_response()
}

pub async fn current_user_handler(
    axum::Extension(db): axum::Extension<std::sync::Arc<DatabaseConnection>>,
    headers: HeaderMap,
    Query(query): Query<OcsFormatQuery>,
) -> Response {
    get_current_user(db.as_ref(), &headers, query.format.as_deref()).await
}

pub async fn app_password_handler(
    axum::Extension(db): axum::Extension<std::sync::Arc<DatabaseConnection>>,
    headers: HeaderMap,
    Query(query): Query<OcsFormatQuery>,
) -> Response {
    get_app_password(db.as_ref(), &headers, query.format.as_deref()).await
}

pub fn status_capability() -> StatusPayload {
    StatusPayload::nextcloud_compatible()
}

pub fn ocs_json_response(
    status: StatusCode,
    status_text: &str,
    status_code: u16,
    message: &str,
    data: Value,
) -> Response {
    (
        status,
        Json(json!({
            "ocs": {
                "meta": {
                    "status": status_text,
                    "statuscode": status_code,
                    "message": message,
                },
                "data": data,
            }
        })),
    )
        .into_response()
}

pub fn render_user_xml(data: &Value) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ocs><meta><status>ok</status><statuscode>100</statuscode><message>OK</message></meta><data><id>{}</id><enabled>true</enabled><display-name>{}</display-name><email>{}</email><backend>{}</backend><storageLocation>{}</storageLocation></data></ocs>",
        escape_xml(data["id"].as_str().unwrap_or_default()),
        escape_xml(data["display-name"].as_str().unwrap_or_default()),
        escape_xml(data["email"].as_str().unwrap_or_default()),
        escape_xml(data["backend"].as_str().unwrap_or_default()),
        escape_xml(data["storageLocation"].as_str().unwrap_or_default()),
    )
}

pub fn render_app_password_xml(data: &Value) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ocs><meta><status>ok</status><statuscode>200</statuscode><message>OK</message></meta><data><apppassword>{}</apppassword><loginName>{}</loginName></data></ocs>",
        escape_xml(data["apppassword"].as_str().unwrap_or_default()),
        escape_xml(data["loginName"].as_str().unwrap_or_default()),
    )
}

pub fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
