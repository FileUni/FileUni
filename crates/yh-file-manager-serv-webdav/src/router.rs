use crate::WebDav;
use crate::config::WebDavConfigManager;
use axum::{
    Router,
    body::Body,
    extract::State,
    http::Request,
    response::{IntoResponse, Response},
    routing::any,
};
use sea_orm::DatabaseConnection;
use std::sync::Arc;
use yh_filemanager_vfs_storage_hub::VfsStorageHub;

pub async fn create_webdav_router(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
    config_manager: Arc<WebDavConfigManager>,
) -> Result<Router, Box<dyn std::error::Error>> {
    let webdav = Arc::new(WebDav::new_with_config(
        db,
        storage_hub,
        journal_logger,
        sentinel,
        config_manager,
    ));


    let router = Router::new()
        .route("/", any(webdav_handler))
        .route("/{*path}", any(webdav_handler))
        .with_state(webdav);
    Ok(router)
}

pub async fn create_public_webdav_router(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
    config_manager: Arc<WebDavConfigManager>,
) -> Result<Router, Box<dyn std::error::Error>> {
    let webdav = Arc::new(WebDav::new_with_config(
        db,
        storage_hub,
        journal_logger,
        sentinel,
        config_manager,
    ));
    let router = Router::new()
        .route("/", any(public_webdav_handler))
        .route("/{*path}", any(public_webdav_handler))
        .with_state(webdav);
    Ok(router)
}

async fn webdav_handler(State(webdav): State<Arc<WebDav>>, req: Request<Body>) -> Response {
    webdav.handle_request(req).await.into_response()
}

async fn public_webdav_handler(State(webdav): State<Arc<WebDav>>, req: Request<Body>) -> Response {
    crate::nextcloud::public_dav::handle_public_share_request(webdav.as_ref(), req)
        .await
        .into_response()
}

pub async fn create_webdav_router_with_config_path(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
    config_path: &str,
) -> Result<Router, Box<dyn std::error::Error>> {
    let config_manager = Arc::new(WebDavConfigManager::new(config_path).await?);
    create_webdav_router(db, storage_hub, journal_logger, sentinel, config_manager).await
}
