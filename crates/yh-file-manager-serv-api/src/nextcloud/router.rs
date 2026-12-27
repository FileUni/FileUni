use super::{direct_editing, notes, ocs, preview, public_share};
use crate::FileManagerService;
use crate::handlers::download::get_content_with_download_token;
use axum::{
    Extension, Router, extract::Path, http::StatusCode, response::IntoResponse, routing::get,
};
use std::sync::Arc;

pub fn create_router(file_manager_service: Arc<FileManagerService>) -> Router {
    let ocs_router = ocs::create_ocs_router();
    Router::new()
        .route("/index.php/204", get(nextcloud_no_content))
        .route("/index.php/core/preview", get(preview::get_preview))
        .route("/core/preview", get(preview::get_preview))
        .route(
            "/index.php/s/{token}",
            get(public_share::redirect_public_share),
        )
        .route("/s/{token}", get(public_share::redirect_public_share))
        .route(
            "/remote.php/direct/{token}",
            get(get_direct_download_file).head(get_direct_download_file),
        )
        .nest("/ocs/v1.php", ocs_router.clone())
        .nest("/ocs/v2.php", ocs_router)
        .nest("/index.php/apps/notes/api/v1", notes::create_notes_router())
        .nest("/apps/notes/api/v1", notes::create_notes_router())
        .nest(
            "/index.php/apps/notes/api/v1.4",
            Router::new()
                .route("/settings", get(notes::get_settings))
                .route(
                    "/attachment/{noteid}",
                    get(notes::get_attachment).post(notes::upload_attachment),
                ),
        )
        .nest(
            "/apps/notes/api/v1.4",
            Router::new()
                .route("/settings", get(notes::get_settings))
                .route(
                    "/attachment/{noteid}",
                    get(notes::get_attachment).post(notes::upload_attachment),
                ),
        )
        .nest(
            "/index.php/apps/files",
            direct_editing::create_files_direct_editing_router(),
        )
        .nest(
            "/apps/files",
            direct_editing::create_files_direct_editing_router(),
        )
        .layer(axum::Extension(file_manager_service))
}

async fn nextcloud_no_content() -> impl IntoResponse {
    StatusCode::NO_CONTENT
}

async fn get_direct_download_file(
    Extension(service): Extension<Arc<FileManagerService>>,
    method: axum::http::Method,
    headers: axum::http::HeaderMap,
    Path(token): Path<String>,
) -> impl IntoResponse {
    match get_content_with_download_token(service, method, headers, &token, true).await {
        Ok(response) => response,
        Err(error) => error.into_response(),
    }
}
