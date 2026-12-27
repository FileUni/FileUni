use crate::config::get_externalize_net_config;
use crate::hosting::handlers;
use crate::hosting::manager::init_website_runtime_manager;
use axum::{
    Router,
    middleware::from_fn,
    routing::{get, post, put},
};
use sea_orm::DatabaseConnection;
use std::sync::Arc;
pub async fn create_router(
    db: Arc<DatabaseConnection>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
) -> Result<Router, String> {
    let manager = init_website_runtime_manager(db, journal_logger).await?;
    let cfg =
        yh_config_infra::config_require_manager!(get_externalize_net_config(), "externalize_net");
    let guard = cfg.read().await;
    let admin_api_enabled = guard.externalize_net.is_admin_api_enabled();
    if !admin_api_enabled {
        return Ok(Router::new());
    }
    Ok(Router::new()
        .route(
            "/sites",
            get(handlers::list_sites).post(handlers::create_site),
        )
        .route(
            "/sites/{id}",
            put(handlers::update_site).delete(handlers::delete_site),
        )
        .route("/reload", post(handlers::reload_runtime))
        .route("/test-upstream", post(handlers::test_upstream))
        .layer(from_fn(
            yh_api_middlewares::jwt_auth::admin_permission_middleware,
        ))
        .layer(from_fn(yh_api_middlewares::jwt_auth::jwt_auth_middleware))
        .layer(axum::Extension(manager)))
}
