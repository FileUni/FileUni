use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::{IntoParams, ToSchema};
use yh_api_middlewares::request_context::RequestContext;
use yh_response::{AppError, error::ErrorCode};
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct ArchiveListQuery {
    pub path: String,
    pub password: Option<String>,
}
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct ArchiveExtractQuery {
    pub archive_path: String,
    pub file_path: String,
    pub password: Option<String>,
    pub file_download_token: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct BaseListQuery {
    pub page: Option<String>,
    pub page_size: Option<String>,
    pub sort_by: Option<String>,
    pub order: Option<String>,
    pub keyword: Option<String>,
}
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct FileQuery {
    pub path: String,
    #[serde(flatten)]
    pub base: BaseListQuery,
    pub check_share: Option<bool>,
    pub color: Option<i32>,
}
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct FilePathQuery {
    pub path: String,
}
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct UserQuery {
    pub user_id: Option<String>,
}
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct FileSearchQuery {
    pub keyword: String,
    pub path: Option<String>,
    pub page: Option<String>,
    pub page_size: Option<String>,
    pub sort_by: Option<String>,
    pub order: Option<String>,
}
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginatedResponse<T: ToSchema + Serialize> {
    pub data: Vec<T>,
    pub pagination: PaginationInfo,
}
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginationInfo {
    pub page: i64,
    pub page_size: i64,
    pub total: i64,
    pub total_pages: i64,
    pub has_next: bool,
    pub has_prev: bool,
}
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct StreamFileQuery {
    pub file_download_token: String,
    pub mode: Option<String>,
    pub format: Option<String>,
    pub inline: Option<bool>,
}
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct CreateFileQuery {
    pub path: String,
    pub content: Option<String>,
    pub is_base64: Option<bool>,
}
#[derive(Debug, Deserialize, ToSchema)]
pub struct CompressRequest {
    pub source_path: String,
    pub target_name: Option<String>,
    pub format: Option<String>,
    pub level: Option<u8>,
    pub password: Option<String>,
    pub encrypt_filenames: Option<bool>,
    pub delete_source: Option<bool>,
}
#[derive(Debug, Deserialize, ToSchema)]
pub struct DecompressRequest {
    pub archive_path: String,
    pub target_path: Option<String>,
    pub overwrite: Option<bool>,
    pub password: Option<String>,
    pub delete_archive: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema, IntoParams, Serialize)]
