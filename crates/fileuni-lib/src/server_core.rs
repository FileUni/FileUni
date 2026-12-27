use crate::Result;
use crate::YhCoreError;
use crate::init;
use crate::router;
use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tower_http::cors::CorsLayer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerStatus {

    Stopped,

    Starting,

    Running,

    Stopping,
}

type StartupResult = std::result::Result<(), String>;


pub struct ServerHandle {

    pub config_path: Arc<str>,

    status: Arc<tokio::sync::RwLock<ServerStatus>>,

    shutdown_tx: Arc<tokio::sync::watch::Sender<bool>>,

    startup_tx: Arc<tokio::sync::Mutex<Option<tokio::sync::oneshot::Sender<StartupResult>>>>,
}
impl ServerHandle {

    pub fn new(config_path: Arc<str>) -> Self {
        let (shutdown_tx, _) = tokio::sync::watch::channel(false);
        Self {
            config_path,
            status: Arc::new(tokio::sync::RwLock::new(ServerStatus::Stopped)),
            shutdown_tx: Arc::new(shutdown_tx),
            startup_tx: Arc::new(tokio::sync::Mutex::new(None)),
        }
    }

    pub async fn status(&self) -> ServerStatus {
        *self.status.read().await
    }

    pub async fn is_running(&self) -> bool {
        self.status().await == ServerStatus::Running
    }

    pub async fn stop(&self) {
        yh_console_log::yhlog("info", "Sending shutdown signal...");
        let _ = self.shutdown_tx.send(true);
    }

    pub async fn set_startup_notifier(&self, sender: tokio::sync::oneshot::Sender<StartupResult>) {
        *self.startup_tx.lock().await = Some(sender);
    }

    pub async fn notify_startup(&self, result: StartupResult) {
        if let Some(tx) = self.startup_tx.lock().await.take() {
            let _ = tx.send(result);
        }
    }
}


pub struct ServerCore {

    handle: Arc<ServerHandle>,
}
impl ServerCore {

    pub fn new(config_path: &str) -> Self {

        if let Err(err) = yh_rust_crypto::install_default_provider() {
            yh_console_log::yhlog(
                "warn",
                &format!("Failed to install rustls crypto provider: {}", err),
            );
        }
        let config_path: Arc<str> = Arc::from(config_path);
        let handle = Arc::new(ServerHandle::new(config_path));
        Self { handle }
    }

    pub fn handle(&self) -> Arc<ServerHandle> {
        Arc::clone(&self.handle)
    }

    pub async fn start(&self) -> std::result::Result<(), String> {

        *self.handle.status.write().await = ServerStatus::Starting;
        #[cfg(debug_assertions)]
        {
            router::openapi::maybe_sync_openapi_to_frontend_for_dev().await;
        }

        let result = self.run_normal_server().await;

        if let Err(ref e) = result {
            self.handle.notify_startup(Err(e.to_string())).await;
        }
        result
    }

