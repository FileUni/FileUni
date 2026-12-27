use crate::error::VfsErrorToSftpStatus;
use crate::handlers::{Handle, SftpChannelHandler};
use bytes::Bytes;
use futures::stream;
use russh_sftp::protocol::{OpenFlags, StatusCode};
use std::sync::atomic::Ordering;
impl SftpChannelHandler {
    #[inline]
    fn readdir_batch_size() -> usize {
        match yh_config_infra::utils::current_hardware_profile() {
            "low_memory" => 32,
            "throughput" => 256,
            _ => 100,
        }
    }

    fn resolve_read_window(file_size: u64, offset: u64, len: u32) -> Option<(u64, u64)> {
        if offset >= file_size {
            return None;
        }

        let end = offset.saturating_add(len as u64).min(file_size);
        if end <= offset {
            None
        } else {
            Some((offset, end))
        }
    }


    pub async fn handle_open(&self, path: &str, flags: OpenFlags) -> (StatusCode, u32) {
        let path_str = self.resolve_path(path).await;
        let existing_info = match self.storage_engine.stat(&path_str).await {
            Ok(info) => Some(info),
            Err(e) => match e.to_sftp_status() {
                StatusCode::NoSuchFile => None,
                status => {
                    yh_console_log::yhlog(
                        "error",
                        &format!("SFTP stat failed for {}: {}", path_str, e),
                    );
                    return (status, 0);
                }
            },
        };

        if flags.contains(OpenFlags::CREATE)
            && flags.contains(OpenFlags::EXCLUDE)
            && existing_info.is_some()
        {
            return (StatusCode::Failure, 0);
        }
        if existing_info.is_none() && !flags.contains(OpenFlags::CREATE) {
            return (StatusCode::NoSuchFile, 0);
        }
        if existing_info.as_ref().is_some_and(|info| info.is_dir) {
            return (StatusCode::Failure, 0);
        }

        if flags.contains(OpenFlags::CREATE)
            && (existing_info.is_none() || flags.contains(OpenFlags::TRUNCATE))
            && self
                .storage_engine
                .write_stream(&path_str, Box::pin(stream::empty::<Result<Bytes, _>>()))
                .await
                .is_err()
        {
            return (StatusCode::Failure, 0);
        }

        let handle_id = self.next_handle.fetch_add(1, Ordering::SeqCst);
        let mut handles = self.handles.lock().await;
        handles.insert(
            handle_id,
            Handle::File {
                path: path_str,
                offset: 0,
            },
        );
        (StatusCode::Ok, handle_id)
    }

    pub async fn handle_read(
        &self,
        handle_id: u32,
        offset: u64,
        len: u32,
    ) -> (StatusCode, Vec<u8>) {
        let path = {
            let handles = self.handles.lock().await;
            match handles.get(&handle_id) {
                Some(Handle::File { path, .. }) => path.clone(),
                _ => return (StatusCode::Failure, Vec::new()),
            }
        };
        let file_size = match self.storage_engine.stat(&path).await {
            Ok(info) => info.size,
            Err(_) => return (StatusCode::Failure, Vec::new()),
        };
        let Some((read_start, read_end)) = Self::resolve_read_window(file_size, offset, len) else {
            return (StatusCode::Eof, Vec::new());
        };
        match self
            .storage_engine
            .read_range(&path, read_start, read_end)
            .await
        {
            Ok((content, _info)) => {
                if content.is_empty() {
                    return (StatusCode::Eof, Vec::new());
                }
                let data = content.to_vec();
                let mut handles = self.handles.lock().await;
                if let Some(Handle::File {
                    offset: current_offset,
                    ..
                }) = handles.get_mut(&handle_id)
                {
                    *current_offset = read_start + data.len() as u64;
                }
                (StatusCode::Ok, data)
            }
            Err(_) => (StatusCode::Failure, Vec::new()),
        }
    }

    pub async fn handle_write(&self, handle_id: u32, offset: u64, data: &[u8]) -> StatusCode {
        let path = {
            let handles = self.handles.lock().await;
            match handles.get(&handle_id) {
                Some(Handle::File { path, .. }) => path.clone(),
                _ => return StatusCode::Failure,
            }
        };
        match self
            .storage_engine
            .write_at(&path, offset, Bytes::copy_from_slice(data))
            .await
        {
            Ok(_info) => {
                let mut handles = self.handles.lock().await;
                if let Some(Handle::File {
                    offset: current_offset,
                    ..
                }) = handles.get_mut(&handle_id)
                {
                    *current_offset = offset + data.len() as u64;
                }
                StatusCode::Ok
            }
            Err(_) => StatusCode::Failure,
        }
    }

