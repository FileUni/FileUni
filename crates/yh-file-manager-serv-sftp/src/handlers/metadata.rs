use crate::error::VfsErrorToSftpStatus;
use crate::handlers::{Handle, SftpChannelHandler};
use chrono::DateTime;
use russh_sftp::protocol::{FileAttributes, StatusCode};
impl SftpChannelHandler {

    pub async fn handle_stat(&self, path: &str) -> (StatusCode, FileAttributes) {
        let path_str = self.resolve_path(path).await;
        match self.storage_engine.stat(&path_str).await {
            Ok(info) => {

                let mode = if info.is_dir { 0o40755 } else { 0o100644 };

                let timestamp = if let Some(modified) = info.modified {
                    if let Some(dt) = DateTime::from_timestamp(modified.timestamp(), 0) {
                        dt.timestamp() as u32
                    } else {
                        yh_console_log::yhlog(
                            "warn",
                            "SFTP stat timestamp out of range, using explicit 0",
                        );
                        0
                    }
                } else {
                    0
                };
                let attrs = FileAttributes {
                    size: Some(info.size),
                    permissions: Some(mode),
                    mtime: Some(timestamp),
                    atime: Some(timestamp),
                    ..Default::default()
                };
                (StatusCode::Ok, attrs)
            }
            Err(e) => (e.to_sftp_status(), FileAttributes::default()),
        }
    }

    pub async fn handle_realpath(&self, path: &str) -> (StatusCode, String) {
        (StatusCode::Ok, Self::normalize_path(path))
    }

    pub async fn handle_setstat(
        &self,
        path: &str,
        attrs: russh_sftp::protocol::FileAttributes,
    ) -> StatusCode {
        let normalized_path = Self::normalize_path(path);
        if let Some(mtime) = attrs.mtime {
            let atime = attrs.atime;
            match self
                .storage_engine
                .set_times(
                    &normalized_path,
                    atime.map(|t| t as u64),
                    Some(mtime as u64),
                )
                .await
            {
                Ok(_) => StatusCode::Ok,
                Err(e) => e.to_sftp_status(),
            }
        } else {

            StatusCode::Ok
        }
    }

    pub async fn handle_fsetstat(
        &self,
        handle_id: u32,
        attrs: russh_sftp::protocol::FileAttributes,
    ) -> StatusCode {
        let handles = self.handles.lock().await;
        let path_opt = match handles.get(&handle_id) {
            Some(Handle::File { path, .. }) => Some(path.to_owned()),
            Some(Handle::Dir { path, .. }) => Some(path.to_owned()),
            None => None,
        };
        drop(handles);
        if let Some(path) = path_opt {
            self.handle_setstat(&path, attrs).await
        } else {
            StatusCode::Failure
        }
    }
}