pub struct UploadFileRequest {
    pub path: String,
    pub content: Option<String>,
    pub is_base64: Option<bool>,
}
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct RenameFileQuery {
    pub old_path: String,
    pub new_path: String,
}
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct CopyFileQuery {
    pub source_path: String,
    pub dest_path: String,
}
#[derive(Debug, Deserialize, ToSchema)]
pub struct BatchDeleteRequest {
    pub paths: Vec<String>,
}
#[derive(Debug, Deserialize, ToSchema)]
pub struct BatchMoveRequest {
    pub paths: Vec<String>,
    pub target_path: String,
}
#[derive(Debug, Deserialize, ToSchema)]
pub struct BatchCopyRequest {
    pub paths: Vec<String>,
    pub target_path: String,
}
#[derive(Debug, Deserialize, ToSchema)]
pub struct BatchDecompressRequest {
    pub paths: Vec<String>,
    pub target_path: Option<String>,
    pub overwrite: Option<bool>,
    pub password: Option<String>,
    pub delete_archive: Option<bool>,
}
#[derive(Debug, Deserialize, ToSchema)]
pub struct BatchCompressRequest {
    pub paths: Vec<String>,
    pub format: Option<String>,
    pub level: Option<u8>,
    pub password: Option<String>,
    pub encrypt_filenames: Option<bool>,
    pub delete_source: Option<bool>,
}
#[derive(Debug, Deserialize, ToSchema)]
pub struct VideoCompressRequest {
    pub paths: Vec<String>,
    pub include_subdirectories: Option<bool>,
    pub output_container: Option<String>,
    pub video_codec: Option<String>,
    pub profile: Option<String>,
    pub crf: Option<u8>,
    pub max_width: Option<u32>,
    pub max_height: Option<u32>,
    pub max_fps: Option<u32>,
    pub output_suffix: Option<String>,
    pub delete_source: Option<bool>,
    pub overwrite_existing: Option<bool>,
}
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct RecycleBinQuery {
    #[serde(flatten)]
    pub base: BaseListQuery,
}
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct ShareListQuery {
    #[serde(flatten)]
    pub base: BaseListQuery,

    pub has_password: Option<bool>,

    pub enable_direct: Option<bool>,
}
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct FavoriteListQuery {
    #[serde(flatten)]
    pub base: BaseListQuery,

    pub color: Option<i32>,
}
#[derive(Debug, Deserialize, ToSchema)]
pub struct ShareRequest {
    pub path: String,
    pub password: Option<String>,
    pub expire_days: Option<u64>,
    pub max_downloads: Option<i64>,
    pub enable_direct: Option<bool>,
    pub can_upload: Option<bool>,
    pub can_update_no_create: Option<bool>,
    pub can_delete: Option<bool>,
}
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateShareRequest {
    #[serde(default, deserialize_with = "deserialize_option_option")]
    pub password: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_option_option")]
    pub expire_days: Option<Option<u64>>,
    #[serde(default, deserialize_with = "deserialize_option_option")]
    pub max_downloads: Option<Option<i64>>,
    pub enable_direct: Option<bool>,
    pub can_upload: Option<bool>,
    pub can_update_no_create: Option<bool>,
    pub can_delete: Option<bool>,
}

fn deserialize_option_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Ok(Some(Option::<T>::deserialize(deserializer)?))
}
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct ShareVerifyQuery {
    pub password: Option<String>,
    pub path: Option<String>,
}
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct PublicShareWriteQuery {
    pub password: Option<String>,
    pub path: String,
}
#[derive(Debug, Deserialize, ToSchema)]
pub struct FavoriteActionRequest {
    pub path: String,
    pub name: Option<String>,
    pub is_dir: Option<bool>,
    pub color: Option<i32>,
}
#[derive(Debug, Deserialize, ToSchema)]
pub struct MigrateStorageRequest {
    pub path: String,
    pub target_storage_id: String,
}
#[derive(Debug, Deserialize, ToSchema)]
pub struct SetSshKeyRequest {
    pub key_name: String,
    pub public_key: String,
}
#[derive(Debug, Serialize, ToSchema)]
pub struct PublicShareInfo {
    pub id: String,
    pub file_name: String,
    pub is_dir: bool,
    pub created_at: String,
    pub is_public: bool,
    pub enable_direct: bool,
    pub can_upload: bool,
    pub can_update_no_create: bool,
    pub can_delete: bool,
    pub seo_noindex: bool,
    pub expire_at: Option<String>,
}


