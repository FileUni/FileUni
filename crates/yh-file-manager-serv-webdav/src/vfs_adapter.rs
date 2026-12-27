use crate::nextcloud::VfsDavPropsProvider;
use bytes::Bytes;
use dav_server::davpath::DavPath;
use dav_server::fs::{
    DavDirEntry, DavFile, DavFileSystem, DavMetaData, DavProp, FsError, FsFuture, FsStream,
};
use futures_util::StreamExt;
use std::fmt::Debug;
use std::io::SeekFrom;
use std::sync::Arc;
use std::time::SystemTime;
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use yh_console_log::yhlog;
use yh_filemanager_vfs_storage_hub::utils::VfsTempFileGuard;
use yh_filemanager_vfs_storage_hub::vfs::{VfsFileInfo, VfsStorage};

fn logical_path(path: &DavPath) -> String {
    let rel = path.as_rel_ospath().to_string_lossy();
    let path = if rel.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", rel)
    };
    if path.contains('%') {
        urlencoding::decode(&path)
            .map(|value| value.into_owned())
            .unwrap_or(path)
    } else {
        path
    }
}


#[derive(Debug, Clone)]
pub struct VfsDavMetaData {
    info: VfsFileInfo,
}
impl DavMetaData for VfsDavMetaData {
    fn len(&self) -> u64 {
        self.info.size
    }
    fn modified(&self) -> dav_server::fs::FsResult<SystemTime> {
        let modified = if let Some(dt) = self.info.modified {
            dt.into()
        } else {
            SystemTime::now()
        };
        Ok(modified)
    }
    fn is_dir(&self) -> bool {
        self.info.is_dir
    }
    fn created(&self) -> dav_server::fs::FsResult<SystemTime> {
        let created = if let Some(dt) = self.info.modified {
            dt.into()
        } else {
            SystemTime::now()
        };
        Ok(created)
    }
}

pub struct VfsDavDirEntry {
    info: VfsFileInfo,
}
impl DavDirEntry for VfsDavDirEntry {
    fn name(&self) -> Vec<u8> {
        self.info.name.as_bytes().to_vec()
    }
    fn metadata(&self) -> FsFuture<'_, Box<dyn DavMetaData>> {
        let md = VfsDavMetaData {
            info: self.info.to_owned(),
        };
        Box::pin(async move { Ok(Box::new(md) as Box<dyn DavMetaData>) })
    }
}

pub struct VfsDavFile {
    path: String,
    storage: Arc<dyn VfsStorage>,
    current_pos: u64,
    staged_file: Option<tokio::fs::File>,
    staged_path: Option<std::path::PathBuf>,
    staged_guard: Option<VfsTempFileGuard>,
    staged_dirty: bool,
    append_mode: bool,
    create_new: bool,
    truncate_on_flush: bool,
}
impl Debug for VfsDavFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VfsDavFile")
            .field("path", &self.path)
            .finish()
    }
}
impl DavFile for VfsDavFile {
    fn read_bytes(&mut self, count: usize) -> FsFuture<'_, Bytes> {
        let start = self.current_pos;
        yhlog(
            "warn",
            &format!(
                "WebDAV read_bytes path={} start={} count={}",
                self.path, start, count
            ),
        );

