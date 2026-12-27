use crate::services::types::{FileManagerService, FileOperationResponse};
use yh_api_middlewares::request_context::RequestContext;
use yh_filemanager_vfs_storage_hub::business::services::SshKeyService;
impl FileManagerService {
    pub async fn get_ssh_public_keys(
        &self,
        context: &RequestContext,
    ) -> Result<
        Vec<yh_filemanager_vfs_storage_hub::business::services::SshKeyInfo>,
        Box<dyn std::error::Error>,
    > {
        let user_id = context.user_id.as_ref().ok_or("User not authenticated")?;
        let keys = SshKeyService::list_keys(&self.db, user_id).await?;
        Ok(keys)
    }
    pub async fn add_ssh_public_key(
        &self,
        context: &RequestContext,
        key_name: &str,
        public_key: &str,
        comment: Option<String>,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let user_id = context.user_id.as_ref().ok_or("User not authenticated")?;
        SshKeyService::validate_public_key(public_key)?;
        let key_info =
            SshKeyService::add_key(&self.db, user_id, key_name, public_key, comment).await?;
        Ok(FileOperationResponse {
            success: true,
            message: "SSH key added successfully".to_string(),
            data: Some(serde_json::to_value(key_info)?),
        })
    }

    pub async fn delete_ssh_public_key(
        &self,
        context: &RequestContext,
        key_id: &str,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let user_id = context.user_id.as_ref().ok_or("User not authenticated")?;
        SshKeyService::delete_key(&self.db, user_id, key_id).await?;
        Ok(FileOperationResponse {
            success: true,
            message: "SSH key deleted successfully".to_string(),
            data: None,
        })
    }

    pub async fn update_ssh_key_last_used(
        &self,
        key_id: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        SshKeyService::update_last_used(&self.db, key_id).await?;
        Ok(())
    }

    pub async fn get_ssh_public_key(
        &self,
        context: &RequestContext,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        let keys = self.get_ssh_public_keys(context).await?;
        match keys.first() {
            Some(first_key) => Ok(serde_json::json!({
                "ssh_public_key": first_key.public_key,
                "ssh_key_name": first_key.key_name,
                "has_key": true,
                "keys": keys
            })),
            None => Ok(
                serde_json::json!({ "ssh_public_key": "", "ssh_key_name": "", "has_key": false, "keys": [] }),
            ),
        }
    }

    pub async fn set_ssh_public_key(
        &self,
        context: &RequestContext,
        ssh_public_key: &str,
        ssh_key_name: &str,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        self.add_ssh_public_key(context, ssh_key_name, ssh_public_key, None)
            .await
    }
}
