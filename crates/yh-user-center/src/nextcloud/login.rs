use crate::services::ClientPasswordService;
use crate::nextcloud::infer_server_origin;
use crate::nextcloud::session_store::{KvSessionStore, NextcloudSessionNamespace};
use axum::Extension;
use axum::extract::{Form, Path};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use sea_orm::DatabaseConnection;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use url::form_urlencoded::byte_serialize;
use uuid::Uuid;

const LOGIN_V2_SESSION_TTL_SECS: u64 = 10 * 60;

#[derive(Clone, Serialize, Deserialize)]
struct LoginV2Session {
    server: String,
    login_name: Option<String>,
    password: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct LoginV2InitResponse {
    pub poll: LoginV2PollInfo,
    pub login: String,
}

#[derive(Debug, Serialize)]
pub struct LoginV2PollInfo {
    pub token: String,
    pub endpoint: String,
}

#[derive(Debug, Serialize)]
pub struct LoginV2PollResponse {
    pub server: String,
    #[serde(rename = "loginName")]
    pub login_name: String,
    #[serde(rename = "appPassword")]
    pub app_password: String,
}

#[derive(Debug, Serialize)]
pub struct LoginFlowSubmitResponse {
    pub redirect_url: String,
}

#[derive(Debug, Serialize)]
pub struct LoginFlowDoneResponse {
    pub completed: bool,
}

#[derive(Debug, Deserialize)]
pub struct LoginFormData {
    pub user: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginPollFormData {
    pub token: String,
}

fn login_v2_session_store() -> KvSessionStore<LoginV2Session> {
    KvSessionStore::new(
        NextcloudSessionNamespace::LoginV2,
        LOGIN_V2_SESSION_TTL_SECS,
    )
}

pub async fn init_login_v2(headers: HeaderMap) -> Response {
    let Some(server) = infer_server_origin(&headers) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let token = Uuid::new_v4().to_string();
    let session = LoginV2Session {
        server: server.clone(),
        login_name: None,
        password: None,
    };
    if login_v2_session_store()
        .put(token.as_str(), &session)
        .await
        .is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    axum::Json(LoginV2InitResponse {
        poll: LoginV2PollInfo {
            token: token.clone(),
            endpoint: format!("{}/login/v2/poll", server),
        },
        login: format!("{}/index.php/login/v2/flow/{}", server, token),
    })
    .into_response()
}

pub async fn poll_login_v2(Form(form): Form<LoginPollFormData>) -> Response {
    let store = login_v2_session_store();
    let Ok(session) = store.take(&form.token).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let Some(session) = session else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let (Some(login_name), Some(password)) =
        (session.login_name.as_ref(), session.password.as_ref())
    else {
        if store.put(&form.token, &session).await.is_err() {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
        return StatusCode::NOT_FOUND.into_response();
    };
    let server = session.server.clone();
    axum::Json(LoginV2PollResponse {
        server,
        login_name: login_name.clone(),
        app_password: password.clone(),
    })
    .into_response()
}

pub async fn show_login_v2_flow(Path(token): Path<String>) -> Response {
    let Ok(exists) = login_v2_session_store().exists(token.as_str()).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    if !exists {
        return StatusCode::NOT_FOUND.into_response();
    }
    Redirect::temporary(&format!(
        "/#mod=public&page=nextcloud-login&mode=v2&token={}",
        token
    ))
    .into_response()
}

pub async fn submit_login_v2_flow(
    Path(token): Path<String>,
    headers: HeaderMap,
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Form(form): Form<LoginFormData>,
) -> Response {
    let Ok(Some(user)) =
        ClientPasswordService::authenticate_protocol_user(db.as_ref(), &form.user, &form.password)
            .await
    else {
        return login_error_response(&headers, "Invalid username or password.");
    };
    let store = login_v2_session_store();
    let session = match store.get(&token).await {
        Ok(Some(session)) => session,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let mut session = session;
    session.login_name = Some(user.username);
    session.password = Some(form.password);
    if store.put(&token, &session).await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    if wants_json(&headers) {
        return axum::Json(LoginFlowDoneResponse { completed: true }).into_response();
    }
    html_response(
        "<html><body><h1>Login completed</h1><p>You can return to the Nextcloud app now.</p></body></html>"
            .to_string(),
    )
}

pub async fn show_login_flow(headers: HeaderMap) -> Response {
    let _ = infer_server_origin(&headers);
    Redirect::temporary("/#mod=public&page=nextcloud-login&mode=legacy").into_response()
}

pub async fn submit_login_flow(
    headers: HeaderMap,
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Form(form): Form<LoginFormData>,
) -> Response {
    let Ok(Some(user)) =
        ClientPasswordService::authenticate_protocol_user(db.as_ref(), &form.user, &form.password)
            .await
    else {
        return login_error_response(&headers, "Invalid username or password.");
    };
    let Some(server) = infer_server_origin(&headers) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let redirect_url = format!(
        "nc://login/server:{}&user:{}&password:{}",
        php_urlencode(&server),
        php_urlencode(&user.username),
        php_urlencode(&form.password),
    );
    if wants_json(&headers) {
        return axum::Json(LoginFlowSubmitResponse { redirect_url }).into_response();
    }
    Redirect::temporary(&redirect_url).into_response()
}

fn php_urlencode(value: &str) -> String {
    byte_serialize(value.as_bytes()).collect::<String>()
}

fn render_login_form_html(action: &str, title: &str, message: &str) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{}</title><style>body{{font-family:system-ui,sans-serif;background:#f6f7f9;color:#111827;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0}}main{{width:min(420px,92vw);background:#fff;border:1px solid #e5e7eb;border-radius:16px;padding:24px;box-shadow:0 12px 30px rgba(0,0,0,.08)}}h1{{font-size:22px;margin:0 0 10px}}p{{color:#4b5563;line-height:1.5}}label{{display:block;font-size:14px;margin:16px 0 6px}}input{{width:100%;height:40px;padding:0 12px;border:1px solid #d1d5db;border-radius:10px;box-sizing:border-box}}button{{margin-top:18px;width:100%;height:42px;border:0;border-radius:10px;background:#2563eb;color:#fff;font-weight:600}}</style></head><body><main><h1>{}</h1><p>{}</p><form method=\"post\" action=\"{}\"><label>Username</label><input name=\"user\" autocomplete=\"username\" required><label>Password</label><input name=\"password\" type=\"password\" autocomplete=\"current-password\" required><button type=\"submit\">Continue</button></form></main></body></html>",
        escape_html(title),
        escape_html(title),
        escape_html(message),
        action,
    )
}

fn html_response(html: impl Into<String>) -> Response {
    (
        StatusCode::OK,
        [(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")],
        html.into(),
    )
        .into_response()
}

fn wants_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::ACCEPT)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains("application/json"))
}

fn login_error_response(headers: &HeaderMap, message: &str) -> Response {
    if wants_json(headers) {
        return (
            StatusCode::UNAUTHORIZED,
            axum::Json(serde_json::json!({
                "message": message,
            })),
        )
            .into_response();
    }
    html_response(render_login_form_html(
        "/index.php/login/flow",
        "Sign in to FileUni",
        message,
    ))
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