        let read_count = count.min(8 * 1024 * 1024);
        let end = start + read_count as u64;
        Box::pin(async move {
            let (data, _info) = self
                .storage
                .read_range(&self.path, start, end)
                .await
                .map_err(map_vfs_error_to_fs_error)?;
            let len = data.len() as u64;
            self.current_pos += len;
            Ok(data)
        })
    }
    fn write_buf(&mut self, buf: Box<dyn bytes::Buf + Send>) -> FsFuture<'_, ()> {
        Box::pin(async move {
            self.ensure_staged_writer().await?;
            if self.append_mode {
                let size = self
                    .storage
                    .stat(&self.path)
                    .await
                    .map(|info| info.size)
                    .unwrap_or(0);
                self.current_pos = size;
                if let Some(file) = self.staged_file.as_mut() {
                    file.seek(SeekFrom::Start(size))
                        .await
                        .map_err(|_| FsError::GeneralFailure)?;
                }
                self.append_mode = false;
            }
            let mut buf = buf;
            while buf.has_remaining() {
                let chunk = buf.chunk();
                if chunk.is_empty() {
                    return Err(FsError::GeneralFailure);
                }
                let data = bytes::Bytes::copy_from_slice(chunk);
                let len = data.len();
                buf.advance(len);

                let file = self.staged_file.as_mut().ok_or(FsError::GeneralFailure)?;
                tokio::io::AsyncWriteExt::write_all(file, &data)
                    .await
                    .map_err(|_| FsError::GeneralFailure)?;
                self.current_pos = self
                    .current_pos
                    .checked_add(len as u64)
                    .ok_or(FsError::GeneralFailure)?;
                self.staged_dirty = true;
            }
            Ok(())
        })
    }
    fn write_bytes(&mut self, buf: Bytes) -> FsFuture<'_, ()> {
        Box::pin(async move {
            self.ensure_staged_writer().await?;
            if self.append_mode {
                let size = self
                    .storage
                    .stat(&self.path)
                    .await
                    .map(|info| info.size)
                    .unwrap_or(0);
                self.current_pos = size;
                if let Some(file) = self.staged_file.as_mut() {
                    file.seek(SeekFrom::Start(size))
                        .await
                        .map_err(|_| FsError::GeneralFailure)?;
                }
                self.append_mode = false;
            }
            let file = self.staged_file.as_mut().ok_or(FsError::GeneralFailure)?;
            tokio::io::AsyncWriteExt::write_all(file, &buf)
                .await
                .map_err(|_| FsError::GeneralFailure)?;
            self.current_pos = self
                .current_pos
                .checked_add(buf.len() as u64)
                .ok_or(FsError::GeneralFailure)?;
            self.staged_dirty = true;
            Ok(())
        })
    }
    fn seek(&mut self, pos: SeekFrom) -> FsFuture<'_, u64> {
        let storage = Arc::clone(&self.storage);
        let path = self.path.to_owned();
        let current_pos = self.current_pos;
        Box::pin(async move {
            let new_pos = match pos {
                SeekFrom::Start(s) => s,
                SeekFrom::Current(c) => {
                    if c >= 0 {
                        current_pos
                            .checked_add(c as u64)
                            .ok_or(FsError::GeneralFailure)?
                    } else {
                        current_pos
                            .checked_sub(c.unsigned_abs())
                            .ok_or(FsError::GeneralFailure)?
                    }
                }
                SeekFrom::End(e) => {
                    let info = storage
                        .stat(&path)
                        .await
                        .map_err(map_vfs_error_to_fs_error)?;

                    if e >= 0 {
                        info.size
                            .checked_add(e as u64)
                            .ok_or(FsError::GeneralFailure)?
                    } else {
                        info.size
                            .checked_sub(e.unsigned_abs())
                            .ok_or(FsError::GeneralFailure)?
                    }
                }
            };
            self.current_pos = new_pos;
            Ok(new_pos)
        })
    }
    fn flush(&mut self) -> FsFuture<'_, ()> {
        Box::pin(async move {
            self.flush_staged_if_needed().await?;
            Ok(())
        })
    }
    fn metadata(&mut self) -> FsFuture<'_, Box<dyn DavMetaData>> {
        let path = self.path.to_owned();
        let storage = Arc::clone(&self.storage);
        Box::pin(async move {
            self.flush_staged_if_needed().await?;
            let info = storage
                .stat(&path)
                .await
                .map_err(map_vfs_error_to_fs_error)?;
            Ok(Box::new(VfsDavMetaData { info }) as Box<dyn DavMetaData>)
        })
    }
}

