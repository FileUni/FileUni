use crate::config::S3ConfigManager;

pub async fn init_s3_config(config_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    S3ConfigManager::new(config_path).await?;
    Ok(())
}
