use crate::services::types::{FileManagerService, FileOperationResponse};
use crate::services::utils::vfs_info_to_file_info;
use bytes::Bytes;
use futures::stream::BoxStream;
use futures::{StreamExt, stream::try_unfold};
use std::path::Path;
use yh_api_middlewares::request_context::RequestContext;

pub(crate) fn upload_size_limit_message(max_size: u64) -> String {
    format!("Upload size exceeds limit {}", max_size)
}

pub(crate) fn limit_io_stream_by_bytes(
    stream: BoxStream<'static, Result<Bytes, std::io::Error>>,
    max_size: u64,
) -> BoxStream<'static, Result<Bytes, std::io::Error>> {
    Box::pin(try_unfold(
        (stream, 0_u64),
        move |(mut stream, seen)| async move {
            match stream.next().await {
                Some(Ok(bytes)) => {
                    let next_seen = seen.saturating_add(bytes.len() as u64);
                    if next_seen > max_size {
                        Err(std::io::Error::other(upload_size_limit_message(max_size)))
                    } else {
                        Ok(Some((bytes, (stream, next_seen))))
                    }
                }
                Some(Err(err)) => Err(err),
                None => Ok(None),
            }
        },
    ))
}

impl FileManagerService {

    pub async fn upload_file_stream(
        &self,
        context: &RequestContext,
        target_path: &str,
        stream: BoxStream<'static, Result<Bytes, std::io::Error>>,
        file_size: u64,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let user_id = context.user_id.as_ref().ok_or("User not authenticated")?;
        let role_id = if let Some(info) = &context.user_info {
            info.role_id.to_string()
        } else {
            let uc_manager = yh_config_infra::config_require_manager!(
                yh_user_center::config::get_user_center_config_manager(),
                "user_center"
            );
            let arc = uc_manager.get_config_arc();
            let read = arc.read().await;
            read.user_center.get_default_role_id().to_string()
        };
        let storage = self.get_storage_by_id(user_id, &role_id).await?;
        let max_size = self.get_max_upload_file_size().await;
        if file_size > 0 && file_size > max_size {
            return Ok(FileOperationResponse {
                success: false,
                message: format!("File size {} exceeds limit {}", file_size, max_size),
                data: None,
            });
        }
        let mut logical_path_str = crate::utils::normalize_logical_path(target_path);
        if storage.exists(&logical_path_str).await? {
            let parent = Path::new(&logical_path_str)
                .parent()
                .unwrap_or_else(|| Path::new("/"))
                .to_path_buf();
            let stem = Path::new(&logical_path_str)
                .file_stem()
                .and_then(|s| s.to_str())
                .map_or("file", |v| v)
                .to_string();
            let extension = match Path::new(&logical_path_str)
                .extension()
                .and_then(|e| e.to_str())
            {
                Some(v) => format!(".{}", v),
                None => String::new(),
            };
            let mut counter = 1;
            while storage.exists(&logical_path_str).await? {
                let new_name = format!("{}_{}{}", stem, counter, extension);
                logical_path_str = format!(
                    "{}/{}",
                    parent.to_string_lossy().trim_end_matches('/'),
                    new_name
                );
                counter += 1;
                if counter > 100 {
                    break;
                }
            }
        }
        if let Some(parent) = Path::new(&logical_path_str).parent() {
            let parent_str = parent.to_string_lossy();
            if !parent_str.is_empty() && parent_str != "/" && !storage.exists(&parent_str).await? {
                storage.create_dir_all(&parent_str).await?;
            }
        }
        let limited_stream = limit_io_stream_by_bytes(stream, max_size);
        let vfs_stream = limited_stream.map(|r| {
            r.map_err(|e| yh_filemanager_vfs_storage_hub::vfs::VfsError::Internal(e.to_string()))
        });
        let info = storage
            .write_stream(&logical_path_str, Box::pin(vfs_stream))
            .await?;
        Ok(FileOperationResponse {
            success: true,
            message: "File uploaded successfully".to_string(),
            data: Some(serde_json::to_value(vfs_info_to_file_info(info))?),
        })
    }

    pub async fn download_file(
        &self,
        context: &RequestContext,
        file_path: &str,
    ) -> Result<(Bytes, String, String), Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let logical_path_str = crate::utils::normalize_logical_path(file_path);
        let info = storage.stat(&logical_path_str).await?;

        if info.size > 50 * 1024 * 1024 {
            return Err("File too large for direct download. Use stream instead.".into());
        }

