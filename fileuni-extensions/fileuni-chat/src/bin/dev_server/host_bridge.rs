use axum::http::HeaderMap;
use fileuni_chat::{
    notification::build_chat_notification_request,
    runtime_model::{ChatMessageModel, RoomModel},
};

const HEADER_USER_ID: &str = "X-Plugin-User-ID";
const HEADER_USER_NAME: &str = "X-Plugin-User-Name";
const HEADER_USER_ROLE: &str = "X-Plugin-User-Role";

#[derive(Debug, Clone)]
pub struct ForwardedUser {
    pub user_id: String,
    pub username: Option<String>,
    pub role_id: i16,
}

impl ForwardedUser {
    pub fn display_name(&self) -> &str {
        self.username.as_deref().unwrap_or(self.user_id.as_str())
    }
}

fn header_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

pub fn forwarded_user_from_headers(headers: &HeaderMap) -> Option<ForwardedUser> {
    let user_id = header_value(headers, HEADER_USER_ID)?;
    let role_id = header_value(headers, HEADER_USER_ROLE)
        .and_then(|value| value.parse::<i16>().ok())?;
    Some(ForwardedUser {
        user_id,
        username: header_value(headers, HEADER_USER_NAME),
        role_id,
    })
}

pub async fn send_chat_notification(
    room: &RoomModel,
    message: &ChatMessageModel,
    recipients: &[String],
    actor: Option<&ForwardedUser>,
) -> Result<(), String> {
    if recipients.is_empty() {
        return Ok(());
    }

    let host_api_base_url = std::env::var("FILEUNI_PLUGIN_HOST_API_BASE_URL")
        .map_err(|_| "FILEUNI_PLUGIN_HOST_API_BASE_URL is missing".to_string())?;
    let host_api_token = std::env::var("FILEUNI_PLUGIN_HOST_API_TOKEN")
        .map_err(|_| "FILEUNI_PLUGIN_HOST_API_TOKEN is missing".to_string())?;
    let plugin_id =
        std::env::var("FILEUNI_PLUGIN_ID").unwrap_or_else(|_| "com.fileuni.chat".to_string());
    let sender_display_name = actor.map(ForwardedUser::display_name).unwrap_or(&message.from);
    let body = build_chat_notification_request(
        &plugin_id,
        room,
        message,
        recipients,
        actor.map(|value| value.user_id.as_str()),
        sender_display_name,
    );

    let url = format!(
        "{}/notifications/send",
        host_api_base_url.trim_end_matches('/'),
    );
    let client = reqwest::Client::new();
    let mut request = client
        .post(url)
        .header("Authorization", format!("Bearer {}", host_api_token))
        .json(&body);
    if let Some(actor) = actor {
        request = request
            .header(HEADER_USER_ID, actor.user_id.as_str())
            .header(HEADER_USER_ROLE, actor.role_id.to_string());
        if let Some(username) = actor.username.as_deref() {
            request = request.header(HEADER_USER_NAME, username);
        }
    }

    let response = request
        .send()
        .await
        .map_err(|error| format!("chat notification request failed: {}", error))?;

    let status = response.status();

    if status.is_success() {
        return Ok(());
    }


    if status.as_u16() == 403 {
        let body = response.text().await.unwrap_or_default();
        eprintln!("Permission denied when sending chat notification: {}", body);
        eprintln!("Ensure the plugin has 'auth-read' and 'user-lookup' permissions in plugin.json");
        return Err(format!(
            "Permission denied: missing required permissions for /notifications/send endpoint. {}",
            body
        ));
    }

    let body = response.text().await.unwrap_or_default();
    Err(format!(
        "chat notification request returned status {}: {}",
        status, body
    ))
}
