use crate::services::types::{FileManagerService, FileOperationResponse};
use crate::services::utils::vfs_info_to_file_info;
use futures::stream::{self, StreamExt};
use serde_json::json;
use std::sync::Arc;
use yh_api_middlewares::request_context::RequestContext;
use yh_filemanager_vfs_storage_hub::vfs::{VfsFileInfo, VfsStorage};

fn is_thumbnail_artifact_path(path: &str) -> bool {
    path == "/.fileuni-thumbnail"
        || path == "/.thumbs"
        || path == "/.thumbs_cache"
        || path.contains("/.fileuni-thumbnail/")
        || path.contains("/.thumbs/")
        || path.starts_with("/.thumbs_cache/")
}

fn remap_descendant_path(src_root: &str, dst_root: &str, child_path: &str) -> Option<String> {
    if child_path == src_root {
        return Some(dst_root.to_string());
    }
    let src_prefix = format!("{}/", src_root.trim_end_matches('/'));
    let dst_prefix = format!("{}/", dst_root.trim_end_matches('/'));
    child_path
        .strip_prefix(&src_prefix)
        .map(|suffix| format!("{}{}", dst_prefix, suffix))
}

async fn collect_directory_file_paths(
    storage: &Arc<dyn VfsStorage>,
    dir_path: &str,
) -> anyhow::Result<Vec<String>> {
    let entries = storage.list_recursive(dir_path).await?;
    Ok(entries
        .into_iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| entry.path.to_string())
        .filter(|path| !is_thumbnail_artifact_path(path))
        .collect())
}

async fn collect_thumbnail_cleanup_targets_for_trash_item(
    storage: &Arc<dyn VfsStorage>,
    item: &VfsFileInfo,
) -> anyhow::Result<Vec<String>> {
    let mut targets = Vec::new();
    if let Some(original_path) = item.original_path.as_deref()
        && !item.is_dir
        && !is_thumbnail_artifact_path(original_path)
    {
        targets.push(original_path.to_string());
    }
    if !item.is_dir {
        return Ok(targets);
    }
    if let Some(original_path) = item.original_path.as_deref()
        && !is_thumbnail_artifact_path(original_path)
    {
        targets.push(original_path.to_string());
    }
    for entry in storage.list_recursive(&item.path).await? {
        if entry.is_dir || is_thumbnail_artifact_path(&entry.path) {
            continue;
        }
        if let Some(original_path) = entry.original_path.as_deref()
            && !is_thumbnail_artifact_path(original_path)
        {
            targets.push(original_path.to_string());
        }
    }
    targets.sort();
    targets.dedup();
    Ok(targets)
}

impl FileManagerService {

    pub async fn delete_file(
        &self,
        context: &RequestContext,
        file_path: &str,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let logical_path_str = crate::utils::normalize_logical_path(file_path);
        if self
            .is_path_in_protected_subdir(context, &logical_path_str)
            .await?
        {
            return self
                .delete_permanently_by_path(context, &logical_path_str)
                .await;
        }
        let storage = self.get_storage_for_user(context).await?;
        let info = storage.move_to_trash(&logical_path_str).await?;
        let _ = self
            .remove_thumbnail_by_path(Arc::clone(&storage), &logical_path_str)
            .await;
        yh_console_log::yhlog(
            "info",
            &format!("File moved to trash: {}", logical_path_str),
        );
        Ok(FileOperationResponse {
            success: true,
            message: "Moved to recycle bin".to_string(),
            data: Some(serde_json::to_value(vfs_info_to_file_info(info))?),
        })
    }

    pub async fn restore_file_by_path(
        &self,
        context: &RequestContext,
        file_path: &str,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let logical_path_str = crate::utils::normalize_logical_path(file_path);
        let info = storage.restore_from_trash(&logical_path_str).await?;
        Ok(FileOperationResponse {
            success: true,
            message: "File restored".to_string(),
            data: Some(serde_json::to_value(vfs_info_to_file_info(info))?),
        })
    }

