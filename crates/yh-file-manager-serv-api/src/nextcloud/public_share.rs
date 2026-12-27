use axum::extract::Path;
use axum::response::{IntoResponse, Redirect};

pub async fn redirect_public_share(Path(token): Path<String>) -> impl IntoResponse {
    Redirect::temporary(&format!("/#mod=file-manager&page=share&token={}", token))
}
