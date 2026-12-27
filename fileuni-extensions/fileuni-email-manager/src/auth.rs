use axum::http::HeaderMap;
use serde::Serialize;

const HEADER_USER_ID: &str = "X-Plugin-User-ID";
const HEADER_USER_NAME: &str = "X-Plugin-User-Name";
const HEADER_USER_ROLE: &str = "X-Plugin-User-Role";
pub const AUTHORIZATION_HEADER: &str = "Authorization";
pub const PLUGIN_AUTHORIZATION_HEADER: &str = "X-Plugin-Authorization";

#[derive(Debug, Clone, Serialize)]
pub struct ForwardedUser {
    pub user_id: String,
    pub username: Option<String>,
    pub role_id: i16,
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
        .and_then(|value| value.parse::<i16>().ok())
        .unwrap_or(100);
    Some(ForwardedUser {
        user_id,
        username: header_value(headers, HEADER_USER_NAME),
        role_id,
    })
}

pub fn bearer_token_from_headers(headers: &HeaderMap) -> Option<String> {
    header_value(headers, AUTHORIZATION_HEADER)
        .or_else(|| header_value(headers, PLUGIN_AUTHORIZATION_HEADER))
        .and_then(|value| value.strip_prefix("Bearer ").map(str::trim).map(ToOwned::to_owned))
        .filter(|value| !value.is_empty())
}