impl VfsDavFile {
    async fn ensure_staged_writer(&mut self) -> dav_server::fs::FsResult<()> {
        if self.staged_file.is_none() {
            let (path, guard) = self
                .storage
                .create_temp_file_for_upload()
                .await
                .map_err(map_vfs_error_to_fs_error)?;
            let mut file = tokio::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&path)
                .await
                .map_err(|_| FsError::GeneralFailure)?;
            file.seek(SeekFrom::Start(self.current_pos))
                .await
                .map_err(|_| FsError::GeneralFailure)?;
            self.staged_path = Some(path);
            self.staged_guard = Some(guard);
            self.staged_file = Some(file);
        }
        Ok(())
    }

    async fn flush_staged_if_needed(&mut self) -> dav_server::fs::FsResult<()> {
        if self.create_new && self.storage.exists(&self.path).await.unwrap_or(false) {
            return Err(FsError::Exists);
        }
        if self.truncate_on_flush {
            if self.storage.exists(&self.path).await.unwrap_or(false) {
                let info = self
                    .storage
                    .stat(&self.path)
                    .await
                    .map_err(map_vfs_error_to_fs_error)?;
                if info.is_dir {
                    return Err(FsError::Forbidden);
                }
                self.storage
                    .delete(&self.path)
                    .await
                    .map_err(map_vfs_error_to_fs_error)?;
            }
            self.truncate_on_flush = false;
        }
        if !self.staged_dirty {
            self.create_new = false;
            return Ok(());
        }
        let mut file = self.staged_file.take().ok_or(FsError::GeneralFailure)?;
        file.flush().await.map_err(|_| FsError::GeneralFailure)?;
        file.seek(SeekFrom::Start(0))
            .await
            .map_err(|_| FsError::GeneralFailure)?;
        let stream = tokio_util::io::ReaderStream::new(file)
            .map(|res: Result<Bytes, std::io::Error>| {
                res.map_err(|_| {
                    yh_filemanager_vfs_storage_hub::VfsError::Internal(
                        "webdav staged read failed".to_string(),
                    )
                })
            })
            .boxed();
        let _ = self
            .storage
            .write_stream(&self.path, Box::pin(stream))
            .await
            .map_err(map_vfs_error_to_fs_error)?;
        self.staged_dirty = false;
        self.staged_file = None;
        self.staged_guard.take();
        self.staged_path.take();
        Ok(())
    }
}

