use yh_system_backup::registry::register_entity;


pub async fn register_backup_entities() -> Result<(), String> {
    yh_console_log::yhlog("info", "Registering backup entities...");

    register_entity::<yh_user_center::models::users::Entity>().await;
    register_entity::<yh_user_center::models::roles::Entity>().await;
    register_entity::<yh_user_center::models::permissions::Entity>().await;
    register_entity::<yh_user_center::models::role_permissions::Entity>().await;
    register_entity::<yh_user_center::models::user_permissions::Entity>().await;
    register_entity::<yh_user_center::models::blacklist::Entity>().await;
    register_entity::<yh_user_center::models::account_totp::Entity>().await;
    register_entity::<yh_user_center::models::client_passwords::Entity>().await;

    register_entity::<yh_filemanager_vfs_storage_hub::business::entities::user_settings::Entity>()
        .await;
    register_entity::<yh_filemanager_vfs_storage_hub::business::entities::ssh_keys::Entity>().await;
    register_entity::<yh_filemanager_vfs_storage_hub::business::entities::file_index::Entity>()
        .await;
    register_entity::<yh_filemanager_vfs_storage_hub::business::entities::file_share::Entity>()
        .await;
    register_entity::<yh_filemanager_vfs_storage_hub::vfs::wal::entity::Entity>().await;

    register_entity::<yh_internal_notify::models::notification::Entity>().await;
    register_entity::<yh_internal_notify::models::recipient::Entity>().await;

    register_entity::<yh_journal_log::entity::Entity>().await;

    let configured_tables = {
        let Some(config) = yh_system_backup::config::get_system_backup_config() else {
            return Ok(());
        };
        let guard = config.read().await;
        guard
            .system_backup
            .get_include_tables()
            .iter()
            .map(|item| item.as_ref().to_string())
            .collect::<Vec<_>>()
    };
    let registered_tables = yh_system_backup::registry::get_registered_tables().await;
    let missing_tables: Vec<String> = configured_tables
        .into_iter()
        .filter(|table| {
            !registered_tables
                .iter()
                .any(|registered| registered == table)
        })
        .collect();

    if missing_tables.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "System backup tables are not registered: {}",
            missing_tables.join(", ")
        ))
    }
}