    async fn run_normal_server(&self) -> std::result::Result<(), String> {
        let config_path_str = self.handle.config_path.as_ref();

        yh_console_log::init("info");
        yh_config_aggregator::admin::handler::set_config_metadata_provider(
            yh_config_aggregator::get_all_config_metadata,
        );
        yh_config_aggregator::init_config_save_manager(config_path_str)
            .map_err(|e| format!("Config reload manager initialization failed: {}", e))?;

        if let Err(e) = yh_config_aggregator::init_all_modules(config_path_str).await {
            return Err(format!(
                "Configuration load failed for [{}]: {}",
                config_path_str, e
            ));
        }
        if let Err(e) = yh_captcha_code::config::update_captcha_code_cached_key().await {
            return Err(format!(
                "Captcha key initialization failed for [{}]: {}",
                config_path_str, e
            ));
        }


        init::register_backup_entities().await?;
        let config_manager = yh_config_aggregator::get_core_config_manager()
            .ok_or_else(|| "Core config manager should be initialized".to_string())?;
        let (main_server_ip, main_server_port) = init::get_server_config(&config_manager)
            .await
            .map_err(|e| e.to_string())?;

        let (db_arc, _initial_admin_creds) = init::init_database(
            config_path_str,
            init::AdminInitializationMode::AutoCreateDefaultAdmin,
        )
        .await
        .map_err(|e| e.to_string())?;
        yh_extension_manager_v2::manager::init_plugin_runtime_manager(
            config_path_str,
            Arc::clone(&db_arc),
        )
        .await
        .map_err(|e| format!("Plugin system v2 runtime initialization failed: {}", e))?;

        let kv_config_manager =
            yh_fast_kv_storage_hub::api::FastKvConfigManager::new(config_path_str)
                .await
                .map_err(|e| e.to_string());

        let kv_config_manager = match kv_config_manager {
            Ok(m) => m,
            Err(e) => {
                let err_msg = format!("KV Config Error: {}", e);
                yh_console_log::yhlog("error", &err_msg);
                return Err(err_msg);
            }
        };
        let cache_init_res = yh_fast_kv_storage_hub::api::CacheManager::init_with_manager(
            &kv_config_manager,
            Some(Arc::clone(&db_arc)),
        )
        .await
        .map_err(|e| e.to_string());
        if let Err(e) = cache_init_res {
            let err_msg = format!("KV Storage initialization failed: {}", e);
            yh_console_log::yhlog("error", &err_msg);
            return Err(err_msg);
        }

        yh_console_log::yhlog("info", "Creating task manager...");
        let task_manager = Arc::new(
            yh_task_registry::BackgroundTaskManager::new(Arc::clone(&db_arc))
                .await
                .map_err(|e| e.to_string())?,
        );
        yh_task_registry::background_task_manager::set_global_task_manager(Arc::clone(
            &task_manager,
        ));
        yh_console_log::yhlog("info", "Task manager created successfully");
        yh_console_log::yhlog("info", "Creating WAL manager...");
        let wal_manager = Arc::new(
            yh_filemanager_vfs_storage_hub::vfs::wal::VfsWalManager::new(Arc::clone(&db_arc)),
        );
        wal_manager.init_tables().await.map_err(|e| e.to_string())?;
        yh_console_log::yhlog("info", "WAL manager created successfully");
        yh_console_log::yhlog("info", "Initializing VFS Hub config manager...");
        if let Err(e) = yh_filemanager_vfs_storage_hub::init_vfs_hub_config_manager(config_path_str)
            .await
            .map_err(|e| e.to_string())
        {
            let err_msg = e;
            yh_console_log::yhlog("error", &format!("VFS Config Error: {}", err_msg));
            return Err(err_msg);
        }
        yh_console_log::yhlog("info", "Getting VFS Hub config...");
        let hub_config = yh_filemanager_vfs_storage_hub::get_vfs_hub_config().await;
        yh_console_log::yhlog("info", "VFS Hub config retrieved successfully");

        let temp_manager = yh_filemanager_vfs_storage_hub::utils::VfsTempFileManager::from_config(
            hub_config.get_temp_file(),
        );
        yh_filemanager_vfs_storage_hub::init_global_temp_manager(temp_manager).await;
        yh_console_log::yhlog("info", "Global temporary file manager initialized");
        let enable_ftp =
            if let Some(manager) = yh_file_manager_serv_ftp::config::get_ftp_config_manager() {
                manager
                    .get_current_config()
                    .await
                    .file_manager_ftp
                    .is_enabled()
            } else {
                return Err("FTP config manager not initialized".to_string());
            };
        let enable_sftp =
            if let Some(manager) = yh_file_manager_serv_sftp::config::get_sftp_config_manager() {
                let config_arc = manager.get_config_arc();
                let read = config_arc.read().await;
                read.file_manager_sftp.is_enabled()
            } else {
                return Err("SFTP config manager not initialized".to_string());
            };
        let enable_s3 =
            if let Some(manager) = yh_file_manager_serv_s3::config::get_s3_config_manager() {
                manager
                    .get_current_config()
                    .await
                    .file_manager_s3
                    .is_enabled()
            } else {
                return Err("S3 config manager not initialized".to_string());
            };
        yh_console_log::yhlog("info", "Initializing external process manager...");
        let max_concurrency = hub_config
            .get_file_compress()
            .get_effective_process_manager_max_concurrency();
        yh_external_process_manager::init_global_manager(
            yh_external_process_manager::ProcessManagerConfig { max_concurrency },
        );
        yh_console_log::yhlog("info", "External process manager initialized");
        yh_console_log::yhlog("info", "Creating VFS Storage Hub instance...");
        let storage_hub_init_res =
            yh_filemanager_vfs_storage_hub::VfsStorageHub::new(hub_config, Arc::clone(&db_arc))
                .await
                .map_err(|e| e.to_string());

        let mut storage_hub_inner = match storage_hub_init_res {
            Ok(hub) => hub,
            Err(err_msg) => {
                yh_console_log::yhlog("error", &format!("Storage Hub Init Failed: {}", err_msg));
                return Err(err_msg);
            }
        };
        storage_hub_inner.set_task_handler(Arc::clone(&task_manager)
            as Arc<dyn yh_filemanager_vfs_storage_hub::vfs::task::VfsTaskHandler>);
        storage_hub_inner.set_wal_manager(Arc::clone(&wal_manager));
        let storage_hub = Arc::new(storage_hub_inner);
        yh_filemanager_vfs_storage_hub::vfs::hub::VfsStorageHub::set_global_instance(Arc::clone(
            &storage_hub,
        ));
        yh_console_log::yhlog(
            "info",
            "VFS Storage Hub instance created and wrapped in Arc",
        );
        yh_console_log::yhlog("info", "Creating journal logger...");
        let journal_config = yh_journal_log::config::get_config().await;
        let batch_size = journal_config.get_batch_size();
        let flush_interval = journal_config.get_flush_interval_ms();
        let queue_capacity_multiplier = journal_config.get_queue_capacity_multiplier();
        let journal_logger = Arc::new(yh_journal_log::JournalLogger::with_perf_config_ext(
            Arc::clone(&db_arc),
            batch_size,
            flush_interval,
            queue_capacity_multiplier,
        ));
        yh_journal_log::set_global_logger(Arc::clone(&journal_logger));
        yh_filemanager_vfs_storage_hub::set_global_cache_journal_recorder(Arc::clone(
            &journal_logger,
        )
            as Arc<dyn yh_filemanager_vfs_storage_hub::vfs::VfsJournalRecorder>);
        yh_console_log::yhlog("info", "Journal logger created successfully");
        let sentinel = Arc::new(yh_safeaccess_guard::SafeAccessGuardService::new(
            Arc::clone(&journal_logger),
        ));
        yh_safeaccess_guard::set_global_service(Arc::clone(&sentinel));
        task_manager
            .init_tables()
            .await
            .map_err(|e| e.to_string())?;
        journal_logger
            .init_tables()
            .await
            .map_err(|e| e.to_string())?;
        let wal_manager_bg = Arc::clone(&wal_manager);
        let storage_hub_bg = Arc::clone(&storage_hub);
        let task_manager_bg = Arc::clone(&task_manager);
        Self::spawn_managed_task(
            "wal_recovery",
            Some(Duration::from_secs(24 * 3600)),
            async move {
                yh_console_log::yhlog("info", "Starting background WAL recovery...");
                let recovery_future = wal_manager_bg.recover_all(storage_hub_bg);
                match tokio::time::timeout(Duration::from_secs(43200), recovery_future).await {
                    Ok(Ok(result)) => {
                        yh_console_log::yhlog(
                            "info",
                            &format!(
                                "WAL recovery completed: {} operations recovered, {} failed",
                                result.recovered, result.failed
                            ),
                        );
                    }
                    Ok(Err(e)) => {
                        yh_console_log::yhlog("error", &format!("WAL recovery task failed: {}", e));
                    }
                    Err(_) => {
                        yh_console_log::yhlog(
                            "error",
                            "WAL recovery task timed out after 12 hours",
                        );
                    }
                }
                let _ = task_manager_bg.handle_interrupted_tasks().await;
            },
        );
        task_manager
            .init_scheduled_jobs()
            .await
            .map_err(|e| e.to_string())?;
        if yh_config_infra::utils::current_hardware_profile() == "low_memory" {
            yh_console_log::yhlog(
                "info",
                "Skipping captcha pool pre-warm for low-memory profile",
            );
        } else {
            yh_console_log::yhlog("info", "Pre-warming captcha pool at startup...");
            yh_captcha_code::CaptchaService::prewarm_pool().await;
            yh_console_log::yhlog("info", "Captcha pool pre-warm completed");
        }
        if enable_ftp {
            let db_ftp = Arc::clone(&db_arc);
            let hub_ftp = Arc::clone(&storage_hub);
            let journal_ftp = Arc::clone(&journal_logger);
            let sentinel_ftp = Arc::clone(&sentinel);
            let ftp_config_path = config_path_str.to_string();
            Self::spawn_managed_task("ftp_service", None, async move {
                yh_file_manager_serv_ftp::launcher::launch_with_config_path(
                    db_ftp,
                    hub_ftp,
                    journal_ftp,
                    sentinel_ftp,
                    &ftp_config_path,
                )
                .await;
            });
        }
        if enable_sftp {
            let db_sftp = Arc::clone(&db_arc);
            let hub_sftp = Arc::clone(&storage_hub);
            let journal_sftp = Arc::clone(&journal_logger);
            let sentinel_sftp = Arc::clone(&sentinel);
            let sftp_config_path = config_path_str.to_string();
            Self::spawn_managed_task("sftp_service", None, async move {
                yh_file_manager_serv_sftp::launcher::launch(
                    db_sftp,
                    hub_sftp,
                    journal_sftp,
                    sentinel_sftp,
                    sftp_config_path,
                )
                .await;
            });
        }
        if enable_s3 {
            let db_s3 = Arc::clone(&db_arc);
            let hub_s3 = Arc::clone(&storage_hub);
            let journal_s3 = Arc::clone(&journal_logger);
            let sentinel_s3 = Arc::clone(&sentinel);
            let s3_config_path = config_path_str.to_string();
            Self::spawn_managed_task("s3_service", None, async move {
                yh_file_manager_serv_s3::launcher::launch_with_config_path(
                    db_s3,
                    hub_s3,
                    journal_s3,
                    sentinel_s3,
                    &s3_config_path,
                )
                .await;
            });
        }
        yh_zerotier_embedded::bootstrap::start(config_path_str).await?;
        let addr =
            yh_config_infra::utils::socket_addr_from_ip_port(&main_server_ip, main_server_port)
                .map_err(|e| format!("Invalid server address: {}", e))?;
        let server_address = addr.to_string();
        yh_console_log::yhlog(
            "info",
            &format!("Starting main server on http://{}", server_address),
        );
        let app_res = router::create_router(router::RouterComponents {
            db_arc,
            storage_hub,
            journal_logger,
            wal_manager,
            sentinel,
            config_path: config_path_str.to_string(),
            task_manager,
        })
        .await
        .map_err(|e| e.to_string());
        let app = match app_res {
            Ok(app) => app,
            Err(err_msg) => {
                yh_console_log::yhlog(
                    "error",
                    &format!(
                        "Router creation failed: critical configuration or dependency error: {}",
                        err_msg
                    ),
                );
                return Err(err_msg);
            }
        };
        let ftp_port = if let Some(mgr) = yh_file_manager_serv_ftp::config::get_ftp_config_manager()
        {
            let cfg = mgr.get_current_config().await;
            if cfg.file_manager_ftp.is_enabled() {
                Some(cfg.file_manager_ftp.get_port())
            } else {
                None
            }
        } else {
            None
        };
        let sftp_port =
            if let Some(mgr) = yh_file_manager_serv_sftp::config::get_sftp_config_manager() {
                let cfg = mgr.get_config_arc();
                let read = cfg.read().await;
                if read.file_manager_sftp.is_enabled() {
                    Some(read.file_manager_sftp.get_port())
                } else {
                    None
                }
            } else {
                None
            };
        let s3_port = if let Some(mgr) = yh_file_manager_serv_s3::config::get_s3_config_manager() {
            let cfg = mgr.get_current_config().await;
            if cfg.file_manager_s3.is_enabled() {
                Some(cfg.file_manager_s3.get_port())
            } else {
                None
            }
        } else {
            None
        };
        let s3_display = if let Some(p) = s3_port {
            format!("http://{} (based on config)", SocketAddr::new(addr.ip(), p))
        } else {
            "disabled".to_string()
        };
        let ftp_display = if let Some(p) = ftp_port {
            format!("{} (based on config)", p)
        } else {
            "disabled".to_string()
        };
        let sftp_display = if let Some(p) = sftp_port {
            format!("{} (based on config)", p)
        } else {
            "disabled".to_string()
        };
        let webdav_display =
            if let Some(mgr) = yh_file_manager_serv_webdav::config::get_webdav_config_manager() {
                let cfg = mgr.get_config_arc();
                let read = cfg.read().await;
                if read.file_manager_webdav.is_enabled() {
                    let mount_path = read.file_manager_webdav.get_path().trim_end_matches('/');
                    Some(format!("http://{}{}{}", server_address, mount_path, "/"))
                } else {
                    None
                }
            } else {
                None
            };
        let webdav_display = webdav_display.unwrap_or_else(|| "disabled".to_string());
        println!(
            "\n╔════════════════════════════════════════════════════════════╗\n║                   Server Started Successfully              ║\n╠════════════════════════════════════════════════════════════╣\n║ WebUI: http://{}/ \n║ HTTP API: http://{} \n║ API Json: http://{}/api/v1/openapi.json\n║ WebDAV: {}\n║ S3 Service: {}\n║ FTP Service: {}\n║ SFTP Service: {}\n╚════════════════════════════════════════════════════════════╝",
            server_address,
            server_address,
            server_address,
            webdav_display,
            s3_display,
            ftp_display,
            sftp_display
        );
        let cors = Self::build_cors_layer().await.map_err(|e| e.to_string())?;
        let webdav_mount_path = Arc::new(Self::webdav_mount_path().await);
        let app = app.layer(cors).layer(axum::middleware::from_fn(
            move |req: axum::http::Request<axum::body::Body>, next: axum::middleware::Next| {
                let webdav_mount_path = Arc::clone(&webdav_mount_path);
                async move {
                    let path = req.uri().path();
                    let is_webdav_options = req.method() == axum::http::Method::OPTIONS
                        && (webdav_mount_path
                            .as_deref()
                            .is_some_and(|mount| path == mount || path == format!("{}/", mount))
                            || crate::router::nextcloud::is_nextcloud_webdav_alias_path(path));

                    if is_webdav_options {
                        return crate::router::nextcloud::nextcloud_dav_options_response();
                    }

                    next.run(req).await
                }
            },
        ));
        let listener = tokio::net::TcpListener::bind(&addr)
            .await
            .map_err(|e| format!("Failed to bind to {}: {}", addr, e))?;

        self.handle.notify_startup(Ok(())).await;

        *self.handle.status.write().await = ServerStatus::Running;
        let main_server = axum::serve(listener, app);
        tokio::select! {
            result = main_server => {
                if let Err(e) = result {
                    yh_console_log::yhlog("error", &format!("Main server failed: {}", e));
                }
            }
            _ = tokio::signal::ctrl_c() => {
                yh_console_log::yhlog("info", "Received Ctrl+C, shutting down...");
            }
        }
        yh_console_log::yhlog("info", "Server stopped");
        Ok(())
    }

