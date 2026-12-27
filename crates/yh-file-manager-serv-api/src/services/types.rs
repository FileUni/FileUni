use crate::services::integration::wopi::WopiService;
use sea_orm::DatabaseConnection;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::ToSchema;
use yh_filemanager_vfs_storage_hub::VfsStorageHub;
use yh_filemanager_vfs_storage_hub::vfs::wal::VfsWalManager;

fn default_delete_behavior() -> String {
    "trash".to_string()
}

fn default_preview_kind() -> String {
    "none".to_string()
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct StorageStatsResponse {

    pub used: i64,

    pub quota: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RespStorageStats {
    pub success: bool,
    pub code: u16,
    pub msg: String,
    pub data: Option<StorageStatsResponse>,
    pub req_id: String,
    pub cip: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RespFileInfoList {
    pub success: bool,
    pub code: u16,
    pub msg: String,
    pub data: Option<Vec<FileInfo>>,
    pub req_id: String,
    pub cip: String,
}
#[derive(Debug, Serialize, Deserialize, Clone, ToSchema)]
pub struct FileInfo {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: String,

    #[serde(default)]
    pub favorite_color: i32,
    pub has_active_share: Option<bool>,
    pub has_active_direct: Option<bool>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub trashed_at: Option<String>,
    #[schema(value_type = Option<String>)]
    pub original_path: Option<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub mount_id: Option<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub mount_name: Option<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub mount_driver: Option<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub mount_dir: Option<String>,
    #[serde(default)]
    pub is_mount_root: bool,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub mount_sync_status: Option<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub mount_last_sync_at: Option<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub mount_next_sync_at: Option<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub mount_last_error: Option<String>,
    #[serde(default = "default_delete_behavior")]
    pub delete_behavior: String,
    #[serde(default = "default_preview_kind")]
    pub preview_kind: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct FileOperationResponse {
    pub success: bool,
    pub message: String,
    pub data: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PaginatedFileResult {
    pub files: Vec<FileInfo>,
    pub page: i64,
    pub page_size: i64,
    pub total: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PaginationParams {
    pub page: i64,
    #[schema(maximum = 1000)]
    pub page_size: i64,
    pub sort_by: Option<String>,
    pub order: Option<String>,
    pub keyword: Option<String>,
    pub check_share: Option<bool>,
}

pub struct FileManagerService {
    pub db: Arc<DatabaseConnection>,
    pub storage_hub: Arc<VfsStorageHub>,
    pub journal_logger: Arc<yh_journal_log::JournalLogger>,
    pub wal_manager: Arc<VfsWalManager>,
    pub config_path: Arc<str>,
    pub wopi_service: WopiService,
}
impl FileManagerService {
    pub fn new(
        db: Arc<DatabaseConnection>,
        storage_hub: Arc<VfsStorageHub>,
        journal_logger: Arc<yh_journal_log::JournalLogger>,
        wal_manager: Arc<VfsWalManager>,
        config_path: impl Into<Arc<str>>,
        wopi_service: WopiService,
    ) -> Self {
        Self {
            db,
            storage_hub,
            journal_logger,
            wal_manager,
            config_path: config_path.into(),
            wopi_service,
        }
    }
}
