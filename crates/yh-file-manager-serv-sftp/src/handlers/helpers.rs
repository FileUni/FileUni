use crate::error::SftpError;
use crate::handlers::types::SftpChannelHandler;
use russh_sftp::protocol::StatusCode;
use std::path::PathBuf;

impl SftpChannelHandler {
    pub(crate) fn normalize_path(path: &str) -> String {
        let trimmed = path.trim_start_matches('/');
        if trimmed.is_empty() {
            return "/".to_string();
        }

        let mut segments = Vec::new();
        for part in trimmed.split('/') {
            if part.is_empty() || part == "." {
                continue;
            }
            if part == ".." {
                if !segments.is_empty() {
                    let _ = segments.pop();
                }
                continue;
            }
            if part.contains('\\') || part.contains(':') {
                continue;
            }
            segments.push(part);
        }

        if segments.is_empty() {
            PathBuf::from("/").to_string_lossy().into_owned()
        } else {
            PathBuf::from(format!("/{}", segments.join("/")))
                .to_string_lossy()
                .into_owned()
        }
    }

    pub(crate) async fn resolve_path(&self, path: &str) -> String {
        let normalized = Self::normalize_path(path);
        let symlinks = self.symlinks.lock().await;
        symlinks.get(&normalized).cloned().unwrap_or(normalized)
    }

    pub(crate) async fn insert_symlink(&self, link: String, target: String) {
        self.symlinks.lock().await.insert(link, target);
    }

    pub(crate) async fn get_symlink_target(&self, link: &str) -> Option<String> {
        self.symlinks.lock().await.get(link).cloned()
    }

    pub(crate) async fn remove_symlink(&self, link: &str) -> bool {
        self.symlinks.lock().await.remove(link).is_some()
    }

    pub(crate) async fn rename_symlink(&self, oldpath: &str, newpath: &str) -> bool {
        let mut symlinks = self.symlinks.lock().await;
        if let Some(target) = symlinks.remove(oldpath) {
            symlinks.insert(newpath.to_string(), target);
            true
        } else {
            false
        }
    }

    pub(crate) fn read_u32(
        &self,
        data: &[u8],
        pos: &mut usize,
        field: &'static str,
    ) -> Result<u32, SftpError> {
        let bytes = data
            .get(*pos..*pos + 4)
            .ok_or_else(|| SftpError::Protocol(format!("{field} truncated")))?;
        let parsed = u32::from_be_bytes(
            bytes
                .try_into()
                .map_err(|_| SftpError::Protocol(format!("Invalid {field} length")))?,
        );
        *pos += 4;
        Ok(parsed)
    }

    pub(crate) fn read_u64(
        &self,
        data: &[u8],
        pos: &mut usize,
        field: &'static str,
    ) -> Result<u64, SftpError> {
        let bytes = data
            .get(*pos..*pos + 8)
            .ok_or_else(|| SftpError::Protocol(format!("{field} truncated")))?;
        let parsed = u64::from_be_bytes(
            bytes
                .try_into()
                .map_err(|_| SftpError::Protocol(format!("Invalid {field} length")))?,
        );
        *pos += 8;
        Ok(parsed)
    }

