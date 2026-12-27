use crate::auth::FtpAuthenticator;
use crate::config::FtpConfigManager;
use crate::server::YhFtpServer;
use sea_orm::DatabaseConnection;
use std::sync::Arc;
use yh_filemanager_vfs_storage_hub::VfsStorageHub;
pub async fn launch_ftp_service(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
) -> Result<Option<tokio::task::JoinHandle<()>>, Box<dyn std::error::Error>> {
    launch_ftp_service_with_config_path(
        db,
        storage_hub,
        journal_logger,
        sentinel,
        yh_config_infra::DEFAULT_CONFIG_FILE,
    )
    .await
}
pub async fn launch_ftp_service_with_config_path(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
    config_path: &str,
) -> Result<Option<tokio::task::JoinHandle<()>>, Box<dyn std::error::Error>> {
    let config_manager = FtpConfigManager::new(config_path).await?;

    if let Err(e) = config_manager.validate().await {
        yh_console_log::yhlog(
            "error",
            &format!("FTP configuration validation failed: {}", e),
        );
        return Err(e.into());
    }
    let config_snapshot = config_manager.get_current_config().await;
    let ftp_config = &config_snapshot.file_manager_ftp;

    let enabled = ftp_config.is_enabled();
    if !enabled {
        yh_console_log::yhlog("info", "FTP service is disabled in configuration");
        return Ok(None);
    }

    let s = "file_manager_ftp";
    let host = yh_config_infra::config_get_field_clone!(ftp_config.host, s, "host")?;
    let port = *yh_config_infra::config_get_field!(ftp_config.port, s, "port")?;
    let passive_host =
        yh_config_infra::config_get_field_clone!(ftp_config.passive_host, s, "passive_host")?;
    let passive_bind_host = ftp_config
        .get_passive_bind_host()
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| host.clone());

    let bind_addr = yh_config_infra::utils::socket_addr_from_ip_port(&host, port)
        .map_err(|e| format!("Invalid FTP bind address: {}", e))?;
    let passive_host_ip = yh_config_infra::utils::parse_ip_addr(&passive_host)
        .map_err(|e| format!("Invalid passive_host IP: {}", e))?;
    let passive_bind_host_ip = yh_config_infra::utils::parse_ip_addr(&passive_bind_host)
        .map_err(|e| format!("Invalid passive_bind_host IP: {}", e))?;
    let passive_ports = *yh_config_infra::config_get_field!(
        ftp_config.passive_ports_start,
        s,
        "passive_ports_start"
    )?
        ..*yh_config_infra::config_get_field!(
            ftp_config.passive_ports_end,
            s,
            "passive_ports_end"
        )?;
    let greeting = yh_config_infra::config_get_field_clone!(ftp_config.greeting, s, "greeting")?;
    let transfer_timeout_secs = *yh_config_infra::config_get_field!(
        ftp_config.transfer_timeout_secs,
        s,
        "transfer_timeout_secs"
    )?;
    let idle_timeout_secs =
        *yh_config_infra::config_get_field!(ftp_config.idle_timeout, s, "idle_timeout")?;
    let max_connections =
        *yh_config_infra::config_get_field!(ftp_config.max_connections, s, "max_connections")?;
    let authenticator = Arc::new(FtpAuthenticator::new(Arc::clone(&db), sentinel));
    let options = crate::server::FtpServerOptions {
        passive_host: passive_host_ip,
        passive_bind_host: passive_bind_host_ip,
        passive_ports,
        strict_active_ip_check: ftp_config.get_strict_active_ip_check(),
        greeting,
        transfer_timeout_secs,
        idle_timeout_secs,
        max_connections,
    };
    let server = Arc::new(YhFtpServer::new(
        db,
        storage_hub,
        journal_logger,
        authenticator,
        options,
    ));
    let addr = bind_addr.to_string();
    let handle = tokio::spawn(async move {
        if let Err(e) = server.listen(&addr).await {
            yh_console_log::yhlog("error", &format!("FTP server listener error: {}", e));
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
    if let Err(e) = launch_ftp_service(db, storage_hub, journal_logger, sentinel).await {
        yh_console_log::yhlog("error", &format!("Failed to launch FTP service: {}", e));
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
        launch_ftp_service_with_config_path(db, storage_hub, journal_logger, sentinel, config_path)
            .await
    {
        yh_console_log::yhlog("error", &format!("Failed to launch FTP service: {}", e));
    }
}