    pub async fn restore_recycle_items_batch(
        &self,
        context: &RequestContext,
        paths: &[String],
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let results = stream::iter(paths.iter().cloned())
            .map(|path| {
                let storage = Arc::clone(&storage);
                async move {
                    match storage.restore_from_trash(&path).await {
                        Ok(_) => Ok(path),
                        Err(err) => Err((path, err.to_string())),
                    }
                }
            })
            .buffer_unordered(8)
            .collect::<Vec<_>>()
            .await;
        let mut restored = Vec::new();
        let mut failed = Vec::new();
        for result in results {
            match result {
                Ok(path) => restored.push(path),
                Err((path, error)) => failed.push(json!({ "path": path, "error": error })),
            }
        }
        let message = if failed.is_empty() {
            format!("Restored {} items", restored.len())
        } else {
            format!(
                "Restored {} items, failed {} items",
                restored.len(),
                failed.len()
            )
        };
        Ok(FileOperationResponse {
            success: failed.is_empty(),
            message,
            data: Some(json!({
                "restored_paths": restored,
                "failed": failed,
            })),
        })
    }

    pub async fn delete_permanently_by_path(
        &self,
        context: &RequestContext,
        file_path: &str,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let logical_path_str = crate::utils::normalize_logical_path(file_path);
        let user_id = context.user_id.as_deref().map_or("unknown", |v| v);
        let audit_id = self
            .journal_logger
            .log_start_simple(user_id, "PERM_DELETE", &*logical_path_str, None::<Arc<str>>)
            .await?;
        match storage.delete(&logical_path_str).await {
            Ok(info) => {
                let _ = self
                    .remove_thumbnail_by_path(Arc::clone(&storage), &logical_path_str)
                    .await;
                let _ = self.journal_logger.log_finish(audit_id, true, None).await;
                Ok(FileOperationResponse {
                    success: true,
                    message: "Permanently deleted".to_string(),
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

    pub async fn delete_permanently_batch(
        &self,
        context: &RequestContext,
        paths: &[String],
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let results = stream::iter(paths.iter().cloned())
            .map(|path| async move {
                match self.delete_permanently_by_path(context, &path).await {
                    Ok(_) => Ok(path),
                    Err(err) => Err((path, err.to_string())),
                }
            })
            .buffer_unordered(4)
            .collect::<Vec<_>>()
            .await;
        let mut deleted = Vec::new();
        let mut failed = Vec::new();
        for result in results {
            match result {
                Ok(path) => deleted.push(path),
                Err((path, error)) => failed.push(json!({ "path": path, "error": error })),
            }
        }
        let message = if failed.is_empty() {
            format!("Permanently deleted {} items", deleted.len())
        } else {
            format!(
                "Permanently deleted {} items, failed {} items",
                deleted.len(),
                failed.len()
            )
        };
        Ok(FileOperationResponse {
            success: failed.is_empty(),
            message,
            data: Some(json!({
                "deleted_paths": deleted,
                "failed": failed,
            })),
        })
    }
    pub async fn clear_recycle_bin(
        &self,
        context: &RequestContext,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let user_id = context.user_id.as_deref().map_or("unknown", |v| v);
        let trash_items = storage.list_trash().await?;
        let count = trash_items.len() as u64;
        let audit_src = format!("{} items", count);
        let audit_id = self
            .journal_logger
            .log_start_simple(
                user_id,
                "CLEAR_RECYCLE",
                audit_src.as_str(),
                None::<Arc<str>>,
            )
            .await?;
        let results = stream::iter(trash_items)
            .map(|item| {
                let storage = Arc::clone(&storage);
                async move {
                    let thumbnail_targets =
                        collect_thumbnail_cleanup_targets_for_trash_item(&storage, &item)
                            .await
                            .unwrap_or_default();
                    match storage.delete(&item.path).await {
                        Ok(_) => Ok((item.path.to_string(), thumbnail_targets)),
                        Err(err) => Err((item.path.to_string(), err.to_string())),
                    }
                }
            })
            .buffer_unordered(8)
            .collect::<Vec<_>>()
            .await;
        let mut deleted = Vec::new();
        let mut failed = Vec::new();
        for result in results {
            match result {
                Ok((path, thumbnail_targets)) => {
                    for target in thumbnail_targets {
                        let _ = self
                            .remove_thumbnail_by_path(Arc::clone(&storage), &target)
                            .await;
                    }
                    deleted.push(path);
                }
                Err((path, error)) => failed.push(json!({ "path": path, "error": error })),
            }
        }
        let _ = self
            .journal_logger
            .log_finish(
                audit_id,
                failed.is_empty(),
                (!failed.is_empty()).then(|| format!("{} items failed", failed.len())),
            )
            .await;
        Ok(json!({
            "total_items": count,
            "deleted_paths": deleted,
            "failed": failed,
        }))
    }
    pub async fn move_file_internally(
        &self,
        context: &RequestContext,
        src_path: &str,
        dest_path: &str,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let user_id = context.user_id.as_deref().map_or("unknown", |v| v);
        let src = crate::utils::normalize_logical_path(src_path);
        let mut dst = crate::utils::normalize_logical_path(dest_path);
        if !storage.exists(&src).await? {
            return Err("Source file not found".into());
        }

        dst = crate::services::utils::get_unique_path(&dst, storage.as_ref()).await?;
        let audit_id = self
            .journal_logger
            .log_start_simple(user_id, "MOVE", &*src, Some(&*dst))
            .await?;
        let directory_thumbnail_sources = if matches!(storage.stat(&src).await, Ok(info) if info.is_dir)
        {
            Some(collect_directory_file_paths(&storage, &src).await?)
        } else {
            None
        };
        match storage.move_file(&src, &dst).await {
            Ok(info) => {
                if info.is_dir {
                    if let Some(src_files) = directory_thumbnail_sources {
                        for src_file in src_files {
                            let Some(dst_file) = remap_descendant_path(&src, &dst, &src_file)
                            else {
                                continue;
                            };
                            let _ = self
                                .move_thumbnail_by_path(Arc::clone(&storage), &src_file, &dst_file)
                                .await;
                        }
                    }
                } else {
                    let _ = self
                        .move_thumbnail_by_path(Arc::clone(&storage), &src, &dst)
                        .await;
                }
                let _ = self.journal_logger.log_finish(audit_id, true, None).await;
                Ok(FileOperationResponse {
                    success: true,
                    message: "File moved successfully".to_string(),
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

    pub async fn rename_file(
        &self,
        context: &RequestContext,
        old_path: &str,
        new_path: &str,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let user_id = context.user_id.as_deref().map_or("unknown", |v| v);
        let logical_old = crate::utils::normalize_logical_path(old_path);
        let logical_new = crate::utils::normalize_logical_path(new_path);
        let audit_id = self
            .journal_logger
            .log_start_simple(user_id, "RENAME", &*logical_old, Some(&*logical_new))
            .await?;
        let directory_thumbnail_sources = if matches!(storage.stat(&logical_old).await, Ok(info) if info.is_dir)
        {
            Some(collect_directory_file_paths(&storage, &logical_old).await?)
        } else {
            None
        };
        match storage.move_file(&logical_old, &logical_new).await {
            Ok(info) => {
                if info.is_dir {
                    if let Some(src_files) = directory_thumbnail_sources {
                        for src_file in src_files {
                            let Some(dst_file) =
                                remap_descendant_path(&logical_old, &logical_new, &src_file)
                            else {
                                continue;
                            };
                            let _ = self
                                .move_thumbnail_by_path(Arc::clone(&storage), &src_file, &dst_file)
                                .await;
                        }
                    }
                } else {
                    let _ = self
                        .move_thumbnail_by_path(Arc::clone(&storage), &logical_old, &logical_new)
                        .await;
                }
                let _ = self.journal_logger.log_finish(audit_id, true, None).await;
                Ok(FileOperationResponse {
                    success: true,
                    message: "Renamed successfully".to_string(),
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

    pub async fn copy_file(
        &self,
        context: &RequestContext,
        source_path: &str,
        dest_path: &str,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let user_id = context.user_id.as_deref().map_or("unknown", |v| v);
        let src = crate::utils::normalize_logical_path(source_path);
        let mut dst = crate::utils::normalize_logical_path(dest_path);

        dst = crate::services::utils::get_unique_path(&dst, storage.as_ref()).await?;
        let audit_id = self
            .journal_logger
            .log_start_simple(user_id, "COPY", &*src, Some(&*dst))
            .await?;
        match storage.copy_file(&src, &dst).await {
            Ok(info) => {
                let _ = self.journal_logger.log_finish(audit_id, true, None).await;
                Ok(FileOperationResponse {
                    success: true,
                    message: "Copied successfully".to_string(),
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