    pub async fn handle_close(&self, handle_id: u32) -> StatusCode {
        let mut handles = self.handles.lock().await;
        if handles.remove(&handle_id).is_some() {
            StatusCode::Ok
        } else {
            StatusCode::Failure
        }
    }

    pub async fn handle_opendir(&self, path: &str) -> (StatusCode, u32) {
        let path_str = Self::normalize_path(path);
        match self.storage_engine.list(&path_str).await {
            Ok(entries) => {
                let mut sftp_names = Vec::new();
                for entry in entries {

                    let timestamp = if let Some(modified) = entry.modified {
                        if let Some(dt) = chrono::DateTime::from_timestamp(modified.timestamp(), 0)
                        {
                            dt.timestamp() as u32
                        } else {
                            yh_console_log::yhlog(
                                "warn",
                                "SFTP list timestamp out of range, using explicit 0",
                            );
                            0
                        }
                    } else {
                        0
                    };
                    let attrs = russh_sftp::protocol::FileAttributes {
                        size: Some(entry.size),
                        permissions: Some(if entry.is_dir { 0o40755 } else { 0o100644 }),
                        mtime: Some(timestamp),
                        atime: Some(timestamp),
                        ..Default::default()
                    };


                    sftp_names.push(russh_sftp::protocol::File::new(
                        entry.name.to_string(),
                        attrs,
                    ));
                }
                let handle_id = self.next_handle.fetch_add(1, Ordering::SeqCst);
                let mut handles = self.handles.lock().await;
                handles.insert(
                    handle_id,
                    Handle::Dir {
                        path: path_str,
                        entries: sftp_names,
                    },
                );
                (StatusCode::Ok, handle_id)
            }
            Err(e) => (e.to_sftp_status(), 0),
        }
    }

    pub async fn handle_readdir(
        &self,
        handle_id: u32,
    ) -> (StatusCode, Vec<russh_sftp::protocol::File>) {
        let mut handles = self.handles.lock().await;
        if let Some(Handle::Dir { path: _, entries }) = handles.get_mut(&handle_id) {
            if entries.is_empty() {
                return (StatusCode::Eof, Vec::new());
            }
            let count = std::cmp::min(entries.len(), Self::readdir_batch_size());
            let res = entries.drain(..count).collect();
            (StatusCode::Ok, res)
        } else {
            (StatusCode::Failure, Vec::new())
        }
    }

    pub async fn handle_remove(&self, path: &str) -> StatusCode {
        let path_str = Self::normalize_path(path);
        if self.remove_symlink(&path_str).await {
            return StatusCode::Ok;
        }
        match self.storage_engine.delete(&path_str).await {
            Ok(_info) => StatusCode::Ok,
            Err(e) => e.to_sftp_status(),
        }
    }
    pub async fn handle_rmdir(&self, path: &str) -> StatusCode {
        self.handle_remove(path).await
    }

    pub async fn handle_mkdir(&self, path: &str) -> StatusCode {
        let path_str = Self::normalize_path(path);
        match self.storage_engine.create_dir(&path_str).await {
            Ok(_info) => StatusCode::Ok,
            Err(e) => e.to_sftp_status(),
        }
    }

    pub async fn handle_rename(&self, oldpath: &str, newpath: &str) -> StatusCode {
        let oldpath_str = Self::normalize_path(oldpath);
        let newpath_str = Self::normalize_path(newpath);
        if self.rename_symlink(&oldpath_str, &newpath_str).await {
            return StatusCode::Ok;
        }
        match self
            .storage_engine
            .move_file(&oldpath_str, &newpath_str)
            .await
        {
            Ok(_) => StatusCode::Ok,
            Err(e) => e.to_sftp_status(),
        }
    }

    pub async fn handle_symlink(&self, targetpath: &str, linkpath: &str) -> StatusCode {
        let link = Self::normalize_path(linkpath);
        let target = Self::normalize_path(targetpath);
        if self.storage_engine.stat(&target).await.is_err() {
            return StatusCode::NoSuchFile;
        }
        self.insert_symlink(link, target).await;
        StatusCode::Ok
    }

