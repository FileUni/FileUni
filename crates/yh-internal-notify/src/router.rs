use crate::handlers::notify;
use axum::{
    Router,
    routing::{delete, get, post},
};
use sea_orm::DatabaseConnection;
use std::sync::Arc;
use yh_api_middlewares::jwt_auth::{admin_permission_middleware, jwt_auth_middleware};
pub fn get_notify_router(db: Arc<DatabaseConnection>) -> Router {
    let user_routes = Router::new()
        .route("/", get(notify::list_notifications))
        .route("/unread-count", get(notify::get_unread_count))
        .route("/read", post(notify::mark_as_read))
        .route("/read-all", post(notify::mark_all_as_read))
        .route("/", delete(notify::delete_notifications))
        .layer(axum::middleware::from_fn(jwt_auth_middleware));
    let admin_routes = Router::new()
        .route("/", post(notify::admin_send_notification))
        .layer(axum::middleware::from_fn(admin_permission_middleware))
        .layer(axum::middleware::from_fn(jwt_auth_middleware));
    Router::new()
        .nest("/notifications", user_routes)
        .nest("/admin/notifications", admin_routes)
        .with_state(db)
}
