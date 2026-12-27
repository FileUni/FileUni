use crate::config::{FTP_CONFIG, FtpConfigManager};
pub async fn init_ftp_config(config_path: String) -> Result<(), Box<dyn std::error::Error>> {

    if FTP_CONFIG.get().is_some() {
        return Ok(());
    }
    let manager = FtpConfigManager::new(&config_path).await?;
    let config = manager.get_current_config().await;
    let config_arc = std::sync::Arc::new(tokio::sync::RwLock::new(config));
    let _ = FTP_CONFIG.set(config_arc);
    Ok(())
}
