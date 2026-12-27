use crate::auth::VfsS3Auth;
use crate::config::{S3Config as ConfigS3Config, get_s3_config_manager, init_s3_config};
use crate::vfs_s3::VfsS3Service;
use s3s::service::S3ServiceBuilder;
use sea_orm::DatabaseConnection;
use std::sync::Arc;
use yh_filemanager_vfs_storage_hub::VfsStorageHub;
pub async fn launch_s3_service(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
) -> Result<Option<tokio::task::JoinHandle<()>>, Box<dyn std::error::Error>> {
    launch_s3_service_with_config_path(
        db,
        storage_hub,
        journal_logger,
        sentinel,
        yh_config_infra::DEFAULT_CONFIG_FILE,
    )
    .await
}
pub async fn launch_s3_service_with_config_path(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
    config_path: &str,
) -> Result<Option<tokio::task::JoinHandle<()>>, Box<dyn std::error::Error>> {
    init_s3_config(config_path).await?;
    let config_manager = get_s3_config_manager().ok_or("S3 config manager is not initialized")?;
    if let Err(e) = config_manager.validate().await {
        yh_console_log::yhlog(
            "error",
            &format!("S3 configuration validation failed: {}", e),
        );
        return Err(e.into());
    }
    let current_config = config_manager.get_current_config().await;
    let s3_config: &ConfigS3Config = &current_config.file_manager_s3;
    if !s3_config.is_enabled() {
        yh_console_log::yhlog("info", "S3 service is disabled in configuration");
        return Ok(None);
    }
    let s = "file_manager_s3";
    let port = *yh_config_infra::config_get_field!(s3_config.port, s, "port")?;
    let host = yh_config_infra::config_get_field_clone!(s3_config.host, s, "host")?;
    let bind_addr = yh_config_infra::utils::socket_addr_from_ip_port(&host, port)
        .map_err(|e| format!("Invalid S3 bind address: {}", e))?;
    yh_console_log::yhlog("info", &format!("Starting S3 server on {}...", bind_addr));

    let vfs_s3 = VfsS3Service::new(Arc::clone(&db), storage_hub, journal_logger, sentinel);
    let vfs_auth = VfsS3Auth::new(db);
    let mut builder = S3ServiceBuilder::new(vfs_s3);
    builder.set_auth(vfs_auth);
    let s3_service = builder.build().into_shared();
    let handle = tokio::spawn(async move {
        let listener = match tokio::net::TcpListener::bind(bind_addr).await {
            Ok(l) => l,
            Err(e) => {
                yh_console_log::yhlog(
                    "error",
                    &format!("S3 server failed to bind {}: {}", bind_addr, e),
                );
                return;
            }
        };
        yh_console_log::yhlog("info", &format!("S3 server listening on {}", bind_addr));
        use hyper::server::conn::http1;
        use hyper_util::rt::TokioIo;
        loop {
            let (stream, _) = match listener.accept().await {
                Ok(s) => s,
                Err(_) => continue,
            };
            let io = TokioIo::new(stream);
            let s3_service_clone = std::clone::Clone::clone(&s3_service);

            tokio::task::spawn(async move {
                if let Err(e) = http1::Builder::new()
                    .serve_connection(io, s3_service_clone)
                    .await
                {
                    yh_console_log::yhlog("error", &format!("S3 connection error: {}", e));
                }
            });
        }
    });
    Ok(Some(handle))
}

pub async fn launch(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
) {
    if let Err(e) = launch_s3_service(db, storage_hub, journal_logger, sentinel).await {
        yh_console_log::yhlog("error", &format!("Failed to launch S3 service: {}", e));
    }
}
pub async fn launch_with_config_path(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
    config_path: &str,
) {
    if let Err(e) =
        launch_s3_service_with_config_path(db, storage_hub, journal_logger, sentinel, config_path)
            .await
    {
        yh_console_log::yhlog("error", &format!("Failed to launch S3 service: {}", e));
    }
}