    pub async fn handle_readlink(&self, path: &str) -> (StatusCode, String) {
        let link = Self::normalize_path(path);
        if let Some(target) = self.get_symlink_target(&link).await {
            (StatusCode::Ok, target)
        } else {
            (StatusCode::NoSuchFile, String::new())
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::handlers::SftpChannelHandler;
    use async_trait::async_trait;
    use bytes::Bytes;
    use futures::{StreamExt, future::BoxFuture, stream, stream::BoxStream};
    use russh_sftp::protocol::{OpenFlags, StatusCode};
    use std::collections::HashMap;
    use std::pin::Pin;
    use std::sync::Arc;
    use tokio::sync::Mutex;
    use yh_filemanager_vfs_storage_hub::vfs::VfsResult;
    use yh_filemanager_vfs_storage_hub::{
        VfsBatchResult, VfsError, VfsFileInfo, VfsMetadata, VfsStorage,
    };

    #[derive(Clone, Default)]
    struct TestStorage {
        files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
        dirs: Arc<Mutex<HashMap<String, VfsFileInfo>>>,
    }

    impl TestStorage {
        fn with_dir(path: &str) -> Self {
            let mut dirs = HashMap::new();
            dirs.insert(path.to_string(), dir_info(path));
            Self {
                files: Arc::default(),
                dirs: Arc::new(Mutex::new(dirs)),
            }
        }
    }

    fn file_info(path: &str, size: u64) -> VfsFileInfo {
        let name = path
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .filter(|segment| !segment.is_empty())
            .unwrap_or("/");
        VfsFileInfo {
            name: Arc::<str>::from(name),
            path: Arc::<str>::from(path),
            is_dir: false,
            size,
            modified: None,
            favorite_color: 0,
            has_active_share: None,
            has_active_direct: None,
            trashed_at: None,
            original_path: None,
        }
    }

    fn dir_info(path: &str) -> VfsFileInfo {
        let mut info = file_info(path, 0);
        info.is_dir = true;
        info
    }

    fn unsupported<T>() -> VfsResult<T> {
        Err(VfsError::Internal(
            "unsupported in test storage".to_string(),
        ))
    }

    #[async_trait]
    impl VfsStorage for TestStorage {
        async fn read(&self, path: &str) -> VfsResult<(Bytes, VfsFileInfo)> {
            let files = self.files.lock().await;
            let Some(content) = files.get(path) else {
                return Err(VfsError::NotFound(path.to_string()));
            };
            Ok((
                Bytes::copy_from_slice(content),
                file_info(path, content.len() as u64),
            ))
        }

        async fn write(&self, path: &str, data: Bytes) -> VfsResult<VfsFileInfo> {
            let mut files = self.files.lock().await;
            files.insert(path.to_string(), data.to_vec());
            Ok(file_info(path, data.len() as u64))
        }

        async fn delete(&self, _path: &str) -> VfsResult<VfsFileInfo> {
            unsupported()
        }

        async fn list(&self, path: &str) -> VfsResult<Vec<VfsFileInfo>> {
            let prefix = if path == "/" {
                "/".to_string()
            } else {
                format!("{}/", path.trim_end_matches('/'))
            };

            let dirs = self.dirs.lock().await;
            let mut entries: Vec<VfsFileInfo> = dirs
                .values()
                .filter(|info| info.path.as_ref() != path)
                .filter(|info| {
                    let full_path = info.path.as_ref();
                    full_path.starts_with(&prefix) && !full_path[prefix.len()..].contains('/')
                })
                .cloned()
                .collect();
            drop(dirs);

            let files = self.files.lock().await;
            entries.extend(files.iter().filter_map(|(full_path, content)| {
                if !full_path.starts_with(&prefix) {
                    return None;
                }
                let rest = &full_path[prefix.len()..];
                if rest.contains('/') {
                    return None;
                }
                Some(file_info(full_path, content.len() as u64))
            }));
            Ok(entries)
        }

        fn list_stream(&self, _path: &str) -> BoxStream<'static, VfsResult<VfsFileInfo>> {
            stream::empty().boxed()
        }

        async fn list_recursive(&self, _path: &str) -> VfsResult<Vec<VfsFileInfo>> {
            Ok(Vec::new())
        }

        async fn exists(&self, path: &str) -> VfsResult<bool> {
            let files = self.files.lock().await;
            if files.contains_key(path) {
                return Ok(true);
            }
            let dirs = self.dirs.lock().await;
            Ok(dirs.contains_key(path))
        }

        async fn stat(&self, path: &str) -> VfsResult<VfsFileInfo> {
            let files = self.files.lock().await;
            if let Some(content) = files.get(path) {
                return Ok(file_info(path, content.len() as u64));
            }
            drop(files);
            let dirs = self.dirs.lock().await;
            dirs.get(path)
                .cloned()
                .ok_or_else(|| VfsError::NotFound(path.to_string()))
        }

        async fn read_stream(
            &self,
            _path: &str,
        ) -> VfsResult<(
            Pin<Box<dyn futures::Stream<Item = VfsResult<Bytes>> + Send + Sync>>,
            VfsFileInfo,
        )> {
            unsupported()
        }

        async fn read_stream_range(
            &self,
            _path: &str,
            _range: std::ops::Range<u64>,
        ) -> VfsResult<(
            Pin<Box<dyn futures::Stream<Item = VfsResult<Bytes>> + Send + Sync>>,
            VfsFileInfo,
        )> {
            unsupported()
        }

        async fn write_stream(
            &self,
            path: &str,
            mut stream: BoxStream<'static, VfsResult<Bytes>>,
        ) -> VfsResult<VfsFileInfo> {
            let mut buffer = Vec::new();
            while let Some(chunk) = stream.next().await {
                let chunk = chunk?;
                buffer.extend_from_slice(chunk.as_ref());
            }
            let mut files = self.files.lock().await;
            files.insert(path.to_string(), buffer.clone());
            Ok(file_info(path, buffer.len() as u64))
        }

        async fn metadata(&self, path: &str) -> VfsResult<VfsMetadata> {
            let info = self.stat(path).await?;
            Ok(VfsMetadata {
                path: info.path,
                is_dir: info.is_dir,
                size: info.size,
                modified: info.modified,
                content_type: None,
                etag: None,
            })
        }

        async fn read_range(
            &self,
            path: &str,
            start: u64,
            end: u64,
        ) -> VfsResult<(Bytes, VfsFileInfo)> {
            let (content, info) = self.read(path).await?;
            let start = start as usize;
            let end = end as usize;
            Ok((content.slice(start..end), info))
        }

        async fn write_at(&self, path: &str, offset: u64, data: Bytes) -> VfsResult<VfsFileInfo> {
            let mut files = self.files.lock().await;
            let content = files.entry(path.to_string()).or_default();
            let offset = offset as usize;
            if content.len() < offset {
                content.resize(offset, 0);
            }
            if content.len() < offset + data.len() {
                content.resize(offset + data.len(), 0);
            }
            content[offset..offset + data.len()].copy_from_slice(&data);
            Ok(file_info(path, content.len() as u64))
        }

        async fn set_times(
            &self,
            path: &str,
            _atime: Option<u64>,
            _mtime: Option<u64>,
        ) -> VfsResult<VfsFileInfo> {
            self.stat(path).await
        }

        async fn check_quota(&self, _additional_size: i64) -> VfsResult<()> {
            Ok(())
        }

        async fn get_quota(&self) -> VfsResult<(u64, Option<u64>)> {
            Ok((0, None))
        }

        async fn create_dir(&self, path: &str) -> VfsResult<VfsFileInfo> {
            let info = dir_info(path);
            self.dirs
                .lock()
                .await
                .insert(path.to_string(), info.clone());
            Ok(info)
        }

        async fn create_dir_all(&self, path: &str) -> VfsResult<VfsFileInfo> {
            self.create_dir(path).await
        }

        async fn move_file(&self, _src: &str, _dst: &str) -> VfsResult<VfsFileInfo> {
            unsupported()
        }

        async fn copy_file(&self, _src: &str, _dst: &str) -> VfsResult<VfsFileInfo> {
            unsupported()
        }

        async fn canonicalize_path(&self, path: &str) -> VfsResult<String> {
            Ok(path.to_string())
        }

        async fn batch_remove(&self, _paths: &[String]) -> VfsResult<VfsBatchResult> {
            unsupported()
        }

        async fn batch_move(
            &self,
            _src_paths: &[String],
            _dst_dir: &str,
        ) -> VfsResult<VfsBatchResult> {
            unsupported()
        }

        async fn compress(
            &self,
            _source_path: &str,
            _target_path: &str,
            _user_id: &str,
            _password: Option<&str>,
            _encrypt_filenames: bool,
        ) -> VfsResult<VfsFileInfo> {
            unsupported()
        }

        async fn decompress(
            &self,
            _archive_path: &str,
            _target_dir: &str,
            _user_id: &str,
            _overwrite: bool,
            _password: Option<&str>,
        ) -> VfsResult<VfsFileInfo> {
            unsupported()
        }

        async fn create_temp_file_for_upload(
            &self,
        ) -> VfsResult<(
            std::path::PathBuf,
            yh_filemanager_vfs_storage_hub::utils::VfsTempFileGuard,
        )> {
            unsupported()
        }

        fn get_backend_type(&self) -> String {
            "test".to_string()
        }

        fn get_recursive_size(&self, _path: &str) -> BoxFuture<'static, VfsResult<i64>> {
            Box::pin(async { Ok(0) })
        }

        async fn set_favorite(&self, _path: &str, _color: i32) -> VfsResult<VfsFileInfo> {
            unsupported()
        }

        async fn list_favorites(&self, _color_filter: Option<i32>) -> VfsResult<Vec<VfsFileInfo>> {
            Ok(Vec::new())
        }

        async fn move_to_trash(&self, _path: &str) -> VfsResult<VfsFileInfo> {
            unsupported()
        }

        async fn restore_from_trash(&self, _path: &str) -> VfsResult<VfsFileInfo> {
            unsupported()
        }

        async fn list_trash(&self) -> VfsResult<Vec<VfsFileInfo>> {
            Ok(Vec::new())
        }

        async fn sync_index(&self, _path: &str) -> VfsResult<Vec<VfsFileInfo>> {
            Ok(Vec::new())
        }

        async fn migrate_storage(
            &self,
            _path: &str,
            _target_storage_id: &str,
        ) -> VfsResult<VfsFileInfo> {
            unsupported()
        }
    }

