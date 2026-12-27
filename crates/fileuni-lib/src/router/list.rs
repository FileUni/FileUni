use crate::router::{handlers, openapi};
use axum::{
    Router,
    body::Body,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, head},
};
use std::sync::Arc;
use tower::ServiceExt;
use yh_database::DbPool;

async fn forward_webdav_request(
    req: axum::http::Request<Body>,
    webdav_router: Router,
    href_prefix: Option<Arc<str>>,
) -> Response {
    if let Some(prefix) = href_prefix.as_deref()
        && req.method() == axum::http::Method::HEAD
    {
        let normalized = prefix.trim_end_matches('/');
        let req_path = req.uri().path();
        if req_path == normalized || req_path == format!("{}/", normalized) {
            return webdav_head_root_response();
        }
    }
    let original_method = req.method().clone();
    match webdav_router.oneshot(req).await {
        Ok(resp) => {
            if let Some(prefix) = href_prefix.as_deref()
                && (original_method.as_str() == "PROPFIND"
                    || original_method.as_str() == "PROPPATCH")
            {
                return yh_file_manager_serv_webdav::nextcloud::alias::rewrite_webdav_href_response(
                    resp, prefix,
                )
                .await;
            }
            resp
        }
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "WebDAV forward failed").into_response(),
    }
}

fn webdav_head_root_response() -> Response {
    let mut response = StatusCode::OK.into_response();
    let headers = response.headers_mut();
    headers.insert("DAV", axum::http::HeaderValue::from_static("1, 2"));
    headers.insert(
        "Allow",
        axum::http::HeaderValue::from_static(
            "OPTIONS, PROPFIND, PROPPATCH, GET, HEAD, PUT, DELETE, MKCOL, COPY, MOVE, LOCK, UNLOCK, REPORT",
        ),
    );
    headers.insert("MS-Author-Via", axum::http::HeaderValue::from_static("DAV"));
    response
}

pub struct RouterComponents {
    pub db_arc: Arc<DbPool>,
    pub storage_hub: Arc<yh_filemanager_vfs_storage_hub::VfsStorageHub>,
    pub journal_logger: Arc<yh_journal_log::JournalLogger>,
    pub wal_manager: Arc<yh_filemanager_vfs_storage_hub::vfs::wal::VfsWalManager>,
    pub sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
    pub config_path: String,
    pub task_manager: Arc<yh_task_registry::BackgroundTaskManager>,
}

