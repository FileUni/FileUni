use super::{login, ocs, status};
use axum::{
    Router,
    routing::{delete, get, post},
};
use sea_orm::DatabaseConnection;
use std::sync::Arc;

pub fn create_router(db: Arc<DatabaseConnection>) -> Router {
    let ocs_router = Router::new()
        .route("/cloud/user", get(ocs::current_user_handler))
        .route(
            "/core/getapppassword",
            get(ocs::app_password_handler).post(ocs::app_password_handler),
        )
        .route("/core/apppassword", delete(ocs::delete_app_password));

    Router::new()
        .route("/status.php", get(status::get_status))
        .route(
            "/index.php/login/flow",
            get(login::show_login_flow).post(login::submit_login_flow),
        )
        .route("/index.php/login/v2", post(login::init_login_v2))
        .route("/login/v2/poll", post(login::poll_login_v2))
        .route("/index.php/login/v2/poll", post(login::poll_login_v2))
        .route(
            "/login/v2/flow/{token}",
            get(login::show_login_v2_flow).post(login::submit_login_v2_flow),
        )
        .route(
            "/index.php/login/v2/flow/{token}",
            get(login::show_login_v2_flow).post(login::submit_login_v2_flow),
        )
        .nest("/ocs/v1.php", ocs_router.clone())
        .nest("/ocs/v2.php", ocs_router)
        .layer(axum::Extension(db))
}
