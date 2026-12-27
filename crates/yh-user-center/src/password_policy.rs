use yh_password_hash::{
    PasswordHashConfig, PasswordHashRecord, PasswordType, PasswordVerifyResult,
};


pub async fn current_password_hash_config() -> Result<PasswordHashConfig, String> {
    let config_manager = crate::config::get_user_center_config_manager()
        .ok_or_else(|| "user_center config manager is not initialized".to_string())?;
    let config_arc = config_manager.get_config_arc();
    let config_read = config_arc.read().await;
    config_read.user_center.password_hash_config()
}


pub async fn hash_user_password(password: &str) -> Result<PasswordHashRecord, String> {
    let config = current_password_hash_config().await?;
    hash_user_password_with_config(password, &config).await
}


pub async fn hash_user_password_with_config(
    password: &str,
    config: &PasswordHashConfig,
) -> Result<PasswordHashRecord, String> {
    yh_password_hash::hash_password(password, config)
        .await
        .map_err(|error| error.to_string())
}


pub async fn verify_user_password(
    password: &str,
    password_type: i16,
    password_hash: &str,
) -> Result<PasswordVerifyResult, String> {
    let config = current_password_hash_config().await?;
    verify_user_password_with_config(password, password_type, password_hash, &config).await
}


pub async fn verify_user_password_with_config(
    password: &str,
    password_type: i16,
    password_hash: &str,
    config: &PasswordHashConfig,
) -> Result<PasswordVerifyResult, String> {
    let password_type = PasswordType::try_from(password_type).map_err(|error| error.to_string())?;
    yh_password_hash::verify_password(password, password_type, password_hash, config)
        .await
        .map_err(|error| error.to_string())
}