        let (file_data, _info) = storage.read(&logical_path_str).await?;
        let filename = Path::new(&logical_path_str)
            .file_name()
            .and_then(|n| n.to_str())
            .map_or("download", |v| v)
            .to_string();
        let mime_type = self.guess_mime_type(Path::new(&logical_path_str));
        Ok((file_data, filename, mime_type))
    }

    pub fn guess_mime_type(&self, file_path: &Path) -> String {
        crate::utils::get_mime_type(file_path)
    }
    pub async fn download_file_stream(
        &self,
        context: &RequestContext,
        file_path: &str,
        range_value: Option<&str>,
    ) -> Result<(Bytes, String, String, Option<(u64, u64)>, u64), Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let logical_path_str = crate::utils::normalize_logical_path(file_path);
        let info = storage.stat(&logical_path_str).await?;
        if info.is_dir {
            return Err("Cannot download directory".into());
        }
        let file_size = info.size;
        let (start, end) = if let Some(range) = range_value {
            crate::utils::parse_range_header(range, file_size)?
        } else {
            Some((0, file_size.saturating_sub(1)))
        }
        .ok_or("Invalid range")?;
        if start >= file_size || end >= file_size || start > end {
            return Err("Invalid range request".into());
        }

        let (file_data, _info) = storage.read_range(&logical_path_str, start, end).await?;
        let filename = Path::new(&logical_path_str)
            .file_name()
            .and_then(|n| n.to_str())
            .map_or("download", |v| v)
            .to_string();
        let mime_type = self.guess_mime_type(Path::new(&logical_path_str));
        Ok((
            file_data,
            filename,
            mime_type,
            Some((start, end)),
            file_size,
        ))
    }

    pub async fn get_content_stream_by_absolute_path_with_user(
        &self,
        user_id: &str,
        role_id: &str,
        file_path: &str,
    ) -> Result<
        (
            BoxStream<'static, Result<Bytes, std::io::Error>>,
            String,
            yh_filemanager_vfs_storage_hub::vfs::VfsFileInfo,
        ),
        Box<dyn std::error::Error>,
    > {
        let storage = self.get_storage_by_id(user_id, role_id).await?;
        let logical_path_str = crate::utils::normalize_logical_path(file_path);

        let (stream, info) = storage.read_stream(&logical_path_str).await?;
        let mime_type = self.guess_mime_type(Path::new(&logical_path_str));
        let converted_stream =
            Box::pin(stream.map(|r| r.map_err(|e| std::io::Error::other(e.to_string()))));
        Ok((converted_stream, mime_type, info))
    }

    pub async fn get_content_stream_range_by_absolute_path_with_user(
        &self,
        user_id: &str,
        role_id: &str,
        file_path: &str,
        range_value: &str,
    ) -> Result<
        (
            BoxStream<'static, Result<Bytes, std::io::Error>>,
            String,
            u64,
            u64,
            u64,
        ),
        Box<dyn std::error::Error>,
    > {
        let storage = self.get_storage_by_id(user_id, role_id).await?;
        let logical_path_str = crate::utils::normalize_logical_path(file_path);

        let info = storage.stat(&logical_path_str).await?;
        let file_size = info.size;

        let (start, end) =
            crate::utils::parse_range_header(range_value, file_size)?.ok_or("Invalid range")?;

        let (stream, _info) = storage
            .read_stream_range(&logical_path_str, start..(end + 1))
            .await?;
        let mime_type = self.guess_mime_type(Path::new(&logical_path_str));
        let converted_stream =
            Box::pin(stream.map(|r| r.map_err(|e| std::io::Error::other(e.to_string()))));
        Ok((converted_stream, mime_type, start, end, file_size))
    }

    pub async fn compress_and_download_stream(
        &self,
        user_id: &str,
        role_id: &str,
        file_path: &str,
        format_str: &str,
    ) -> Result<
        (BoxStream<'static, Result<Bytes, std::io::Error>>, String),
        Box<dyn std::error::Error>,
    > {
        use yh_external_process_manager::get_global_manager;
        use yh_filemanager_vfs_storage_hub::utils::compression::{
            CompressionFormat, stream_compress_reader,
        };
        let manager = yh_config_infra::config_require_manager!(
            get_global_manager(),
            "external_process_manager"
        );
        if manager.available_permits() == 0 {
            return Err("System busy: process queue is full. Please try again later or use background compression.".into());
        }
        let storage = self.get_storage_by_id(user_id, role_id).await?;
        let logical_path = crate::utils::normalize_logical_path(file_path);
        let format = match format_str.to_lowercase().as_str() {
            "7z" => CompressionFormat::SevenZip,
            _ => CompressionFormat::Zip,
        };
        let reader = stream_compress_reader(storage, logical_path, format).await?;
        let mime_type = match format {
            CompressionFormat::SevenZip => "application/x-7z-compressed",
            _ => "application/zip",
        };
        use tokio_util::io::ReaderStream;
        let stream = ReaderStream::new(reader);
        let converted_stream =
            Box::pin(stream.map(|res| res.map_err(|e| std::io::Error::other(e.to_string()))));
        Ok((converted_stream, mime_type.to_string()))
    }
    pub async fn get_content_by_id(
        &self,
        user_id: &str,
        role_id: &str,
        file_path: &str,
        mode: &str,
        range_value: Option<&str>,
    ) -> Result<(Bytes, String), Box<dyn std::error::Error>> {
        let storage = self.get_storage_by_id(user_id, role_id).await?;
        let logical_path_str = crate::utils::normalize_logical_path(file_path);
        let info = storage.stat(&logical_path_str).await?;
        if info.size > 10 * 1024 * 1024 {

            return Err("File too large for content view. Use download instead.".into());
        }
        match mode {
            "binary" => {
                if let Some(range) = range_value {
                    let info = storage.stat(&logical_path_str).await?;
                    let (start, end) = crate::utils::parse_range_header(range, info.size)?
                        .ok_or("Invalid range")?;
                    let (file_data, _) = storage.read_range(&logical_path_str, start, end).await?;
                    let mime_type = self.guess_mime_type(Path::new(&logical_path_str));
                    Ok((file_data, mime_type))
                } else {
                    let (file_data, _) = storage.read(&logical_path_str).await?;
                    let mime_type = self.guess_mime_type(Path::new(&logical_path_str));
                    Ok((file_data, mime_type))
                }
            }
            "text" => {
                let (file_data, _) = storage.read(&logical_path_str).await?;
                Ok((file_data, "text/plain".to_string()))
            }
            _ => Err("Invalid mode. Use 'binary' or 'text'".into()),
        }
    }
}
