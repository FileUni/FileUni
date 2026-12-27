use crate::config::FileManagerConfigManager;

pub async fn init_file_manager_config(
    config_path: String,
) -> Result<(), Box<dyn std::error::Error>> {

    if crate::config::FILE_MANAGER_CONFIG.get().is_some() {
        return Ok(());
    }
    let config_manager = FileManagerConfigManager::new(&config_path).await?;
    let config = config_manager.get_config_arc();

    let _ = crate::config::FILE_MANAGER_CONFIG.set(config);
    Ok(())
}
