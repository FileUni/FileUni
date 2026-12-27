use crate::handlers;
use axum::{
    Router,
    middleware::from_fn,
    routing::{get, post, put},
};
use sea_orm::DatabaseConnection;
use std::sync::Arc;

pub async fn create_router(db: Arc<DatabaseConnection>) -> Result<Router, String> {
    Ok(Router::new()
        .route("/providers/profiles", get(handlers::list_provider_profiles))
        .route(
            "/providers/accounts",
            get(handlers::list_provider_accounts).post(handlers::create_provider_account),
        )
        .route(
            "/providers/accounts/{id}",
            put(handlers::update_provider_account).delete(handlers::delete_provider_account),
        )
        .route(
            "/providers/accounts/{id}/test-dns",
            post(handlers::test_provider_dns),
        )
        .route(
            "/providers/accounts/{id}/test-auth",
            post(handlers::test_provider_auth),
        )
        .route(
            "/zerossl/accounts",
            get(handlers::list_zerossl_accounts).post(handlers::create_zerossl_account),
        )
        .route(
            "/zerossl/accounts/{id}",
            put(handlers::update_zerossl_account).delete(handlers::delete_zerossl_account),
        )
        .route(
            "/ddns/entries",
            get(handlers::list_ddns_entries).post(handlers::create_ddns_entry),
        )
        .route(
            "/ddns/entries/{id}",
            put(handlers::update_ddns_entry).delete(handlers::delete_ddns_entry),
        )
        .route("/ddns/entries/{id}/run", post(handlers::run_ddns_entry_now))
        .route(
            "/ddns/entries/{id}/check",
            post(handlers::check_ddns_entry_now),
        )
        .route(
            "/ddns/entries/{id}/inspect",
            post(handlers::inspect_ddns_entry_now),
        )
        .route(
            "/ddns/entries/{id}/logs",
            get(handlers::list_ddns_entry_logs),
        )
        .route("/ddns/run-all", post(handlers::run_ddns_all_now))
        .route("/ddns/plan", post(handlers::plan_ddns))
        .route(
            "/certs",
            get(handlers::list_certs).post(handlers::create_cert),
        )
        .route("/certs/plan", post(handlers::plan_certs))
        .route("/certs/run-all-check", post(handlers::run_certs_check_now))
        .route(
            "/certs/{id}",
            put(handlers::update_cert).delete(handlers::delete_cert),
        )
        .route("/certs/{id}/run", post(handlers::run_cert_now))
        .route("/certs/{id}/check", post(handlers::check_cert_now))
        .route("/certs/{id}/test-dns01", post(handlers::test_cert_dns01))
        .route("/certs/{id}/logs", get(handlers::list_cert_logs))
        .route("/certs/{id}/download", get(handlers::download_cert))
        .route("/certs/{id}/export", post(handlers::export_cert))
        .route("/assets/domains", get(handlers::list_domain_assets))
        .route("/assets/certs", get(handlers::list_cert_assets))
        .layer(from_fn(
            yh_api_middlewares::jwt_auth::admin_permission_middleware,
        ))
        .layer(from_fn(yh_api_middlewares::jwt_auth::jwt_auth_middleware))
        .layer(axum::Extension(db)))
}
