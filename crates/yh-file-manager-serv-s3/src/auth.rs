use s3s::auth::{S3Auth, SecretKey};
use sea_orm::DatabaseConnection;
use std::sync::Arc;
use yh_filemanager_vfs_storage_hub::business::services::UserSettingsService;
pub struct VfsS3Auth {
    db: Arc<DatabaseConnection>,
}
impl VfsS3Auth {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }
}
#[async_trait::async_trait]
impl S3Auth for VfsS3Auth {
    async fn get_secret_key(&self, access_key: &str) -> s3s::S3Result<SecretKey> {
        let settings = UserSettingsService::find_s3_credentials_by_access_key(&self.db, access_key)
            .await
            .map_err(|e| {
                s3s::S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string())
            })?
            .ok_or_else(|| s3s::S3Error::new(s3s::S3ErrorCode::InvalidAccessKeyId))?;
        let secret_key = settings.secret_key.ok_or_else(|| {
            s3s::S3Error::with_message(s3s::S3ErrorCode::InvalidAccessKeyId, "Secret Key not set")
        })?;
        Ok(secret_key.into())
    }
}
