use crate::services::types::{FileManagerService, FileOperationResponse};
use yh_api_middlewares::request_context::RequestContext;
use yh_filemanager_vfs_storage_hub::utils::{
    CompressionFormat, CompressionOptions, DecompressionOptions,
};
use yh_response::{AppError, error::ErrorCode};
impl FileManagerService {

    pub async fn compress_file(
        &self,
        context: &RequestContext,
        req: crate::handlers::common::CompressRequest,
    ) -> Result<FileOperationResponse, AppError> {
        let storage = self.get_storage_for_user(context).await.map_err(|e| {
            AppError::new(
                ErrorCode::FileOperationFailed,
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
        let hub_config = yh_filemanager_vfs_storage_hub::get_vfs_hub_config().await;
        let fc = hub_config.get_file_compress();
        if !fc.is_enabled() {
            return Err(AppError::new(
                ErrorCode::FileOperationFailed,
                "Compression feature is disabled",
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            ));
        }

        let max_level = fc.get_compression_max_level();
        let level = req.level.unwrap_or(max_level);
        if level > max_level {
            return Err(AppError::new(
                ErrorCode::CompressionLevelExceeded,
                format!(
                    "Requested compression level {} exceeds system maximum of {}",
                    level, max_level
                ),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            ));
        }
        let default_format = fc.get_default_compression_format();
        let format = match req
            .format
            .as_deref()
            .map_or(default_format, |v| v)
            .to_lowercase()
            .as_str()
        {
            "7z" => CompressionFormat::SevenZip,
            "tar" => CompressionFormat::Tar,
            "tar.gz" | "targz" => CompressionFormat::TarGz,
            "gz" => CompressionFormat::Gzip,
            "zip" => CompressionFormat::Zip,
            _ => {
                return Err(AppError::new(
                    ErrorCode::CompressionFormatNotSupported,
                    "Unsupported compression format",
                    context.request_id.to_owned(),
                    context.client_ip.to_owned(),
                ));
            }
        };
        let logical_src_str = crate::utils::normalize_logical_path(&req.source_path);

        let info = storage.stat(&logical_src_str).await.map_err(|e| {
            AppError::new(
                ErrorCode::FileOperationFailed,
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
        let max_size_mb = fc.get_max_compress_total_size_mb();
        if !info.is_dir && info.size > max_size_mb * 1024 * 1024 {
            return Err(AppError::new(
                ErrorCode::FileOperationFailed,
                format!(
                    "File too large for online compression. Limit: {} MB",
                    max_size_mb
                ),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            ));
        }
        let base_target = if let Some(name) = req.target_name {
            if name.is_empty() {
                logical_src_str
                    .split('/')
                    .next_back()
                    .map_or("archive", |v| v)
                    .to_string()
            } else {
                name.to_string()
            }
        } else {
            logical_src_str
                .split('/')
                .next_back()
                .map_or("archive", |v| v)
                .to_string()
        };
        let base_name_only = if base_target.contains('.') {
            match base_target.rsplit_once('.') {
                Some((prefix, _)) => prefix,
                None => base_target.as_str(),
            }
        } else {
            base_target.as_str()
        };
        let logical_target_str = {
            let parent = logical_src_str.rsplit_once('/').map_or("", |x| x.0);
            if parent.is_empty() {
                format!("/{}.{}", base_name_only, format.extension())
            } else {
                format!("{}/{}.{}", parent, base_name_only, format.extension())
            }
        };
        let options = CompressionOptions {
            format,
            password: req.password,
            encrypt_filenames: req.encrypt_filenames.is_some_and(|v| v),
            compression_level: level,
        };


        let task_id = storage
            .submit_batch_compress(
                vec![logical_src_str],
                logical_target_str.to_owned(),
                options,
                req.delete_source.is_some_and(|v| v),
            )
            .await
            .map_err(|e| {
                AppError::new(
                    ErrorCode::FileOperationFailed,
                    e.to_string(),
                    context.request_id.to_owned(),
                    context.client_ip.to_owned(),
                )
            })?;
        Ok(FileOperationResponse {
            success: true,
            message: format!(
                "Compression task '{}' has been queued in background.",
                task_id
            ),
            data: Some(
                serde_json::json!({ "target_path": logical_target_str, "task_id": task_id }),
            ),
        })
    }

    pub async fn decompress_file(
        &self,
        context: &RequestContext,
        archive_path: &str,
        target_path: Option<&str>,
        overwrite: bool,
        password: Option<&str>,
        delete_archive: bool,
    ) -> Result<FileOperationResponse, AppError> {
        let storage = self.get_storage_for_user(context).await.map_err(|e| {
            AppError::new(
                ErrorCode::FileOperationFailed,
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
        let hub_config = yh_filemanager_vfs_storage_hub::get_vfs_hub_config().await;
        let fc = hub_config.get_file_compress();
        let logical_src = crate::utils::normalize_logical_path(archive_path);

        let info = storage.stat(&logical_src).await.map_err(|e| {
            AppError::new(
                ErrorCode::FileOperationFailed,
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
        let max_size_mb = fc.get_max_decompress_archive_size_mb();
        if info.size > max_size_mb * 1024 * 1024 {
            return Err(AppError::new(
                ErrorCode::FileOperationFailed,
                format!(
                    "Archive too large for online decompression. Limit: {} MB",
                    max_size_mb
                ),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            ));
        }
        let logical_dst = crate::utils::normalize_logical_path(target_path.map_or("/", |v| v));
        let options = DecompressionOptions {
            overwrite,
            password: password.map(|s| s.to_string()),
        };


        let task_id = storage
            .submit_batch_decompress(
                vec![logical_src],
                logical_dst.to_owned(),
                options,
                delete_archive,
            )
            .await
            .map_err(|e| {
                AppError::new(
                    ErrorCode::FileOperationFailed,
                    e.to_string(),
                    context.request_id.to_owned(),
                    context.client_ip.to_owned(),
                )
            })?;
        Ok(FileOperationResponse {
            success: true,
            message: format!(
                "Decompression task '{}' has been queued in background.",
                task_id
            ),
            data: Some(serde_json::json!({ "task_id": task_id })),
        })
    }
}
