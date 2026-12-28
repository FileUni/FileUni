use crate::handlers::common::UserApi;
use crate::handlers::{
    admin, auth, client_passwords, forgot_password, reset_password, totp, user, verification,
};
use axum::{
    Router, middleware,
    routing::{delete, get, post, put},
};
use std::sync::Arc;
use yh_api_middlewares::{RequestContext, jwt_auth::jwt_auth_middleware};
use yh_response::Resp;
#[utoipa::path(
    get,
    path = "/api/v1/users/public/ping",
    responses(
        (status = 200, description = "Health check successful", body = Resp)
    )
)]
async fn ping_handler() -> axum::response::Json<yh_response::Resp> {
    UserApi::ping().await
}

async fn get_jwt_config() -> Result<Arc<yh_api_middlewares::jwt_auth::JwtConfig>, String> {
    let config = crate::config::get_user_center_config()
        .ok_or_else(|| "User center config is not initialized".to_string())?;
    let read = config.read().await;
    let u = &read.user_center;

    let access_key = crate::config::get_access_key()
        .await
        .ok_or_else(|| "user_center.access_token_secret is not ready".to_string())?;
    let refresh_key = crate::config::get_refresh_key()
        .await
        .ok_or_else(|| "user_center.refresh_token_secret is not ready".to_string())?;
    let access_key = Arc::<[u8]>::from(access_key.as_slice());
    let refresh_key = Arc::<[u8]>::from(refresh_key.as_slice());
    Ok(Arc::new(yh_api_middlewares::jwt_auth::JwtConfig::new(
        u.get_jwt_header().to_string(),
        u.get_token_prefix().to_string(),
        access_key,
        refresh_key,
    )))
}

