use crate::services::ClientPasswordService;
use crate::models::users::Model as UserModel;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use sea_orm::DatabaseConnection;

pub struct AuthenticatedUser {
    pub user: UserModel,
    pub identifier: String,
    pub password: String,
}

#[allow(clippy::result_large_err)]
pub async fn authenticate_basic(
    db: &DatabaseConnection,
    headers: &HeaderMap,
) -> Result<AuthenticatedUser, Response> {
    let Some(auth_header) = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
    else {
        return Err(unauthorized_response());
    };
    if !auth_header.starts_with("Basic ") {
        return Err(unauthorized_response());
    }
    let encoded = auth_header
        .strip_prefix("Basic ")
        .ok_or_else(unauthorized_response)?;
    let decoded = BASE64_STANDARD
        .decode(encoded)
        .map_err(|_| unauthorized_response())?;
    let credentials = String::from_utf8(decoded).map_err(|_| unauthorized_response())?;
    let (identifier, password) = credentials
        .split_once(':')
        .ok_or_else(unauthorized_response)?;

    match ClientPasswordService::authenticate_protocol_user(db, identifier, password).await {
        Ok(Some(user)) => Ok(AuthenticatedUser {
            user,
            identifier: identifier.to_string(),
            password: password.to_string(),
        }),
        _ => Err(unauthorized_response()),
    }
}

fn unauthorized_response() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        [(
            header::WWW_AUTHENTICATE,
            "Basic realm=\"Nextcloud Compatibility\"",
        )],
        "Authentication required",
    )
        .into_response()
}
