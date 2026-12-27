use crate::services::types::FileManagerService;
use std::sync::Arc;
use yh_response::{AppError, error::ErrorCode};
const BYTES_PER_MIB: u64 = 1024 * 1024;

fn upload_limit_mb_to_bytes(limit_mb: u64) -> u64 {
    limit_mb.saturating_mul(BYTES_PER_MIB)
}

impl FileManagerService {

    pub async fn get_temp_dir(&self) -> String {
        use yh_filemanager_vfs_storage_hub::get_vfs_hub_config;
        let config = get_vfs_hub_config().await;
        config.get_temp_file().get_dir().to_string()
    }

    pub async fn get_max_upload_file_size(&self) -> u64 {
        let manager = yh_config_infra::config_require_manager!(
            crate::config::get_file_manager_config_manager(),
            "file_manager_api"
        );
        let config_arc = manager.get_config_arc();
        let config_read = config_arc.read().await;
        upload_limit_mb_to_bytes(
            config_read
                .file_manager_api
                .get_webapi_upload_max_file_size(),
        )
    }

    pub async fn get_file_download_token_key(&self) -> Result<String, AppError> {
        let manager = yh_config_infra::config_require_manager!(
            crate::config::get_file_manager_config_manager(),
            "file_manager_api"
        );
        let config_arc = manager.get_config_arc();
        let config_read = config_arc.read().await;
        let key = config_read.file_manager_api.get_file_download_token_key();
        if key == "<REDACTED>" {
            let msg = "[file_manager_api] file_download_token_key is redacted; use get_binary_download_token_key instead.";
            yh_console_log::yhlog("error", msg);
            return Err(AppError::new(
                ErrorCode::ConfigValidationFailed,
                msg,
                "".into(),
                "".into(),
            ));
        }
        Ok(key.to_string())
    }

    pub async fn get_binary_download_token_key(&self) -> Result<[u8; 32], AppError> {
        let manager = yh_config_infra::config_require_manager!(
            crate::config::get_file_manager_config_manager(),
            "file_manager_api"
        );
        manager
            .get_binary_download_token_key()
            .await
            .map_err(|err| {
                AppError::new(ErrorCode::ConfigValidationFailed, err, "".into(), "".into())
            })
    }

    pub async fn get_file_download_token_expire_minutes(&self) -> u64 {
        let manager = yh_config_infra::config_require_manager!(
            crate::config::get_file_manager_config_manager(),
            "file_manager_api"
        );
        let config_arc = manager.get_config_arc();
        let config_read = config_arc.read().await;
        config_read
            .file_manager_api
            .get_file_download_token_expire_minutes()
    }

    pub async fn get_index_service(
        &self,
    ) -> Result<
        Arc<yh_filemanager_vfs_storage_hub::business::services::FileIndexService>,
        Box<dyn std::error::Error>,
    > {
        let hub = self.storage_hub.to_owned();
        Ok(hub.get_index_service().await?)
    }
}

#[cfg(test)]
mod tests {
    use super::upload_limit_mb_to_bytes;

    #[test]
    fn converts_upload_limit_from_mb_to_bytes() {
        assert_eq!(upload_limit_mb_to_bytes(4), 4 * 1024 * 1024);
        assert_eq!(upload_limit_mb_to_bytes(1024), 1024 * 1024 * 1024);
    }

    #[test]
    fn saturates_when_upload_limit_overflows() {
        assert_eq!(upload_limit_mb_to_bytes(u64::MAX), u64::MAX);
    }
}
