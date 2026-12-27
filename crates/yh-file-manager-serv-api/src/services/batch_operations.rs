use crate::services::types::{FileManagerService, FileOperationResponse};
use yh_api_middlewares::request_context::RequestContext;
use yh_filemanager_vfs_storage_hub::utils::VideoCompressionOptions;
impl FileManagerService {

    pub async fn batch_delete(
        &self,
        context: &RequestContext,
        paths: Vec<String>,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        if paths.is_empty() {
            return Ok(FileOperationResponse {
                success: false,
                message: "No paths provided".into(),
                data: None,
            });
        }
        let mut protected_count = 0usize;
        for path in &paths {
            let logical = crate::utils::normalize_logical_path(path);
            if self.is_path_in_protected_subdir(context, &logical).await? {
                protected_count += 1;
            }
        }
        if protected_count == paths.len() {
            return self.delete_permanently_batch(context, &paths).await;
        }
        if protected_count > 0 {
            return Err(
                "Batch delete cannot mix protected-subdirectory entries with normal entries".into(),
            );
        }
        let storage = self.get_storage_for_user(context).await?;
        let total_items = paths.len();


        let task_id = storage.submit_batch_delete(paths).await?;
        Ok(FileOperationResponse {
            success: true,
            message: format!("Batch delete task '{}' started", task_id),
            data: Some(serde_json::json!({ "task_id": task_id, "total_items": total_items })),
        })
    }

    pub async fn batch_move(
        &self,
        context: &RequestContext,
        paths: Vec<String>,
        target_path: &str,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let logical_target_str = crate::utils::normalize_logical_path(target_path);

        if !storage.exists(&logical_target_str).await? {
            storage.create_dir_all(&logical_target_str).await?;
        }
        if paths.is_empty() {
            return Ok(FileOperationResponse {
                success: false,
                message: "No paths provided".into(),
                data: None,
            });
        }
        let total_items = paths.len();


        let task_id = storage.submit_batch_move(paths, logical_target_str).await?;
        Ok(FileOperationResponse {
            success: true,
            message: format!("Batch move task '{}' started", task_id),
            data: Some(serde_json::json!({ "task_id": task_id, "total_items": total_items })),
        })
    }

    pub async fn batch_compress(
        &self,
        context: &RequestContext,
        req: crate::handlers::common::BatchCompressRequest,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        if req.paths.is_empty() {
            return Ok(FileOperationResponse {
                success: false,
                message: "No paths provided".to_string(),
                data: None,
            });
        }
        let storage = self.get_storage_for_user(context).await?;
        let hub_config = yh_filemanager_vfs_storage_hub::get_vfs_hub_config().await;
        let fc = hub_config.get_file_compress();

        let max_level = fc.get_compression_max_level();
        let level = req.level.unwrap_or(max_level);
        if level > max_level {
            return Err(format!(
                "Requested compression level {} exceeds system maximum of {}",
                level, max_level
            )
            .into());
        }
        let default_format = fc.get_default_compression_format();
        let format_str = req.format.as_deref().map_or(default_format, |v| v);
        let timestamp = chrono::Utc::now().timestamp();
        let archive_name = format!("/batch_compress_{}.{}", timestamp, format_str);
        let options = yh_filemanager_vfs_storage_hub::utils::CompressionOptions {
            format: match format_str.to_lowercase().as_str() {
                "7z" => yh_filemanager_vfs_storage_hub::utils::CompressionFormat::SevenZip,
                "tar" => yh_filemanager_vfs_storage_hub::utils::CompressionFormat::Tar,
                "gz" => yh_filemanager_vfs_storage_hub::utils::CompressionFormat::Gzip,
                _ => yh_filemanager_vfs_storage_hub::utils::CompressionFormat::Zip,
            },
            password: req.password,
            encrypt_filenames: req.encrypt_filenames.is_some_and(|v| v),
            compression_level: level,
        };

        let task_id = storage
            .submit_batch_compress(
                req.paths,
                archive_name.to_owned(),
                options,
                req.delete_source.is_some_and(|v| v),
            )
            .await?;
        Ok(FileOperationResponse {
            success: true,
            message: format!("Batch compression task '{}' queued.", task_id),
            data: Some(serde_json::json!({ "task_id": task_id, "target_path": archive_name })),
        })
    }
    pub async fn batch_compress_all(
        &self,
        context: &RequestContext,
        req: crate::handlers::common::BatchCompressRequest,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        if req.paths.is_empty() {
            return Ok(FileOperationResponse {
                success: false,
                message: "No paths provided".into(),
                data: None,
            });
        }
        let normalized_paths: Vec<String> = req
            .paths
            .into_iter()
            .map(|path| crate::utils::normalize_logical_path(&path))
            .collect();
        let storage = self.get_storage_for_user(context).await?;
        let hub_config = yh_filemanager_vfs_storage_hub::get_vfs_hub_config().await;
        let fc = hub_config.get_file_compress();
        let max_level = fc.get_compression_max_level();
        let level = req.level.unwrap_or(max_level);
        if level > max_level {
            return Err(format!(
                "Requested compression level {} exceeds system maximum of {}",
                level, max_level
            )
            .into());
        }
        let default_format = fc.get_default_compression_format();
        let format_str = req.format.as_deref().map_or(default_format, |value| value);
        let format = match format_str.to_lowercase().as_str() {
            "7z" => yh_filemanager_vfs_storage_hub::utils::CompressionFormat::SevenZip,
            "tar" => yh_filemanager_vfs_storage_hub::utils::CompressionFormat::Tar,
            "tar.gz" | "targz" => yh_filemanager_vfs_storage_hub::utils::CompressionFormat::TarGz,
            "gz" => yh_filemanager_vfs_storage_hub::utils::CompressionFormat::Gzip,
            _ => yh_filemanager_vfs_storage_hub::utils::CompressionFormat::Zip,
        };
        let target_path = format!("/archive.{}", format.extension());
        let options = yh_filemanager_vfs_storage_hub::utils::CompressionOptions {
            format,
            password: req.password,
            encrypt_filenames: req.encrypt_filenames.is_some_and(|v| v),
            compression_level: level,
        };
        let task_id = storage
            .submit_batch_compress(
                normalized_paths,
                target_path.clone(),
                options,
                req.delete_source.is_some_and(|v| v),
            )
            .await?;
        Ok(FileOperationResponse {
            success: true,
            message: format!("Batch compression task '{}' queued.", task_id),
            data: Some(serde_json::json!({ "task_id": task_id, "target_path": target_path })),
        })
    }

