use crate::error::SftpError;
use crate::handlers::{Handle, types::SftpChannelHandler};
use russh_sftp::protocol::StatusCode;

impl SftpChannelHandler {

    pub async fn handle_packet(&mut self, data: &[u8]) -> Result<Vec<u8>, SftpError> {
        if data.len() < 9 {
            return Err(SftpError::Protocol("Packet too short".to_string()));
        }

        let mut pos = 0usize;
        let length = self.read_u32(data, &mut pos, "Packet length")? as usize;
        if data.len() < length + 4 {
            return Err(SftpError::Protocol("Incomplete packet".to_string()));
        }

        let packet_type = *data
            .get(pos)
            .ok_or_else(|| SftpError::Protocol("Packet type truncated".to_string()))?;
        pos += 1;

        if packet_type == 1 {
            let version = self.read_u32(data, &mut pos, "Init version")?;
            return Ok(self.build_version(version.min(3)));
        }

        let request_id = self.read_u32(data, &mut pos, "Request id")?;

        match packet_type {
            16 => {
                let path = self.read_string(data.get(pos..).ok_or_else(|| {
                    SftpError::Protocol("REALPATH payload truncated".to_string())
                })?)?;
                let (status, resolved) = self.handle_realpath(&path).await;
                if status == StatusCode::Ok {
                    Ok(self.build_name(request_id, &resolved))
                } else {
                    Ok(self.build_status(request_id, status, "Failed"))
                }
            }
            7 => {
                let path =
                    self.read_string(data.get(pos..).ok_or_else(|| {
                        SftpError::Protocol("LSTAT payload truncated".to_string())
                    })?)?;
                let (status, attrs) = self.handle_stat(&path).await;
                if status == StatusCode::Ok {
                    Ok(self.build_attrs_res(request_id, attrs))
                } else {
                    Ok(self.build_status(request_id, status, "Failed"))
                }
            }
            17 => {
                let path = self
                    .read_string(data.get(pos..).ok_or_else(|| {
                        SftpError::Protocol("STAT payload truncated".to_string())
                    })?)?;
                let (status, attrs) = self.handle_stat(&path).await;
                if status == StatusCode::Ok {
                    Ok(self.build_attrs_res(request_id, attrs))
                } else {
                    Ok(self.build_status(request_id, status, "Failed"))
                }
            }
            3 => {
                let path = self.read_string(
                    data.get(pos..)
                        .ok_or_else(|| SftpError::Protocol("OPEN path truncated".to_string()))?,
                )?;
                let path_len = self.read_u32(data, &mut pos, "OPEN path length")? as usize;
                self.read_slice(data, &mut pos, path_len, "OPEN path bytes")?;
                let flags_bits = self.read_u32(data, &mut pos, "OPEN flags")?;
                let flags = russh_sftp::protocol::OpenFlags::from_bits_truncate(flags_bits);
                let (status, handle_id) = self.handle_open(&path, flags).await;
                if status == StatusCode::Ok {
                    Ok(self.build_handle(request_id, handle_id))
                } else {
                    Ok(self.build_status(request_id, status, "Open failed"))
                }
            }
            4 => {
                let handle_id =
                    self.read_handle(data.get(pos..).ok_or_else(|| {
                        SftpError::Protocol("CLOSE payload truncated".to_string())
                    })?)?;
                let status = self.handle_close(handle_id).await;
                Ok(self.build_status(request_id, status, "Close"))
            }
            5 => {
                let handle_id = self
                    .read_handle(data.get(pos..).ok_or_else(|| {
                        SftpError::Protocol("READ payload truncated".to_string())
                    })?)?;
                let handle_len = self.read_u32(data, &mut pos, "READ handle length")? as usize;
                self.read_slice(data, &mut pos, handle_len, "READ handle bytes")?;
                let offset = self.read_u64(data, &mut pos, "READ offset")?;
                let len = self.read_u32(data, &mut pos, "READ length")?;
                let (status, read_data) = self.handle_read(handle_id, offset, len).await;
                if status == StatusCode::Ok {
                    Ok(self.build_data(request_id, &read_data))
                } else {
                    Ok(self.build_status(request_id, status, "Read failed"))
                }
            }
            6 => {
                let handle_id =
                    self.read_handle(data.get(pos..).ok_or_else(|| {
                        SftpError::Protocol("WRITE payload truncated".to_string())
                    })?)?;
                let handle_len = self.read_u32(data, &mut pos, "WRITE handle length")? as usize;
                self.read_slice(data, &mut pos, handle_len, "WRITE handle bytes")?;
                let offset = self.read_u64(data, &mut pos, "WRITE offset")?;
                let data_len = self.read_u32(data, &mut pos, "WRITE data length")? as usize;
                let write_data = self.read_slice(data, &mut pos, data_len, "WRITE data")?;
                let status = self.handle_write(handle_id, offset, write_data).await;
                Ok(self.build_status(request_id, status, "Write"))
            }
            11 => {
                let path = self.read_string(data.get(pos..).ok_or_else(|| {
                    SftpError::Protocol("OPENDIR payload truncated".to_string())
                })?)?;
                let (status, handle_id) = self.handle_opendir(&path).await;
                if status == StatusCode::Ok {
                    Ok(self.build_handle(request_id, handle_id))
                } else {
                    Ok(self.build_status(request_id, status, "OpenDir failed"))
                }
            }
            12 => {
                let handle_id = self.read_handle(data.get(pos..).ok_or_else(|| {
                    SftpError::Protocol("READDIR payload truncated".to_string())
                })?)?;
                let (status, names) = self.handle_readdir(handle_id).await;
                if status == StatusCode::Ok {
                    Ok(self.build_name_list(request_id, names))
                } else {
                    Ok(self.build_status(request_id, status, "ReadDir failed"))
                }
            }
            13 => {
                let path = self.read_string(data.get(pos..).ok_or_else(|| {
                    SftpError::Protocol("REMOVE payload truncated".to_string())
                })?)?;
                let status = self.handle_remove(&path).await;
                Ok(self.build_status(request_id, status, "Remove"))
            }
            14 => {
                let path =
                    self.read_string(data.get(pos..).ok_or_else(|| {
                        SftpError::Protocol("MKDIR payload truncated".to_string())
                    })?)?;
                let status = self.handle_mkdir(&path).await;
                Ok(self.build_status(request_id, status, "Mkdir"))
            }
            15 => {
                let path =
                    self.read_string(data.get(pos..).ok_or_else(|| {
                        SftpError::Protocol("RMDIR payload truncated".to_string())
                    })?)?;
                let status = self.handle_rmdir(&path).await;
                Ok(self.build_status(request_id, status, "Rmdir"))
            }
            18 => {
                let oldpath = self.read_string(data.get(pos..).ok_or_else(|| {
                    SftpError::Protocol("RENAME old path truncated".to_string())
                })?)?;
                pos += 4 + oldpath.len();
                let newpath = self.read_string(data.get(pos..).ok_or_else(|| {
                    SftpError::Protocol("RENAME new path truncated".to_string())
                })?)?;
                let status = self.handle_rename(&oldpath, &newpath).await;
                Ok(self.build_status(request_id, status, "Rename"))
            }
            8 => {
                let handle_id =
                    self.read_handle(data.get(pos..).ok_or_else(|| {
                        SftpError::Protocol("FSTAT payload truncated".to_string())
                    })?)?;
                let handles = self.handles.lock().await;
                let path_opt = match handles.get(&handle_id) {
                    Some(Handle::File { path, .. }) => Some(path.to_owned()),
                    Some(Handle::Dir { path, .. }) => Some(path.to_owned()),
                    None => None,
                };
                drop(handles);
                if let Some(path) = path_opt {
                    let (status, attrs) = self.handle_stat(&path).await;
                    if status == StatusCode::Ok {
                        Ok(self.build_attrs_res(request_id, attrs))
                    } else {
                        Ok(self.build_status(request_id, status, "Fstat failed"))
                    }
                } else {
                    Ok(self.build_status(request_id, StatusCode::Failure, "Invalid handle"))
                }
            }
            9 => {
                let path = self
                    .read_string(data.get(pos..).ok_or_else(|| {
                        SftpError::Protocol("SETSTAT path truncated".to_string())
                    })?)?;
                pos += 4 + path.len();
                let (attrs, _) =
                    self.read_attrs(data.get(pos..).ok_or_else(|| {
                        SftpError::Protocol("SETSTAT attrs truncated".to_string())
                    })?)?;
                let status = self.handle_setstat(&path, attrs).await;
                Ok(self.build_status(request_id, status, "Setstat"))
            }
            10 => {
                let handle_id = self.read_handle(data.get(pos..).ok_or_else(|| {
                    SftpError::Protocol("FSETSTAT handle truncated".to_string())
                })?)?;
                let handle_len = self.read_u32(data, &mut pos, "FSETSTAT handle length")? as usize;
                self.read_slice(data, &mut pos, handle_len, "FSETSTAT handle bytes")?;
                let (attrs, _) = self.read_attrs(data.get(pos..).ok_or_else(|| {
                    SftpError::Protocol("FSETSTAT attrs truncated".to_string())
                })?)?;
                let status = self.handle_fsetstat(handle_id, attrs).await;
                Ok(self.build_status(request_id, status, "Fsetstat"))
            }
            19 => {
                let path = self.read_string(data.get(pos..).ok_or_else(|| {
                    SftpError::Protocol("READLINK payload truncated".to_string())
                })?)?;
                let (status, target) = self.handle_readlink(&path).await;
                if status == StatusCode::Ok {
                    Ok(self.build_name(request_id, &target))
                } else {
                    Ok(self.build_status(request_id, status, "Readlink failed"))
                }
            }
            20 => {
                let targetpath = self.read_string(data.get(pos..).ok_or_else(|| {
                    SftpError::Protocol("SYMLINK target path truncated".to_string())
                })?)?;
                pos += 4 + targetpath.len();
                let linkpath = self.read_string(data.get(pos..).ok_or_else(|| {
                    SftpError::Protocol("SYMLINK link path truncated".to_string())
                })?)?;
                let status = self.handle_symlink(&targetpath, &linkpath).await;
                Ok(self.build_status(request_id, status, "Symlink"))
            }
            _ => {
                yh_console_log::yhlog(
                    "debug",
                    &format!("Unsupported SFTP packet type: {}", packet_type),
                );
                Ok(self.build_status(request_id, StatusCode::OpUnsupported, "Not implemented"))
            }
        }
    }
}
