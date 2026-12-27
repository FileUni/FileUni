use crate::vfs::VfsResult;
use crate::vfs::types::{VfsBatchResult, VfsFileInfo, VfsMetadata, VfsPaginationParams};
use async_trait::async_trait;
use bytes::Bytes;
use futures::Stream;
use futures::stream::BoxStream;
use std::cmp::Ordering;
use std::pin::Pin;

fn cmp_optional_utc(
    a: Option<chrono::DateTime<chrono::Utc>>,
    b: Option<chrono::DateTime<chrono::Utc>>,
) -> Ordering {
    match (a, b) {
        (Some(left), Some(right)) => left.cmp(&right),
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}


#[async_trait]
pub trait VfsStorage: Send + Sync {


    async fn read(&self, path: &str) -> VfsResult<(Bytes, VfsFileInfo)>;


    async fn write(&self, path: &str, data: Bytes) -> VfsResult<VfsFileInfo>;

    async fn delete(&self, path: &str) -> VfsResult<VfsFileInfo>;

    async fn list(&self, path: &str) -> VfsResult<Vec<VfsFileInfo>>;

    fn list_stream(&self, path: &str) -> BoxStream<'static, VfsResult<VfsFileInfo>>;

    async fn list_recursive(&self, path: &str) -> VfsResult<Vec<VfsFileInfo>>;

    async fn list_files_paginated(
        &self,
        parent_path: &str,
        page: i64,
        page_size: i64,
    ) -> VfsResult<(Vec<VfsFileInfo>, i64)> {

        let all = self.list(parent_path).await?;
        let total = all.len() as i64;
        let offset = ((page - 1) * page_size) as usize;
        let files = all
            .into_iter()
            .skip(offset)
            .take(page_size as usize)
            .collect();
        Ok((files, total))
    }

    #[allow(clippy::manual_unwrap_or)]
    async fn list_files_paginated_with_sort(
        &self,
        parent_path: &str,
        params: VfsPaginationParams<'_>,
    ) -> VfsResult<(Vec<VfsFileInfo>, i64)> {

        let mut all = self.list(parent_path).await?;

        if let Some(kw) = params.keyword
            && !kw.is_empty()
        {
            let kw_lower = kw.to_lowercase();
            all.retain(|e| {
                e.name.to_lowercase().contains(&kw_lower)
                    || e.path.to_lowercase().contains(&kw_lower)
            });
        }

        if let Some(field) = params.sort_by {
            let order = match params.order {
                Some(order) => order,
                None => "asc",
            };
            let is_desc = order == "desc";
            all.sort_by(|a, b| {
                let cmp = match field {
                    "name" => a.name.cmp(&b.name),
                    "size" => a.size.cmp(&b.size),
                    "modified" => a.modified.cmp(&b.modified),
                    _ => a.name.cmp(&b.name),
                };
                if is_desc { cmp.reverse() } else { cmp }
            });
        }
        let total = all.len() as i64;
        let offset = ((params.page - 1) * params.page_size) as usize;
        let files = all
            .into_iter()
            .skip(offset)
            .take(params.page_size as usize)
            .collect();
        Ok((files, total))
    }

    async fn search_files_paginated(
        &self,
        keyword: &str,
        page: i64,
        page_size: i64,
    ) -> VfsResult<(Vec<VfsFileInfo>, i64)> {

        let all = self.list_recursive("/").await?;
        let keyword_lower = keyword.to_lowercase();
        let filtered: Vec<VfsFileInfo> = all
            .into_iter()
            .filter(|e| e.name.to_lowercase().contains(&keyword_lower))
            .collect();
        let total = filtered.len() as i64;
        let offset = ((page - 1) * page_size) as usize;
        let files = filtered
            .into_iter()
            .skip(offset)
            .take(page_size as usize)
            .collect();
        Ok((files, total))
    }

    async fn list_recycle_bin_paginated(
        &self,
        page: i64,
        page_size: i64,
    ) -> VfsResult<(Vec<VfsFileInfo>, i64)> {

        let all = self.list_trash().await?;
        let total = all.len() as i64;
        let offset = ((page - 1) * page_size) as usize;
        let files = all
            .into_iter()
            .skip(offset)
            .take(page_size as usize)
            .collect();
        Ok((files, total))
    }

    #[allow(clippy::manual_unwrap_or)]
    async fn list_recycle_bin_paginated_with_sort(
        &self,
        params: VfsPaginationParams<'_>,
    ) -> VfsResult<(Vec<VfsFileInfo>, i64)> {

        let mut all = self.list_trash().await?;

        if let Some(kw) = params.keyword
            && !kw.is_empty()
        {
            let kw_lower = kw.to_lowercase();
            all.retain(|e| {
                e.name.to_lowercase().contains(&kw_lower)
                    || e.path.to_lowercase().contains(&kw_lower)
                    || e.original_path
                        .as_ref()
                        .is_some_and(|p| p.to_lowercase().contains(&kw_lower))
            });
        }

        if let Some(field) = params.sort_by {
            let order = match params.order {
                Some(order) => order,
                None => "asc",
            };
            let is_desc = order == "desc";
            all.sort_by(|a, b| {
                let cmp = match field {
                    "name" => a.name.cmp(&b.name),
                    "path" => a.path.cmp(&b.path),
                    "original_path" => a.original_path.as_deref().cmp(&b.original_path.as_deref()),
                    "size" => a.size.cmp(&b.size),
                    "modified" => a.modified.cmp(&b.modified),
                    "trashed_at" => cmp_optional_utc(a.trashed_at, b.trashed_at),
                    _ => cmp_optional_utc(a.trashed_at, b.trashed_at),
                };
                if is_desc { cmp.reverse() } else { cmp }
            });
        }
        let total = all.len() as i64;
        let offset = ((params.page - 1) * params.page_size) as usize;
        let files = all
            .into_iter()
            .skip(offset)
            .take(params.page_size as usize)
            .collect();
        Ok((files, total))
    }

    async fn exists(&self, path: &str) -> VfsResult<bool>;

    async fn stat(&self, path: &str) -> VfsResult<VfsFileInfo>;


    async fn read_stream(
        &self,
        path: &str,
    ) -> VfsResult<(
        Pin<Box<dyn Stream<Item = VfsResult<Bytes>> + Send + Sync>>,
        VfsFileInfo,
    )>;

    async fn read_stream_range(
        &self,
        path: &str,
        range: std::ops::Range<u64>,
    ) -> VfsResult<(
        Pin<Box<dyn Stream<Item = VfsResult<Bytes>> + Send + Sync>>,
        VfsFileInfo,
    )>;

    async fn write_stream(
        &self,
        path: &str,
        stream: BoxStream<'static, VfsResult<Bytes>>,
    ) -> VfsResult<VfsFileInfo>;

    async fn metadata(&self, path: &str) -> VfsResult<VfsMetadata>;

    async fn read_range(&self, path: &str, start: u64, end: u64)
    -> VfsResult<(Bytes, VfsFileInfo)>;

    async fn write_at(&self, path: &str, offset: u64, data: Bytes) -> VfsResult<VfsFileInfo>;

    async fn set_times(
        &self,
        path: &str,
        atime: Option<u64>,
        mtime: Option<u64>,
    ) -> VfsResult<VfsFileInfo>;

    async fn check_quota(&self, additional_size: i64) -> VfsResult<()>;

    async fn get_quota(&self) -> VfsResult<(u64, Option<u64>)>;

    async fn create_dir(&self, path: &str) -> VfsResult<VfsFileInfo>;
    async fn create_dir_all(&self, path: &str) -> VfsResult<VfsFileInfo>;
    async fn move_file(&self, src: &str, dst: &str) -> VfsResult<VfsFileInfo>;
    async fn copy_file(&self, src: &str, dst: &str) -> VfsResult<VfsFileInfo>;
    async fn canonicalize_path(&self, path: &str) -> VfsResult<String>;

    async fn get_unique_path(&self, path: &str) -> VfsResult<String> {
        let mut current_path = path.to_string();
        if !self.exists(&current_path).await? {
            return Ok(current_path);
        }
        let p = std::path::Path::new(path);
        let parent = if let Some(parent) = p.parent() {
            parent
        } else {
            std::path::Path::new("/")
        }
        .to_string_lossy()
        .into_owned();
        let stem = if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
            stem.to_string()
        } else {
            "file".to_string()
        };
        let extension = if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
            format!(".{}", ext)
        } else {
            String::new()
        };
        let mut counter = 1;
        while self.exists(&current_path).await? {
            let new_name = format!("{}_{}{}", stem, counter, extension);
            current_path = format!("{}/{}", parent.trim_end_matches('/'), new_name);
            counter += 1;
            if counter > 100 {
                break;
            }
        }
        Ok(current_path)
    }

    async fn batch_remove(&self, paths: &[String]) -> VfsResult<VfsBatchResult>;
    async fn batch_move(&self, src_paths: &[String], dst_dir: &str) -> VfsResult<VfsBatchResult>;


    async fn compress(
        &self,
        source_path: &str,
        target_path: &str,
        user_id: &str,
        password: Option<&str>,
        encrypt_filenames: bool,
    ) -> VfsResult<VfsFileInfo>;

    async fn decompress(
        &self,
        archive_path: &str,
        target_dir: &str,
        user_id: &str,
        overwrite: bool,
        password: Option<&str>,
    ) -> VfsResult<VfsFileInfo>;

    async fn create_temp_file_for_upload(
        &self,
    ) -> VfsResult<(std::path::PathBuf, crate::utils::VfsTempFileGuard)>;

    fn get_backend_type(&self) -> String;


    fn get_recursive_size(&self, path: &str)
    -> futures::future::BoxFuture<'static, VfsResult<i64>>;

    async fn set_favorite(&self, path: &str, color: i32) -> VfsResult<VfsFileInfo>;

    async fn list_favorites(&self, color_filter: Option<i32>) -> VfsResult<Vec<VfsFileInfo>>;

    #[allow(clippy::manual_unwrap_or)]
    async fn list_favorites_paginated(
        &self,
        params: VfsPaginationParams<'_>,
        color_filter: Option<i32>,
    ) -> VfsResult<(Vec<VfsFileInfo>, i64)> {
        let mut all = self.list_favorites(color_filter).await?;

        if let Some(kw) = params.keyword
            && !kw.is_empty()
        {
            let kw_lower = kw.to_lowercase();
            all.retain(|e| {
                e.name.to_lowercase().contains(&kw_lower)
                    || e.path.to_lowercase().contains(&kw_lower)
            });
        }

        if let Some(field) = params.sort_by {
            let order = match params.order {
                Some(order) => order,
                None => "asc",
            };
            let is_desc = order == "desc";
            all.sort_by(|a, b| {
                let cmp = match field {
                    "name" => a.name.cmp(&b.name),
                    "size" => a.size.cmp(&b.size),
                    "modified" => a.modified.cmp(&b.modified),
                    _ => a.name.cmp(&b.name),
                };
                if is_desc { cmp.reverse() } else { cmp }
            });
        }
        let total = all.len() as i64;
        let offset = ((params.page - 1) * params.page_size) as usize;
        let files = all
            .into_iter()
            .skip(offset)
            .take(params.page_size as usize)
            .collect();
        Ok((files, total))
    }


    async fn move_to_trash(&self, path: &str) -> VfsResult<VfsFileInfo>;

    async fn restore_from_trash(&self, path: &str) -> VfsResult<VfsFileInfo>;

    async fn list_trash(&self) -> VfsResult<Vec<VfsFileInfo>>;


    async fn sync_index(&self, path: &str) -> VfsResult<Vec<VfsFileInfo>>;


    async fn migrate_storage(&self, path: &str, target_storage_id: &str) -> VfsResult<VfsFileInfo>;

    async fn submit_batch_move(
        &self,
        _src_paths: Vec<String>,
        _dst_dir: String,
    ) -> VfsResult<String> {
        Err(crate::vfs::error::VfsError::Internal(
            "Persistent tasks not supported by this storage backend".to_string(),
        ))
    }
    async fn submit_batch_copy(
        &self,
        _src_paths: Vec<String>,
        _dst_dir: String,
    ) -> VfsResult<String> {
        Err(crate::vfs::error::VfsError::Internal(
            "Persistent tasks not supported by this storage backend".to_string(),
        ))
    }
    async fn submit_batch_delete(&self, _paths: Vec<String>) -> VfsResult<String> {
        Err(crate::vfs::error::VfsError::Internal(
            "Persistent tasks not supported by this storage backend".to_string(),
        ))
    }
    async fn submit_batch_compress(
        &self,
        _paths: Vec<String>,
        _archive_name: String,
        _options: crate::utils::CompressionOptions,
        _delete_source: bool,
    ) -> VfsResult<String> {
        Err(crate::vfs::error::VfsError::Internal(
            "Persistent tasks not supported by this storage backend".to_string(),
        ))
    }
    async fn submit_batch_decompress(
        &self,
        _paths: Vec<String>,
        _output_dir: String,
        _options: crate::utils::DecompressionOptions,
        _delete_archive: bool,
    ) -> VfsResult<String> {
        Err(crate::vfs::error::VfsError::Internal(
            "Persistent tasks not supported by this storage backend".to_string(),
        ))
    }
    async fn submit_batch_video_compress(
        &self,
        _paths: Vec<String>,
        _options: crate::utils::VideoCompressionOptions,
    ) -> VfsResult<String> {
        Err(crate::vfs::error::VfsError::Internal(
            "Persistent tasks not supported by this storage backend".to_string(),
        ))
    }
}