#[derive(Clone)]
pub struct VfsDavFs {
    pub storage: Arc<dyn VfsStorage>,
    pub props_provider: Option<Arc<VfsDavPropsProvider>>,
}
impl DavFileSystem for VfsDavFs {
    fn open<'a>(
        &'a self,
        path: &'a DavPath,
        options: dav_server::fs::OpenOptions,
    ) -> FsFuture<'a, Box<dyn DavFile>> {
        let path_str = logical_path(path);
        let storage = Arc::clone(&self.storage);
        Box::pin(async move {
            yhlog(
                "warn",
                &format!(
                    "WebDAV open path={} write={} create={} create_new={} append={} truncate={}",
                    path_str,
                    options.write,
                    options.create,
                    options.create_new,
                    options.append,
                    options.truncate
                ),
            );
            if options.write {
                let exists = storage
                    .exists(&path_str)
                    .await
                    .map_err(map_vfs_error_to_fs_error)?;
                if options.create_new && exists {
                    return Err(FsError::Exists);
                }
                if !options.create && !exists {
                    return Err(FsError::NotFound);
                }
                if exists {
                    let info = storage
                        .stat(&path_str)
                        .await
                        .map_err(map_vfs_error_to_fs_error)?;
                    if info.is_dir {
                        return Err(FsError::Forbidden);
                    }
                }
            } else {
                let info = storage
                    .stat(&path_str)
                    .await
                    .map_err(map_vfs_error_to_fs_error)?;
                if info.is_dir {
                    return Err(FsError::Forbidden);
                }
            }
            Ok(Box::new(VfsDavFile {
                path: path_str,
                storage,
                current_pos: 0,
                staged_file: None,
                staged_path: None,
                staged_guard: None,
                staged_dirty: false,
                append_mode: options.append,
                create_new: options.create_new,
                truncate_on_flush: options.truncate,
            }) as Box<dyn DavFile>)
        })
    }
    fn read_dir<'a>(
        &'a self,
        path: &'a DavPath,
        _meta: dav_server::fs::ReadDirMeta,
    ) -> FsFuture<'a, FsStream<Box<dyn DavDirEntry>>> {
        let path_str = logical_path(path);
        let storage = Arc::clone(&self.storage);
        Box::pin(async move {


            let entries = storage
                .list(&path_str)
                .await
                .map_err(map_vfs_error_to_fs_error)?;
            let stream = futures_util::stream::iter(
                entries
                    .into_iter()
                    .map(|info| Ok(Box::new(VfsDavDirEntry { info }) as Box<dyn DavDirEntry>)),
            );
            Ok(Box::pin(stream) as FsStream<Box<dyn DavDirEntry>>)
        })
    }
    fn metadata<'a>(&'a self, dav_path: &'a DavPath) -> FsFuture<'a, Box<dyn DavMetaData>> {
        let path_str = logical_path(dav_path);
        let storage = Arc::clone(&self.storage);
        Box::pin(async move {
            yhlog("error", &format!("WebDAV fs.metadata path={}", path_str));
            let info = storage.stat(&path_str).await.map_err(|err| {
                yhlog(
                    "error",
                    &format!("WebDAV fs.metadata error path={} err={err:?}", path_str),
                );
                map_vfs_error_to_fs_error(err)
            })?;
            yhlog(
                "error",
                &format!(
                    "WebDAV fs.metadata ok path={} is_dir={} size={}",
                    path_str, info.is_dir, info.size
                ),
            );
            Ok(Box::new(VfsDavMetaData { info }) as Box<dyn DavMetaData>)
        })
    }
    fn create_dir<'a>(&'a self, path: &'a DavPath) -> FsFuture<'a, ()> {
        let path_str = logical_path(path);
        let storage = Arc::clone(&self.storage);
        Box::pin(async move {
            match storage.create_dir(&path_str).await {
                Ok(_) => Ok(()),
                Err(_) => {
                    if storage
                        .exists(&path_str)
                        .await
                        .map_err(map_vfs_error_to_fs_error)?
                    {
                        Err(FsError::Exists)
                    } else {
                        Err(FsError::Forbidden)
                    }
                }
            }
        })
    }
    fn remove_dir<'a>(&'a self, path: &'a DavPath) -> FsFuture<'a, ()> {
        let path_str = logical_path(path);
        let storage = Arc::clone(&self.storage);
        Box::pin(async move {
            let _info = storage
                .delete(&path_str)
                .await
                .map_err(map_vfs_error_to_fs_error)?;
            Ok(())
        })
    }
    fn remove_file<'a>(&'a self, path: &'a DavPath) -> FsFuture<'a, ()> {
        self.remove_dir(path)
    }
    fn rename<'a>(&'a self, from: &'a DavPath, to: &'a DavPath) -> FsFuture<'a, ()> {
        let from_str = logical_path(from);
        let to_str = logical_path(to);
        let storage = Arc::clone(&self.storage);
        Box::pin(async move {
            yhlog(
                "error",
                &format!("WebDAV rename start from={} to={}", from_str, to_str),
            );
            match storage.move_file(&from_str, &to_str).await {
                Ok(_) => {
                    yhlog(
                        "error",
                        &format!("WebDAV rename success from={} to={}", from_str, to_str),
                    );
                    Ok(())
                }
                Err(yh_filemanager_vfs_storage_hub::VfsError::NotFound(_)) => {
                    let destination_exists = storage.stat(&to_str).await.is_ok();
                    yhlog(
                        "error",
                        &format!(
                            "WebDAV rename source missing from={} to={} destination_exists={}",
                            from_str, to_str, destination_exists
                        ),
                    );
                    if from_str != to_str && destination_exists {
                        return Ok(());
                    }
                    Err(FsError::NotFound)
                }
                Err(err) => {
                    yhlog(
                        "error",
                        &format!(
                            "WebDAV rename failure from={} to={} err={err:?}",
                            from_str, to_str
                        ),
                    );
                    Err(map_vfs_error_to_fs_error(err))
                }
            }
        })
    }
    fn copy<'a>(&'a self, from: &'a DavPath, to: &'a DavPath) -> FsFuture<'a, ()> {
        let from_str = logical_path(from);
        let to_str = logical_path(to);
        let storage = Arc::clone(&self.storage);
        Box::pin(async move {
            let _info = storage
                .copy_file(&from_str, &to_str)
                .await
                .map_err(map_vfs_error_to_fs_error)?;
            Ok(())
        })
    }
    fn get_quota(&self) -> FsFuture<'_, (u64, Option<u64>)> {
        Box::pin(async move {
            self.storage
                .get_quota()
                .await
                .map_err(map_vfs_error_to_fs_error)
        })
    }

    fn have_props<'a>(
        &'a self,
        _path: &'a DavPath,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = bool> + Send + 'a>> {
        Box::pin(async move { self.props_provider.is_some() })
    }

    fn patch_props<'a>(
        &'a self,
        path: &'a DavPath,
        patch: Vec<(bool, DavProp)>,
    ) -> FsFuture<'a, Vec<(axum::http::StatusCode, DavProp)>> {
        let provider = self.props_provider.clone();
        let path = logical_path(path);
        Box::pin(async move {
            let provider = provider.ok_or(FsError::NotImplemented)?;
            provider.patch_props(path.as_str(), patch).await
        })
    }

    fn get_props<'a>(&'a self, path: &'a DavPath, do_content: bool) -> FsFuture<'a, Vec<DavProp>> {
        let provider = self.props_provider.clone();
        let path = logical_path(path);
        Box::pin(async move {
            let provider = provider.ok_or(FsError::NotImplemented)?;
            provider
                .get_props_for_propfind(path.as_str(), do_content)
                .await
        })
    }

    fn get_prop<'a>(&'a self, path: &'a DavPath, prop: DavProp) -> FsFuture<'a, Vec<u8>> {
        let provider = self.props_provider.clone();
        let path = logical_path(path);
        Box::pin(async move {
            let provider = provider.ok_or(FsError::NotImplemented)?;
            provider.get_named_prop(path.as_str(), prop).await
        })
    }
}

