use crate::services::integration::wopi::WopiService;
use std::sync::Arc;
use yh_database::DbPool;
use yh_filemanager_vfs_storage_hub::VfsStorageHub;

pub async fn create_file_manager_service(
    db: Arc<DbPool>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    wal_manager: Arc<yh_filemanager_vfs_storage_hub::vfs::wal::VfsWalManager>,
) -> Result<Arc<crate::services::FileManagerService>, Box<dyn std::error::Error>> {
    create_file_manager_service_with_path(
        db,
        journal_logger,
        wal_manager,
        yh_config_infra::DEFAULT_CONFIG_FILE,
    )
    .await
}

pub async fn create_file_manager_service_with_path(
    db: Arc<DbPool>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    wal_manager: Arc<yh_filemanager_vfs_storage_hub::vfs::wal::VfsWalManager>,
    config_path: &str,
) -> Result<Arc<crate::services::FileManagerService>, Box<dyn std::error::Error>> {
    let config_path = std::sync::Arc::<str>::from(config_path);

    yh_filemanager_vfs_storage_hub::init_vfs_hub_config_manager(config_path.as_ref())
        .await
        .map_err(|e| format!("Failed to initialize VFS Hub config: {}", e))?;

    let _ = crate::config::init_file_manager_config(config_path.as_ref()).await;
    let config_manager = yh_config_infra::config_require_manager!(
        crate::config::get_file_manager_config_manager(),
        "file_manager_api"
    );

    let hub_config = yh_filemanager_vfs_storage_hub::get_vfs_hub_config().await;

    let storage_hub = Arc::new(
        VfsStorageHub::new(hub_config, Arc::clone(&db))
            .await
            .map_err(|e| format!("Failed to create VFS Storage Hub: {}", e))?,
    );
    let wopi_service = WopiService::new(config_manager);
    let service = Arc::new(crate::services::FileManagerService::new(
        db,
        storage_hub,
        journal_logger,
        wal_manager,
        Arc::clone(&config_path),
        wopi_service,
    ));
    Ok(service)
}

pub fn create_file_manager_service_with_hub(
    db: Arc<DbPool>,
    storage_hub: Arc<VfsStorageHub>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    wal_manager: Arc<yh_filemanager_vfs_storage_hub::vfs::wal::VfsWalManager>,
    config_path: &str,
) -> Arc<crate::services::FileManagerService> {


    let config_manager = yh_config_infra::config_require_manager!(
        crate::config::get_file_manager_config_manager(),
        "file_manager_api"
    );
    let wopi_service = WopiService::new(config_manager);
    Arc::new(crate::services::FileManagerService::new(
        db,
        storage_hub,
        journal_logger,
        wal_manager,
        config_path,
        wopi_service,
    ))
}