pub fn get_user_info(
    context: &RequestContext,
) -> Result<&yh_api_middlewares::request_context::UserInfo, AppError> {
    context.user_info.as_ref().ok_or_else(|| {
        AppError::new(
            ErrorCode::UserContextMissing,
            "User info not found in context",
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })
}

pub fn get_user_info_from_parts(
    parts: &axum::http::request::Parts,
) -> Result<RequestContext, AppError> {
    match parts.extensions.get::<RequestContext>() {
        Some(context) => Ok(context.to_owned()),
        None => Err(AppError::new(
            ErrorCode::UserContextMissing,
            "RequestContext not found",
            "".into(),
            "".into(),
        )),
    }
}
pub fn map_file_operation_error_code(message: &str) -> ErrorCode {
    let lowered = message.to_ascii_lowercase();
    if lowered.contains("not found") || lowered.contains("file_gone") {
        ErrorCode::FileNotFound
    } else if lowered.contains("integrity")
        || lowered.contains("mac verification failed")
        || lowered.contains("protected mac")
        || lowered.contains("tampered")
    {
        ErrorCode::FileIntegrityCheckFailed
    } else if lowered.contains("already exists") {
        ErrorCode::FileAlreadyExists
    } else if lowered.contains("quota exceeded") || lowered.contains("storage quota") {
        ErrorCode::StorageQuotaExceeded
    } else if lowered.contains("path traversal") || lowered.contains("security violation") {
        ErrorCode::PathTraversalForbidden
    } else if lowered.contains("invalid path") {
        ErrorCode::InvalidPath
    } else if lowered.contains("maintenance mode") || lowered.contains("maintenance in progress") {
        ErrorCode::StorageMaintenanceMode
    } else if lowered.contains("busy")
        || lowered.contains("queue is full")
        || lowered.contains("too many attempts")
    {
        ErrorCode::TooManyAttempts
    } else if lowered.contains("cannot get content of a directory")
        || lowered.contains("cannot download directory")
        || lowered.contains("not a directory")
        || lowered.contains("only supports directory")
    {
        ErrorCode::DirectoryOperationNotAllowed
    } else if lowered.contains("invalid range") {
        ErrorCode::InvalidRangeHeader
    } else if lowered.contains("base64 content is empty") {
        ErrorCode::FileContentEmpty
    } else if lowered.contains("archive browsing is disabled") {
        ErrorCode::ArchiveBrowsingDisabled
    } else if lowered.contains("protected storage is disabled by the administrator")
        || lowered.contains("global mode does not match")
    {
        ErrorCode::FeatureDisabled
    } else if lowered.contains("mount directories in phase 1")
        || lowered.contains("overlap with the protected root")
    {
        ErrorCode::InvalidParameter
    } else if lowered.contains("recycle bin is disabled for protected subdirectory storage") {
        ErrorCode::OperationNotSupported
    } else if lowered.contains("thumbnail is disabled for protected subdirectory storage") {
        ErrorCode::ThumbnailNotSupported
    } else if lowered.contains("empty directory") {
        ErrorCode::InvalidParameter
    } else if lowered.contains("not supported") || lowered.contains("not implemented yet") {
        ErrorCode::OperationNotSupported
    } else if lowered.contains("upload size exceeds limit")
        || (lowered.contains("file size") && lowered.contains("exceeds limit"))
    {
        ErrorCode::RequestPayloadTooLarge
    } else if lowered.contains("access denied") || lowered.contains("permission denied") {
        ErrorCode::Forbidden
    } else {
        ErrorCode::FileOperationFailed
    }
}
pub fn app_error_from_file_operation(
    message: impl Into<String>,
    request_id: Arc<str>,
    client_ip: Arc<str>,
) -> AppError {
    let message = message.into();
    let code = map_file_operation_error_code(&message);
    AppError::new(code, message, request_id, client_ip)
}
pub fn map_public_share_error_code(raw_code: &str) -> ErrorCode {
    match raw_code {
        "PASSWORD_REQUIRED" => ErrorCode::PasswordRequired,
        "EXPIRED" => ErrorCode::ShareExpired,
        "NOT_FOUND" | "FILE_GONE" => ErrorCode::ShareNotFound,
        "FORBIDDEN" => ErrorCode::ShareAccessDisabled,
        "UNAUTHORIZED" => ErrorCode::ShareCredentialInvalid,
        "NOT_A_DIRECTORY" => ErrorCode::DirectoryOperationNotAllowed,
        _ => ErrorCode::InternalError,
    }
}

#[cfg(test)]
mod tests {
    use super::map_file_operation_error_code;
    use yh_response::error::ErrorCode;

    #[test]
    fn maps_upload_limit_errors_to_request_payload_too_large() {
        assert_eq!(
            map_file_operation_error_code("Upload size exceeds limit 4194304").as_str(),
            ErrorCode::RequestPayloadTooLarge.as_str(),
        );
        assert_eq!(
            map_file_operation_error_code("File size 5242880 exceeds limit 4194304").as_str(),
            ErrorCode::RequestPayloadTooLarge.as_str(),
        );
    }
}