    #[test]
    fn resolve_read_window_clamps_to_file_size() {
        assert_eq!(
            SftpChannelHandler::resolve_read_window(21, 0, 32 * 1024),
            Some((0, 21))
        );
    }

    #[test]
    fn resolve_read_window_returns_eof_past_end() {
        assert_eq!(SftpChannelHandler::resolve_read_window(21, 21, 1024), None);
        assert_eq!(SftpChannelHandler::resolve_read_window(21, 30, 1024), None);
    }

    #[tokio::test]
    async fn opendir_formats_directory_longname_for_clients() {
        let storage = Arc::new(TestStorage::with_dir("/"));
        storage
            .create_dir("/debug-suite")
            .await
            .expect("dir should exist");
        let handler = SftpChannelHandler::new(storage);

        let (status, handle_id) = handler.handle_opendir("/").await;
        assert_eq!(status, StatusCode::Ok);

        let (status, names) = handler.handle_readdir(handle_id).await;
        assert_eq!(status, StatusCode::Ok);
        let entry = names
            .into_iter()
            .find(|entry| entry.filename == "debug-suite")
            .expect("debug-suite entry should exist");

        assert!(entry.attrs.is_dir());
        assert!(entry.longname.starts_with('d'));
    }

    #[tokio::test]
    async fn open_rejects_directory_handles() {
        let storage = Arc::new(TestStorage::with_dir("/debug-suite"));
        let handler = SftpChannelHandler::new(storage);

        let (status, handle_id) = handler.handle_open("/debug-suite", OpenFlags::READ).await;

        assert_eq!(status, StatusCode::Failure);
        assert_eq!(handle_id, 0);
    }

    #[tokio::test]
    async fn open_create_materializes_zero_byte_file() {
        let storage = Arc::new(TestStorage::default());
        let handler = SftpChannelHandler::new(storage.clone());

        let (status, handle_id) = handler
            .handle_open("/empty.txt", OpenFlags::CREATE | OpenFlags::WRITE)
            .await;

        assert_eq!(status, StatusCode::Ok);
        assert!(handle_id > 0);
        let info = storage.stat("/empty.txt").await.expect("file should exist");
        assert!(!info.is_dir);
        assert_eq!(info.size, 0);
    }
}