pub async fn create_router(comp: RouterComponents) -> std::result::Result<Router, String> {
    let RouterComponents {
        db_arc,
        storage_hub,
        journal_logger,
        wal_manager,
        sentinel,
        config_path,
        task_manager,
    } = comp;
    yh_console_log::yhlog("info", "Creating router...");
    let user_center_config_manager = yh_user_center::config::get_user_center_config_manager()
        .ok_or("User center config manager not initialized")?;
    let user_api_service = yh_user_center::builder::create_user_api_with_config(
        Arc::clone(&db_arc),
        Arc::clone(&journal_logger),
        Arc::clone(&sentinel),
        user_center_config_manager,
    );
    let file_manager_service =
        yh_file_manager_serv_api::builder::create_file_manager_service_with_hub(
            Arc::clone(&db_arc),
            Arc::clone(&storage_hub),
            Arc::clone(&journal_logger),
            Arc::clone(&wal_manager),
            &config_path,
        );
    let webdav_config_manager = Arc::new(
        yh_file_manager_serv_webdav::config::WebDavConfigManager::new(&config_path)
            .await
            .map_err(|e| format!("WebDAV config initialization failed: {}", e))?,
    );
    let enable_webdav = {
        let config_arc = webdav_config_manager.get_config_arc();
        let read = config_arc.read().await;
        read.file_manager_webdav.is_enabled()
    };
    let (webdav_mount_path, webdav_router, public_webdav_router) = if enable_webdav {
        let mount_path = webdav_config_manager.get_path().await;
        let router = yh_file_manager_serv_webdav::create_webdav_router(
            Arc::clone(&db_arc),
            Arc::clone(&storage_hub),
            Arc::clone(&journal_logger),
            Arc::clone(&sentinel),
            Arc::clone(&webdav_config_manager),
        )
        .await
        .map_err(|e| format!("WebDAV initialization failed: {}", e))?;
        let public_router = yh_file_manager_serv_webdav::create_public_webdav_router(
            Arc::clone(&db_arc),
            Arc::clone(&storage_hub),
            Arc::clone(&journal_logger),
            Arc::clone(&sentinel),
            webdav_config_manager,
        )
        .await
        .map_err(|e| format!("Public WebDAV initialization failed: {}", e))?;
        (Some(mount_path), router, public_router)
    } else {
        (None, Router::new(), Router::new())
    };
    let file_manager_config_manager = Arc::new(
        yh_file_manager_serv_api::config::FileManagerConfigManager::new(&config_path)
            .await
            .map_err(|e| format!("File manager config initialization failed: {}", e))?,
    );
    let nc_compat_router = Router::new()
        .merge(yh_user_center::nextcloud::create_router(Arc::clone(
            &db_arc,
        )))
        .merge(yh_file_manager_serv_api::nextcloud::create_router(
            Arc::clone(&file_manager_service),
        ))
        .merge(yh_file_manager_serv_webdav::nextcloud::create_nextcloud_router());
    let jwt_config = {
        let config = yh_user_center::services::get_user_center_config()
            .ok_or("User center config should be available")?;
        let read_guard = config.read().await;
        let user_config = &read_guard.user_center;
        let jwt_header = user_config.get_jwt_header();
        let access_key = yh_user_center::config::get_access_key()
            .await
            .ok_or("user_center.access_secret should be configured")?;
        let refresh_key = yh_user_center::config::get_refresh_key()
            .await
            .ok_or("user_center.refresh_secret should be configured")?;
        let access_key = Arc::<[u8]>::from(access_key);
        let refresh_key = Arc::<[u8]>::from(refresh_key);
        let token_prefix = user_config.get_token_prefix();
        Arc::new(yh_api_middlewares::jwt_auth::JwtConfig::new(
            jwt_header,
            token_prefix,
            access_key,
            refresh_key,
        ))
    };
    let status_checker: Arc<dyn yh_api_middlewares::jwt_auth::UserStatusChecker + Send + Sync> =
        Arc::new(yh_user_center::services::AppUserStatusChecker {
            db: Arc::clone(&db_arc),
        });
    yh_externalize_net::init_db(&db_arc)
        .await
        .map_err(|e| format!("Failed to initialize externalize-net tables: {}", e))?;
    let externalize_net_router = yh_externalize_net::router::create_admin_router(
        Arc::clone(&db_arc),
        Arc::clone(&journal_logger),
    )
    .await
    .map_err(|e| format!("Failed to initialize externalize-net router: {}", e))?;
    yh_extension_manager_v2::init_db(&db_arc)
        .await
        .map_err(|e| format!("Failed to initialize plugin system v2 tables: {}", e))?;
    let plugin_admin_router = yh_extension_manager_v2::router::create_router(Arc::clone(&db_arc));
    let plugin_host_router =
        yh_extension_manager_v2::router::create_host_router(Arc::clone(&db_arc));
    let plugin_public_router =
        yh_extension_manager_v2::public::create_public_router(Arc::clone(&db_arc));
    let zerotier_admin_enabled = yh_zerotier_embedded::get_zerotier_embedded_config_manager()
        .map(|manager| manager.get_config_arc())
        .map(|config_arc| async move {
            let read = config_arc.read().await;
            read.zerotier_embedded.is_admin_api_enabled()
        })
        .ok_or("ZeroTier embedded config manager not initialized")?
        .await;

    let mut api_router = Router::new()

        .nest(
            "/users",
            yh_user_center::router::create_complete_router(user_api_service)
                .await
                .map_err(|e| format!("User center router initialization failed: {}", e))?,
        )

        .merge(yh_internal_notify::get_notify_router(Arc::clone(&db_arc)))

        .route("/ping", get(handlers::ping))
        .route("/showip", get(handlers::showip))
        .route("/client-id", get(handlers::get_client_id))
        .route("/cache", get(handlers::cache_status))
        .route("/system/version", get(handlers::get_public_version))
        .route("/system/os-info", get(handlers::get_system_os_info))

        .route(
            "/system/backend-capabilities-handshake",
            axum::routing::get(yh_config_aggregator::capabilities::get_capabilities),
        )
        .nest(
            "/admin/about",
            Router::new()
                .route("/latest-release", get(handlers::admin_check_latest_release))
                .layer(axum::middleware::from_fn(
                    yh_api_middlewares::jwt_auth::jwt_auth_middleware,
                )),
        )

        .route("/openapi.json", get(openapi::openapi_json_handler))

        .nest(
            "/admin/system",
            yh_config_aggregator::admin::router::create_router()
                .route(
                    "/backup/export",
                    axum::routing::post(yh_system_backup::handlers::export_backup),
                )
                .route(
                    "/backup/run-local",
                    axum::routing::post(yh_system_backup::handlers::run_local_backup),
                )
                .route(
                    "/backup/import",
                    axum::routing::post(yh_system_backup::handlers::import_backup),
                )
                .route(
                    "/tasks/query",
                    axum::routing::post(handlers::admin_query_tasks),
                )
                .route(
                    "/tasks/cancel/{id}",
                    axum::routing::post(handlers::admin_cancel_task),
                )
                .route(
                    "/tasks/scheduled",
                    axum::routing::get(handlers::admin_get_scheduled_jobs),
                )


                .layer(axum::middleware::from_fn(
                    yh_api_middlewares::jwt_auth::admin_permission_middleware,
                ))
                .layer(axum::middleware::from_fn(
                    yh_api_middlewares::jwt_auth::jwt_auth_middleware,
                )),
        )
        .nest(
            "/admin/journal",
            yh_journal_log::handlers::create_admin_router(Arc::clone(&journal_logger))
                .layer(axum::middleware::from_fn(
                    yh_api_middlewares::jwt_auth::admin_permission_middleware,
                ))
                .layer(axum::middleware::from_fn(
                    yh_api_middlewares::jwt_auth::jwt_auth_middleware,
                )),
        )
        .nest("/admin/externalize-net", externalize_net_router)
        .nest("/admin/plugins", plugin_admin_router)
        .nest("/plugin-host", plugin_host_router);
    if zerotier_admin_enabled {
        api_router = api_router.nest(
            "/admin/zerotier-embedded",
            yh_zerotier_embedded::admin::router::create_router()
                .layer(axum::middleware::from_fn(
                    yh_api_middlewares::jwt_auth::admin_permission_middleware,
                ))
                .layer(axum::middleware::from_fn(
                    yh_api_middlewares::jwt_auth::jwt_auth_middleware,
                )),
        );
    }

    api_router = api_router.nest(
        "/file",
        yh_file_manager_serv_api::router::create_router(
            file_manager_service,
            file_manager_config_manager,
        )
        .await,
    );

    let plugin_router = Router::new()
        .merge(plugin_public_router)
        .layer(axum::middleware::from_fn(
            yh_api_middlewares::jwt_auth::optional_jwt_auth_middleware,
        ));
    api_router = api_router.nest("/plugins", plugin_router);

    let mut router = Router::new()
        .merge(nc_compat_router)
        .nest("/api/v1", api_router);
    if let Some(mount_path) = webdav_mount_path.as_deref() {
        let mount_path = mount_path.trim_end_matches('/');
        let mount_slash = format!("{}/", mount_path);
        let mount_wildcard = format!("{}/{{*path}}", mount_path);
        let href_prefix: Arc<str> = Arc::from(mount_path);
        let webdav_router_for_mount = webdav_router.clone();
        let href_prefix_for_mount = Arc::clone(&href_prefix);
        let webdav_router_for_slash = webdav_router.clone();
        let href_prefix_for_slash = Arc::clone(&href_prefix);
        router = router.route(mount_path, head(|| async { webdav_head_root_response() }));
        router = router.route(
            mount_path,
            axum::routing::any(move |req: axum::http::Request<Body>| {
                let webdav_router = webdav_router_for_mount.clone();
                let href_prefix = Arc::clone(&href_prefix_for_mount);
                async move { forward_webdav_request(req, webdav_router, Some(href_prefix)).await }
            }),
        );
        router = router.route(&mount_slash, head(|| async { webdav_head_root_response() }));
        router = router.route(
            &mount_slash,
            axum::routing::any(move |req: axum::http::Request<Body>| {
                let webdav_router = webdav_router_for_slash.clone();
                let href_prefix = Arc::clone(&href_prefix_for_slash);
                async move { forward_webdav_request(req, webdav_router, Some(href_prefix)).await }
            }),
        );
        let webdav_router_for_wildcard = webdav_router.clone();
        let href_prefix_for_wildcard = Arc::clone(&href_prefix);
        router = router.route(
            &mount_wildcard,
            axum::routing::any(move |req: axum::http::Request<Body>| {
                let webdav_router = webdav_router_for_wildcard.clone();
                let href_prefix = Arc::clone(&href_prefix_for_wildcard);
                async move { forward_webdav_request(req, webdav_router, Some(href_prefix)).await }
            }),
        );

        router = crate::router::nextcloud::mount_nextcloud_webdav_aliases(
            router,
            webdav_router,
            public_webdav_router,
        );
    }
    let router = router
        .fallback(handlers::static_handler)
        .layer(axum::middleware::from_fn(|req, next| async move {
            let mw = yh_api_middlewares::ContextMiddleware::default();
            mw.run(req, next).await
        }))
        .layer(axum::Extension(db_arc))
        .layer(axum::Extension(jwt_config))
        .layer(axum::Extension(status_checker))
        .layer(axum::Extension(task_manager))
        .layer(axum::extract::DefaultBodyLimit::max(16 * 1024 * 1024));
    yh_console_log::yhlog("info", "Axum router configuration completed");
    Ok(router)
}
