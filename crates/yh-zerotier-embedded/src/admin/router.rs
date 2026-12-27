use axum::Router;

pub fn create_router() -> Router {
    Router::new()
        .route(
            "/status",
            axum::routing::get(super::handler::get_status_handler),
        )
        .route("/join", axum::routing::post(super::handler::join_handler))
        .route(
            "/disconnect",
            axum::routing::post(super::handler::disconnect_handler),
        )
        .route(
            "/reconnect",
            axum::routing::post(super::handler::reconnect_handler),
        )
        .route(
            "/keypair/generate",
            axum::routing::post(super::handler::generate_keypair_handler),
        )
        .route(
            "/support-matrix",
            axum::routing::get(super::handler::get_support_matrix_handler),
        )
        .route(
            "/plan-preview",
            axum::routing::get(super::handler::get_plan_preview_handler),
        )
}