pub async fn create_authenticated_router(api: Arc<UserApi>) -> Result<Router, String> {
    let jwt_config = get_jwt_config().await?;
    Ok(Router::new()
        .route("/me", get(user::me))
        .route("/me/entitlements", get(user::me_entitlements))
        .route("/me/totp/status", get(totp::totp_status))
        .route("/me/totp/begin", post(totp::totp_begin))
        .route("/me/totp/confirm", post(totp::totp_confirm))
        .route("/me/totp/disable", post(totp::totp_disable))
        .route("/me/totp/regenerate", post(totp::totp_regenerate))
        .route("/{user_id}/change-password", post(user::change_password))
        .route("/{user_id}/username", put(user::change_username))
        .route("/{user_id}/profile", put(user::update_profile))
        .route("/security-question", post(user::update_security_question))
        .route("/{user_id}/delete-account", delete(user::delete_account))
        .route("/sessions", get(crate::handlers::sessions::get_sessions))
        .route(
            "/sessions/{session_id}",
            delete(crate::handlers::sessions::delete_session),
        )
        .route(
            "/sessions/batch-delete",
            post(crate::handlers::sessions::batch_delete_sessions),
        )
        .with_state(api)
        .layer(middleware::from_fn(jwt_auth_middleware))
        .layer(axum::Extension(jwt_config)))
}
pub async fn create_admin_router(api: Arc<UserApi>) -> Result<Router, String> {
    let jwt_config = get_jwt_config().await?;
    let admin_state = Arc::clone(&api);
    Ok(Router::new()
        .route(
            "/users",
            get(admin::admin_list_users).post(admin::admin_create_user),
        )
        .route(
            "/users/{user_id}",
            get(admin::admin_get_user)
                .put(admin::admin_update_user)
                .delete(admin::admin_delete_user),
        )
        .route("/users/{user_id}/role", put(admin::admin_update_user_role))
        .route(
            "/users/{user_id}/permissions",
            get(admin::admin_get_user_permissions).put(admin::admin_update_user_permissions),
        )
        .route("/roles", get(admin::admin_list_roles))
        .route(
            "/roles/{role_id}/permissions",
            put(admin::admin_update_role_permissions),
        )
        .route("/users/{user_id}/restore", post(admin::admin_restore_user))
        .route(
            "/users/{user_id}/reset-password",
            post(admin::admin_reset_password),
        )
        .route(
            "/users/{user_id}/reset-totp",
            post(totp::admin_reset_totp),
        )
        .route(
            "/blacklist",
            post(admin::admin_add_blacklist)
                .delete(admin::admin_remove_blacklist)
                .get(admin::admin_list_blacklist),
        )
        .with_state(api)
        .layer(middleware::from_fn_with_state(
            admin_state,
            require_admin_permission,
        ))
        .layer(middleware::from_fn(jwt_auth_middleware))
        .layer(axum::Extension(jwt_config)))
}
async fn require_admin_permission(
    axum::extract::State(api): axum::extract::State<Arc<UserApi>>,
    req: axum::http::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> Result<axum::response::Response, axum::http::StatusCode> {
    let context = req
        .extensions()
        .get::<RequestContext>()
        .ok_or(axum::http::StatusCode::UNAUTHORIZED)?;
    if let Some(user_info) = &context.user_info {

        let allowed = match crate::services::UserService::has_permission(
            api.db.as_ref(),
            user_info.user_id.as_ref(),
            user_info.role_id,
            "admin.access",
        )
        .await
        {
            Ok(v) => v,
            Err(e) => {
                yh_console_log::yhlog(
                    "error",
                    &format!(
                        "Admin permission check failed for user_id={}: {}",
                        user_info.user_id, e
                    ),
                );
                false
            }
        };
        if !allowed {
            yh_console_log::yhlog(
                "warn",
                &format!("Admin access denied for user_id={}", user_info.user_id),
            );
            return Err(axum::http::StatusCode::FORBIDDEN);
        }
        if let Some(status) = &user_info.status {
            let status_str = status.to_string().to_lowercase();
            if status_str == "active" {
                Ok(next.run(req).await)
            } else {
                yh_console_log::yhlog(
                    "warn",
                    &format!("Admin access denied: status {} is not active", status_str),
                );
                Err(axum::http::StatusCode::FORBIDDEN)
            }
        } else {
            yh_console_log::yhlog("warn", "Admin access denied: status missing");
            Err(axum::http::StatusCode::FORBIDDEN)
        }
    } else {
        Err(axum::http::StatusCode::UNAUTHORIZED)
    }
}
pub async fn create_public_router(api: Arc<UserApi>) -> Result<Router, String> {
    let jwt_config = get_jwt_config().await?;
    Ok(Router::new()
        .route("/register", post(auth::register))
        .route("/login", post(auth::login))
        .route("/refresh-token", post(auth::refresh_token))
        .route("/captcha", get(auth::get_captcha))
        .route("/captcha/policy", post(auth::get_captcha_policy))
        .route("/forgot-password", post(auth::forgot_password))
        .route(
            "/forgot-password/options",
            post(forgot_password::forgot_password_options),
        )
        .route(
            "/forgot-password/verify-security",
            post(forgot_password::verify_security_question_forgot),
        )
        .route(
            "/forgot-password/verify-code",
            post(forgot_password::verify_captcha_code_forgot),
        )
        .route(
            "/forgot-password/reset",
            post(forgot_password::forgot_password_reset),
        )
        .route("/send-code", post(verification::send_verification_code))
        .route("/{user_id}/verify-phone", post(verification::verify_phone))
        .route("/{user_id}/verify-email", post(verification::verify_email))
        .route(
            "/verify-security-question",
            post(verification::verify_security_question),
        )
        .route(
            "/reset-password-by-security",
            post(reset_password::reset_password_by_security),
        )
        .route("/ping", get(ping_handler))
        .route(
            "/sessions/list",
            post(crate::handlers::sessions::public_get_sessions),
        )
        .route(
            "/sessions/delete",
            post(crate::handlers::sessions::public_delete_session),
        )
        .route(
            "/sessions/delete-all",
            post(crate::handlers::sessions::public_delete_all_sessions),
        )
        .with_state(api)
        .layer(middleware::from_fn(
            yh_api_middlewares::jwt_auth::optional_jwt_auth_middleware,
        ))
        .layer(axum::Extension(jwt_config))
        .layer(middleware::from_fn(|req, next| async move {
            let mw = yh_api_middlewares::ContextMiddleware::default();
            mw.run(req, next).await
        })))
}
pub async fn create_totp_router(api: Arc<UserApi>) -> Result<Router, String> {
    let jwt_config = get_jwt_config().await?;
    Ok(Router::new()
        .route("/status", get(totp::totp_status))
        .route("/begin", post(totp::totp_begin))
        .route("/confirm", post(totp::totp_confirm))
        .route("/disable", post(totp::totp_disable))
        .route("/regenerate", post(totp::totp_regenerate))
        .with_state(api)
        .layer(middleware::from_fn(jwt_auth_middleware))
        .layer(axum::Extension(jwt_config)))
}
pub async fn create_client_password_router(api: Arc<UserApi>) -> Result<Router, String> {
    let jwt_config = get_jwt_config().await?;
    Ok(Router::new()
        .route(
            "/",
            get(client_passwords::list_client_passwords)
                .post(client_passwords::create_client_password),
        )
        .route(
            "/{id}",
            delete(client_passwords::revoke_client_password),
        )
        .with_state(api)
        .layer(middleware::from_fn(jwt_auth_middleware))
        .layer(axum::Extension(jwt_config)))
}
pub async fn create_complete_router(api: Arc<UserApi>) -> Result<Router, String> {
    Ok(Router::new()
        .nest("/me/totp", create_totp_router(Arc::clone(&api)).await?)
        .nest(
            "/me/client-passwords",
            create_client_password_router(Arc::clone(&api)).await?,
        )
        .nest("/public", create_public_router(Arc::clone(&api)).await?)
        .nest(
            "/auth",
            create_authenticated_router(Arc::clone(&api)).await?,
        )
        .nest("/admin", create_admin_router(api).await?))
}

pub async fn create_router(api: Arc<UserApi>) -> Result<Router, String> {
    create_complete_router(api).await
}