    pub(crate) fn read_slice<'a>(
        &self,
        data: &'a [u8],
        pos: &mut usize,
        len: usize,
        field: &'static str,
    ) -> Result<&'a [u8], SftpError> {
        let slice = data
            .get(*pos..*pos + len)
            .ok_or_else(|| SftpError::Protocol(format!("{field} truncated")))?;
        *pos += len;
        Ok(slice)
    }

    pub(crate) fn read_handle(&self, data: &[u8]) -> Result<u32, SftpError> {
        let mut pos = 0usize;
        let len = self.read_u32(data, &mut pos, "Handle length")? as usize;
        let handle_bytes = self.read_slice(data, &mut pos, len, "Handle")?;
        let s = String::from_utf8_lossy(handle_bytes);
        s.parse::<u32>()
            .map_err(|e| SftpError::Protocol(format!("Invalid handle: {}", e)))
    }

    pub(crate) fn build_name_list(
        &self,
        id: u32,
        names: Vec<russh_sftp::protocol::File>,
    ) -> Vec<u8> {
        let mut res = vec![104];
        res.extend_from_slice(&id.to_be_bytes());
        res.extend_from_slice(&(names.len() as u32).to_be_bytes());
        for name in names {
            let n_b = name.filename.as_bytes();
            res.extend_from_slice(&(n_b.len() as u32).to_be_bytes());
            res.extend_from_slice(n_b);
            let l_b = name.longname.as_bytes();
            res.extend_from_slice(&(l_b.len() as u32).to_be_bytes());
            res.extend_from_slice(l_b);

            let mut flags = 0u32;
            if name.attrs.size.is_some() {
                flags |= 0x00000001;
            }
            if name.attrs.permissions.is_some() {
                flags |= 0x00000004;
            }
            if name.attrs.atime.is_some() || name.attrs.mtime.is_some() {
                flags |= 0x00000008;
            }
            res.extend_from_slice(&flags.to_be_bytes());

            if let Some(size) = name.attrs.size {
                res.extend_from_slice(&size.to_be_bytes());
            }
            if let Some(perms) = name.attrs.permissions {
                res.extend_from_slice(&perms.to_be_bytes());
            }
            if name.attrs.atime.is_some() || name.attrs.mtime.is_some() {
                let atime = match name.attrs.atime {
                    Some(v) => v,
                    None => {
                        yh_console_log::yhlog(
                            "warn",
                            "SFTP name attrs mtime exists but atime missing; using explicit 0",
                        );
                        0
                    }
                };
                let mtime = match name.attrs.mtime {
                    Some(v) => v,
                    None => {
                        yh_console_log::yhlog(
                            "warn",
                            "SFTP name attrs atime exists but mtime missing; using explicit 0",
                        );
                        0
                    }
                };
                res.extend_from_slice(&atime.to_be_bytes());
                res.extend_from_slice(&mtime.to_be_bytes());
            }
        }
        self.wrap(res)
    }

    pub(crate) fn read_string(&self, data: &[u8]) -> Result<String, SftpError> {
        let mut pos = 0usize;
        let len = self.read_u32(data, &mut pos, "String length")? as usize;
        let content = self.read_slice(data, &mut pos, len, "String")?;
        Ok(String::from_utf8_lossy(content).to_string())
    }

    pub(crate) fn build_status(&self, id: u32, status: StatusCode, msg: &str) -> Vec<u8> {
        let mut res = vec![101];
        res.extend_from_slice(&id.to_be_bytes());
        res.extend_from_slice(&(status as u32).to_be_bytes());
        let msg_b = msg.as_bytes();
        res.extend_from_slice(&(msg_b.len() as u32).to_be_bytes());
        res.extend_from_slice(msg_b);
        res.extend_from_slice(&0u32.to_be_bytes());
        self.wrap(res)
    }

    pub(crate) fn build_version(&self, version: u32) -> Vec<u8> {
        let mut res = vec![2];
        res.extend_from_slice(&version.to_be_bytes());
        self.wrap(res)
    }

    pub(crate) fn build_handle(&self, id: u32, handle: u32) -> Vec<u8> {
        let mut res = vec![102];
        res.extend_from_slice(&id.to_be_bytes());
        let h_str = handle.to_string();
        let h_b = h_str.as_bytes();
        res.extend_from_slice(&(h_b.len() as u32).to_be_bytes());
        res.extend_from_slice(h_b);
        self.wrap(res)
    }

    pub(crate) fn build_data(&self, id: u32, data: &[u8]) -> Vec<u8> {
        let mut res = vec![103];
        res.extend_from_slice(&id.to_be_bytes());
        res.extend_from_slice(&(data.len() as u32).to_be_bytes());
        res.extend_from_slice(data);
        self.wrap(res)
    }

    pub(crate) fn build_name(&self, id: u32, name: &str) -> Vec<u8> {
        let mut res = vec![104];
        res.extend_from_slice(&id.to_be_bytes());
        res.extend_from_slice(&1u32.to_be_bytes());
        let n_b = name.as_bytes();
        res.extend_from_slice(&(n_b.len() as u32).to_be_bytes());
        res.extend_from_slice(n_b);
        res.extend_from_slice(&(n_b.len() as u32).to_be_bytes());
        res.extend_from_slice(n_b);
        res.extend_from_slice(&0u32.to_be_bytes());
        self.wrap(res)
    }

    pub(crate) fn read_attrs(
        &self,
        data: &[u8],
    ) -> Result<(russh_sftp::protocol::FileAttributes, usize), SftpError> {
        let mut pos = 0usize;
        let flags = self.read_u32(data, &mut pos, "Attributes flags")?;
        let mut attrs = russh_sftp::protocol::FileAttributes::default();

        if flags & 0x00000001 != 0 {
            attrs.size = Some(self.read_u64(data, &mut pos, "Attributes size")?);
        }
        if flags & 0x00000002 != 0 {
            self.read_slice(data, &mut pos, 8, "Attributes UID/GID")?;
        }
        if flags & 0x00000004 != 0 {
            attrs.permissions = Some(self.read_u32(data, &mut pos, "Attributes permissions")?);
        }
        if flags & 0x00000008 != 0 {
            attrs.atime = Some(self.read_u32(data, &mut pos, "Attributes atime")?);
            attrs.mtime = Some(self.read_u32(data, &mut pos, "Attributes mtime")?);
        }

        Ok((attrs, pos))
    }

    pub(crate) fn build_attrs_res(
        &self,
        id: u32,
        attrs: russh_sftp::protocol::FileAttributes,
    ) -> Vec<u8> {
        let mut res = vec![105];
        res.extend_from_slice(&id.to_be_bytes());

        let mut flags = 0u32;
        if attrs.size.is_some() {
            flags |= 0x00000001;
        }
        if attrs.permissions.is_some() {
            flags |= 0x00000004;
        }
        if attrs.atime.is_some() || attrs.mtime.is_some() {
            flags |= 0x00000008;
        }
        res.extend_from_slice(&flags.to_be_bytes());

        if let Some(size) = attrs.size {
            res.extend_from_slice(&size.to_be_bytes());
        }
        if let Some(perms) = attrs.permissions {
            res.extend_from_slice(&perms.to_be_bytes());
        }
        if attrs.atime.is_some() || attrs.mtime.is_some() {
            let atime = match attrs.atime {
                Some(v) => v,
                None => {
                    yh_console_log::yhlog(
                        "warn",
                        "SFTP attrs response missing atime; using explicit 0",
                    );
                    0
                }
            };
            let mtime = match attrs.mtime {
                Some(v) => v,
                None => {
                    yh_console_log::yhlog(
                        "warn",
                        "SFTP attrs response missing mtime; using explicit 0",
                    );
                    0
                }
            };
            res.extend_from_slice(&atime.to_be_bytes());
            res.extend_from_slice(&mtime.to_be_bytes());
        }

        self.wrap(res)
    }

    pub(crate) fn wrap(&self, data: Vec<u8>) -> Vec<u8> {
        let mut p = (data.len() as u32).to_be_bytes().to_vec();
        p.extend(data);
        p
    }
}

#[cfg(test)]
mod tests {
    use crate::handlers::SftpChannelHandler;

    #[test]
    fn normalize_path_maps_current_dir_to_root() {
        assert_eq!(SftpChannelHandler::normalize_path("."), "/");
        assert_eq!(SftpChannelHandler::normalize_path("/."), "/");
    }

    #[test]
    fn normalize_path_collapses_dot_segments() {
        assert_eq!(
            SftpChannelHandler::normalize_path("foo/./bar/../baz"),
            "/foo/baz"
        );
    }
}
