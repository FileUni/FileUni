use crate::services::types::{FileManagerService, FileOperationResponse};
use crate::services::utils::vfs_info_to_file_info;
use base64::Engine;
use bytes::Bytes;
use std::sync::Arc;
use yh_api_middlewares::request_context::RequestContext;
impl FileManagerService {

    pub async fn create_file(
        &self,
        context: &RequestContext,
        file_path: &str,
        content: &str,
        is_base64: bool,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let logical_path_str = if file_path.starts_with('/') {
            file_path.to_string()
        } else {
            format!("/{}", file_path)
        };
        let file_name = logical_path_str.split('/').next_back().map_or("", |v| v);
        if file_name.starts_with('.')
            && (file_name == ".deleted" || file_name.starts_with(".recycle"))
        {
            return Ok(FileOperationResponse {
                success: false,
                message: "Cannot create system file".to_string(),
                data: None,
            });
        }
        let mut final_path = logical_path_str.to_owned();
        if storage.exists(&logical_path_str).await? {
            let (parent, filename) = match logical_path_str.rsplit_once('/') {
                Some((p, f)) => (p, f),
                None => ("", logical_path_str.as_str()),
            };
            let (base_name, extension) = match filename.rsplit_once('.') {
                Some((base, ext)) if !base.is_empty() => (base, format!(".{}", ext)),
                _ => (filename, String::new()),
            };
            let mut counter = 1;
            while storage.exists(&final_path).await? {
                let new_name = format!("{}_{}{}", base_name, counter, extension);
                final_path = if parent.is_empty() {
                    format!("/{}", new_name)
                } else {
                    format!("{}/{}", parent, new_name)
                };
                counter += 1;
                if counter > 100 {
                    break;
                }
            }
        }

        let data = if is_base64 {
            use base64::{Engine as _, engine::general_purpose};
            general_purpose::STANDARD
                .decode(content)
                .map_err(|e| format!("Invalid base64 content: {}", e))?
        } else {
            content.as_bytes().to_vec()
        };

        let user_id = context.user_id.as_deref().map_or("unknown", |v| v);
        let audit_id = self
            .journal_logger
            .log_start_simple(user_id, "CREATE", &*final_path, None::<Arc<str>>)
            .await?;
        match storage.write(&final_path, Bytes::from(data)).await {
            Ok(info) => {
                let _ = self.journal_logger.log_finish(audit_id, true, None).await;
                yh_console_log::yhlog(
                    "info",
                    &format!("Successfully created file: {}", final_path),
                );
                Ok(FileOperationResponse {
                    success: true,
                    message: "File created successfully".to_string(),
                    data: Some(serde_json::to_value(vfs_info_to_file_info(info))?),
                })
            }
            Err(e) => {
                let _ = self
                    .journal_logger
                    .log_finish(audit_id, false, Some(e.to_string()))
                    .await;
                Err(e.into())
            }
        }
    }

    pub async fn create_directory(
        &self,
        context: &RequestContext,
        dir_path: &str,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let user_id = context.user_id.as_deref().map_or("unknown", |v| v);
        let logical_path_str = if dir_path.starts_with('/') {
            dir_path.to_string()
        } else {
            format!("/{}", dir_path)
        };
        let mut final_path = logical_path_str.to_owned();
        if storage.exists(&logical_path_str).await? {
            let (parent, dir_name) = match logical_path_str.rsplit_once('/') {
                Some((p, n)) => (p, n),
                None => ("", logical_path_str.as_str()),
            };
            let mut counter = 1;
            while storage.exists(&final_path).await? {
                let new_name = format!("{}_{}", dir_name, counter);
                final_path = if parent.is_empty() {
                    format!("/{}", new_name)
                } else {
                    format!("{}/{}", parent, new_name)
                };
                counter += 1;
                if counter > 100 {
                    break;
                }
            }
        }
        let audit_id = self
            .journal_logger
            .log_start_simple(user_id, "MKDIR", &*final_path, None::<Arc<str>>)
            .await?;

        match storage.create_dir_all(&final_path).await {
            Ok(info) => {
                let _ = self.journal_logger.log_finish(audit_id, true, None).await;
                yh_console_log::yhlog(
                    "info",
                    &format!("Successfully created directory: {}", final_path),
                );
                Ok(FileOperationResponse {
                    success: true,
                    message: "Directory created successfully".to_string(),
                    data: Some(serde_json::to_value(vfs_info_to_file_info(info))?),
                })
            }
            Err(e) => {
                let _ = self
                    .journal_logger
                    .log_finish(audit_id, false, Some(e.to_string()))
                    .await;
                Err(e.into())
            }
        }
    }

    pub async fn update_file_content(
        &self,
        context: &RequestContext,
        file_path: &str,
        content: &str,
        is_base64: bool,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let logical_path_str = if file_path.starts_with('/') {
            file_path.to_string()
        } else {
            format!("/{}", file_path)
        };
        if logical_path_str.contains("/.recycle_bin/") || logical_path_str.ends_with("/.recycle_bin") {
            return Err("Access denied: Cannot edit files in recycle bin".into());
        }
        let storage = self.get_storage_for_user(context).await?;
        let user_id = context.user_id.as_deref().map_or("unknown", |v| v);
        let audit_id = self
            .journal_logger
            .log_start_simple(user_id, "UPDATE", &*logical_path_str, None::<Arc<str>>)
            .await?;
        let content_bytes = if is_base64 {
            if content.is_empty() {
                return Err("Base64 content is empty".into());
            }
            base64::engine::general_purpose::STANDARD
                .decode(content)
                .map_err(|e| format!("Base64 decode failed: {}", e))?
        } else {
            content.as_bytes().to_vec()
        };

        match storage
            .write(&logical_path_str, Bytes::from(content_bytes))
            .await
        {
            Ok(info) => {
                let _ = self
                    .remove_thumbnail_by_path(storage, &logical_path_str)
                    .await;
                let _ = self.journal_logger.log_finish(audit_id, true, None).await;
                Ok(FileOperationResponse {
                    success: true,
                    message: "File updated successfully".to_string(),
                    data: Some(serde_json::to_value(vfs_info_to_file_info(info))?),
                })
            }
            Err(e) => {
                let _ = self
                    .journal_logger
                    .log_finish(audit_id, false, Some(e.to_string()))
                    .await;
                Err(e.into())
            }
        }
    }
}