    fn spawn_managed_task<F>(task_name: &'static str, timeout: Option<Duration>, task: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        tokio::spawn(async move {
            if let Some(limit) = timeout {
                if tokio::time::timeout(limit, task).await.is_err() {
                    yh_console_log::yhlog(
                        "error",
                        &format!("Managed task '{}' timed out after {:?}", task_name, limit),
                    );
                }
            } else {
                task.await;
            }
        });
    }

    async fn build_cors_layer() -> Result<CorsLayer> {
        if let Some(cfg) = yh_api_middlewares::get_middleware_config() {
            let read = cfg.read().await;
            return Ok(yh_api_middlewares::CorsMiddleware::get_layer(
                &read.middleware.cors,
            ));
        }
        Err(YhCoreError::Server(
            "Middleware config not initialized".into(),
        ))
    }

    async fn webdav_mount_path() -> Option<String> {
        let manager = yh_file_manager_serv_webdav::get_webdav_config_manager()?;
        let config_arc = manager.get_config_arc();
        let read = config_arc.read().await;
        if !read.file_manager_webdav.is_enabled() {
            return None;
        }
        Some(
            read.file_manager_webdav
                .get_path()
                .trim_end_matches('/')
                .to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_server_status_variants() {

        assert_eq!(ServerStatus::Stopped, ServerStatus::Stopped);
        assert_eq!(ServerStatus::Starting, ServerStatus::Starting);
        assert_eq!(ServerStatus::Running, ServerStatus::Running);
        assert_eq!(ServerStatus::Stopping, ServerStatus::Stopping);


        assert_ne!(ServerStatus::Stopped, ServerStatus::Running);
        assert_ne!(ServerStatus::Starting, ServerStatus::Stopping);
    }

    #[test]
    fn test_server_status_clone_copy() {
        let status = ServerStatus::Running;
        let cloned = status;
        let copied = status;
        assert_eq!(cloned, copied);
    }

    #[tokio::test]
    async fn test_server_handle_creation() {
        let handle = ServerHandle::new(Arc::<str>::from("/test/config.toml"));

        assert_eq!(handle.config_path.as_ref(), "/test/config.toml");
        assert_eq!(handle.status().await, ServerStatus::Stopped);
    }

    #[tokio::test]
    async fn test_server_handle_is_running() {
        let handle = ServerHandle::new(Arc::<str>::from("/test/config.toml"));


        assert!(!handle.is_running().await);


        *handle.status.write().await = ServerStatus::Running;


        assert!(handle.is_running().await);
    }

    #[tokio::test]
    async fn test_server_handle_stop() {
        let handle = ServerHandle::new(Arc::<str>::from("/test/config.toml"));


        handle.stop().await;

    }

    #[tokio::test]
    async fn test_server_handle_startup_notifier() {
        let handle = ServerHandle::new(Arc::<str>::from("/test/config.toml"));


        let (tx, _rx) = tokio::sync::oneshot::channel();
        handle.set_startup_notifier(tx).await;


        handle.notify_startup(Ok(())).await;


        handle.notify_startup(Ok(())).await;
    }

    #[tokio::test]
    async fn test_server_handle_notify_startup_error() {
        let handle = ServerHandle::new(Arc::<str>::from("/test/config.toml"));


        let (tx, _rx) = tokio::sync::oneshot::channel();
        handle.set_startup_notifier(tx).await;


        handle.notify_startup(Err("Test error".to_string())).await;
    }

    #[tokio::test]
    async fn test_server_handle_status_update() {
        let handle = ServerHandle::new(Arc::<str>::from("/test/config.toml"));


        assert_eq!(handle.status().await, ServerStatus::Stopped);


        *handle.status.write().await = ServerStatus::Starting;
        assert_eq!(handle.status().await, ServerStatus::Starting);


        *handle.status.write().await = ServerStatus::Running;
        assert_eq!(handle.status().await, ServerStatus::Running);


        *handle.status.write().await = ServerStatus::Stopping;
        assert_eq!(handle.status().await, ServerStatus::Stopping);
    }

    #[test]
    fn test_server_core_new() {
        let config_path = "/test/config.toml";
        let core = ServerCore::new(config_path);


        let handle = core.handle();
        assert_eq!(handle.config_path.as_ref(), "/test/config.toml");
    }

    #[test]
    fn test_server_core_handle() {
        let core = ServerCore::new("/test/config.toml");
        let handle1 = core.handle();
        let handle2 = core.handle();


        assert_eq!(handle1.config_path, handle2.config_path);
    }
}