fn map_vfs_error_to_fs_error(err: yh_filemanager_vfs_storage_hub::VfsError) -> FsError {
    yhlog(
        "warn",
        &format!("WebDAV VFS error mapped to FsError: {err:?}"),
    );
    match err {
        yh_filemanager_vfs_storage_hub::VfsError::NotFound(_) => FsError::NotFound,
        yh_filemanager_vfs_storage_hub::VfsError::PermissionDenied(_) => FsError::Forbidden,
        yh_filemanager_vfs_storage_hub::VfsError::QuotaExceeded => FsError::InsufficientStorage,
        yh_filemanager_vfs_storage_hub::VfsError::MaintenanceMode => FsError::GeneralFailure,
        yh_filemanager_vfs_storage_hub::VfsError::Io(io) => (&io).into(),
        _ => FsError::GeneralFailure,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn sample_info(is_dir: bool) -> VfsFileInfo {
        VfsFileInfo {
            name: Arc::<str>::from("demo.txt"),
            path: Arc::<str>::from("/demo.txt"),
            is_dir,
            size: 123,
            modified: Some(Utc::now()),
            favorite_color: 0,
            has_active_share: None,
            has_active_direct: None,
            trashed_at: None,
            original_path: None,
        }
    }

    #[test]
    fn metadata_exposes_size_and_directory_flag() {
        let md_file = VfsDavMetaData {
            info: sample_info(false),
        };
        let md_dir = VfsDavMetaData {
            info: sample_info(true),
        };

        assert_eq!(md_file.len(), 123);
        assert!(!md_file.is_dir());
        assert!(md_dir.is_dir());
    }

    #[tokio::test]
    async fn dir_entry_name_and_metadata_roundtrip() {
        let entry = VfsDavDirEntry {
            info: sample_info(false),
        };
        assert_eq!(entry.name(), b"demo.txt".to_vec());

        let md = match entry.metadata().await {
            Ok(v) => v,
            Err(e) => panic!("metadata retrieval failed: {e:?}"),
        };
        assert_eq!(md.len(), 123);
        assert!(!md.is_dir());
    }
}