    pub async fn batch_decompress(
        &self,
        context: &RequestContext,
        req: crate::handlers::common::BatchDecompressRequest,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        if req.paths.is_empty() {
            return Ok(FileOperationResponse {
                success: false,
                message: "No paths provided".into(),
                data: None,
            });
        }
        let output_dir = if let Some(t) = &req.target_path {
            if t.starts_with('/') {
                t.to_owned()
            } else {
                format!("/{}", t)
            }
        } else {
            "/batch_decompress".to_string()
        };
        let storage = self.get_storage_for_user(context).await?;
        if !storage.exists(&output_dir).await? {
            storage.create_dir_all(&output_dir).await?;
        }
        let options = yh_filemanager_vfs_storage_hub::utils::DecompressionOptions {
            overwrite: req.overwrite.is_some_and(|v| v),
            password: req.password,
        };

        let task_id = storage
            .submit_batch_decompress(
                req.paths,
                output_dir.to_owned(),
                options,
                req.delete_archive.is_some_and(|v| v),
            )
            .await?;
        Ok(FileOperationResponse {
            success: true,
            message: format!("Batch decompression task '{}' queued.", task_id),
            data: Some(serde_json::json!({ "task_id": task_id, "output_dir": output_dir })),
        })
    }

    pub async fn batch_copy(
        &self,
        context: &RequestContext,
        paths: Vec<String>,
        target_path: &str,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let logical_target = crate::utils::normalize_logical_path(target_path);
        if !storage.exists(&logical_target).await? {
            storage.create_dir_all(&logical_target).await?;
        }
        if paths.is_empty() {
            return Ok(FileOperationResponse {
                success: false,
                message: "No paths provided".into(),
                data: None,
            });
        }
        let total_items = paths.len();


        let task_id = storage.submit_batch_copy(paths, logical_target).await?;
        Ok(FileOperationResponse {
            success: true,
            message: format!("Batch copy task '{}' started", task_id),
            data: Some(serde_json::json!({ "task_id": task_id, "total_items": total_items })),
        })
    }

    pub async fn video_compress(
        &self,
        context: &RequestContext,
        req: crate::handlers::common::VideoCompressRequest,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        if req.paths.is_empty() {
            return Ok(FileOperationResponse {
                success: false,
                message: "No paths provided".to_string(),
                data: None,
            });
        }

        yh_filemanager_vfs_storage_hub::utils::video_compression::ensure_video_compression_ready()
            .await?;

        let storage = self.get_storage_for_user(context).await?;
        let normalized_paths: Vec<String> = req
            .paths
            .into_iter()
            .map(|path| crate::utils::normalize_logical_path(&path))
            .collect();
        let options = VideoCompressionOptions {
            include_subdirectories: req.include_subdirectories.unwrap_or(true),
            output_container: req.output_container.unwrap_or_else(|| "mp4".to_string()),
            video_codec: req.video_codec.unwrap_or_else(|| "h264".to_string()),
            profile: req.profile,
            crf: req.crf,
            max_width: req.max_width,
            max_height: req.max_height,
            max_fps: req.max_fps,
            output_suffix: req.output_suffix,
            delete_source: req.delete_source.unwrap_or(false),
            overwrite_existing: req.overwrite_existing.unwrap_or(false),
        };
        options.validate()?;

        let task_id = storage
            .submit_batch_video_compress(normalized_paths, options)
            .await?;
        Ok(FileOperationResponse {
            success: true,
            message: format!("Video compression task '{}' queued.", task_id),
            data: Some(serde_json::json!({ "task_id": task_id })),
        })
    }
}
