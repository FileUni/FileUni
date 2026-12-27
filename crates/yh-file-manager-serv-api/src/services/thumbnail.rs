use crate::services::FileManagerService;
use anyhow::Result;
use bytes::Bytes;
use std::sync::Arc;
use yh_filemanager_vfs_storage_hub::VfsStorage;
use yh_filemanager_vfs_storage_hub::business::services::ThumbnailServiceContext;

impl FileManagerService {
    async fn build_thumbnail_context(&self) -> Result<ThumbnailServiceContext> {
        let file_manager_config_manager = yh_config_infra::config_require_manager!(
            crate::config::get_file_manager_config_manager(),
            "file_manager_api"
        );
        let file_manager_config_arc = file_manager_config_manager.get_config_arc();
        let file_manager_read = file_manager_config_arc.read().await;
        let vfs_guard = yh_filemanager_vfs_storage_hub::config::get_vfs_hub_config().await;
        let ffmpeg_path = vfs_guard.get_effective_ffmpeg_path().to_string();
        let media_hardware = vfs_guard
            .get_media_transcoding()
            .get_hardware()
            .to_runtime_config();
        Ok(ThumbnailServiceContext::new(
            Arc::clone(&self.db),
            Arc::clone(&self.storage_hub),
            vfs_guard
                .get_thumbnail()
                .to_runtime_config(&ffmpeg_path, media_hardware),
            file_manager_read
                .file_manager_api
                .get_latex_preview()
                .to_latex_runtime_config(),
        ))
    }

    pub async fn get_thumbnail_bytes(
        &self,
        storage: Arc<dyn VfsStorage>,
        logical_path: &str,
        user_id: &str,
        role_id: &str,
    ) -> Result<(Bytes, String)> {
        self.ensure_thumbnail_allowed_for_user_path(user_id, role_id, logical_path)
            .await?;
        self.build_thumbnail_context()
            .await?
            .get_thumbnail_bytes(storage, logical_path, user_id, role_id)
            .await
    }

    pub async fn get_thumbnail_bytes_for_nextcloud_preview(
        &self,
        storage: Arc<dyn VfsStorage>,
        logical_path: &str,
        user_id: &str,
        role_id: &str,
    ) -> Result<(Bytes, String)> {
        self.ensure_thumbnail_allowed_for_user_path(user_id, role_id, logical_path)
            .await?;
        self.build_thumbnail_context()
            .await?
            .get_thumbnail_bytes_for_nextcloud_preview(storage, logical_path, user_id, role_id)
            .await
    }

    pub async fn remove_thumbnail_by_path(
        &self,
        storage: Arc<dyn VfsStorage>,
        logical_path: &str,
    ) -> Result<()> {
        self.build_thumbnail_context()
            .await?
            .remove_thumbnail_by_path(storage, logical_path)
            .await
    }

    pub async fn move_thumbnail_by_path(
        &self,
        storage: Arc<dyn VfsStorage>,
        src_path: &str,
        dst_path: &str,
    ) -> Result<()> {
        self.build_thumbnail_context()
            .await?
            .move_thumbnail_by_path(storage, src_path, dst_path)
            .await
    }

    pub async fn clear_thumbnail_cache(
        &self,
        storage: Arc<dyn VfsStorage>,
        scope: ThumbnailClearScope,
    ) -> Result<u64> {
        self.build_thumbnail_context()
            .await?
            .clear_thumbnail_cache(storage, scope)
            .await
    }

    pub async fn set_thumbnail_disabled(
        &self,
        storage: Arc<dyn VfsStorage>,
        dir_path: &str,
        disabled: bool,
    ) -> Result<()> {
        self.build_thumbnail_context()
            .await?
            .set_thumbnail_disabled(storage, dir_path, disabled)
            .await
    }

    pub async fn is_thumbnail_disabled(
        &self,
        storage: Arc<dyn VfsStorage>,
        dir_path: &str,
    ) -> Result<bool> {
        self.build_thumbnail_context()
            .await?
            .is_thumbnail_disabled(storage, dir_path)
            .await
    }
}

pub use yh_filemanager_vfs_storage_hub::business::services::ThumbnailClearScope;
