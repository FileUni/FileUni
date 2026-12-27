use crate::server::YhFtpServer;
use crate::session::{AuthState, FtpSession};
use chrono::Utc;
use futures_util::StreamExt;
use std::borrow::Cow;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use yh_filemanager_vfs_storage_hub::VfsFileInfo;
use yh_filemanager_vfs_storage_hub::vfs::VfsStorage;

type VfsListStream = futures::stream::BoxStream<
    'static,
    yh_filemanager_vfs_storage_hub::vfs::error::VfsResult<VfsFileInfo>,
>;
type VfsReadStream = std::pin::Pin<
    Box<
        dyn futures::Stream<
                Item = yh_filemanager_vfs_storage_hub::vfs::error::VfsResult<bytes::Bytes>,
            > + Send
            + Sync,
    >,
>;

struct UploadTransferContext<'a> {
    path: &'a str,
    offset: u64,
    write_error_prefix: &'static str,
    read_error_prefix: &'static str,
}

impl YhFtpServer {
    async fn authenticated_engine(
        &self,
        session: &FtpSession,
    ) -> anyhow::Result<Option<(String, Arc<dyn VfsStorage>)>> {
        let AuthState::Authenticated { user_id, role_id } = &session.auth_state else {
            return Ok(None);
        };
        let engine = session.build_storage(user_id, role_id).await?;
        Ok(Some((user_id.clone(), engine)))
    }

    async fn authenticated_engine_and_list_path(
        &self,
        session: &FtpSession,
        args: &str,
        treat_option_as_empty: bool,
    ) -> anyhow::Result<Option<(String, Arc<dyn VfsStorage>, String)>> {
        let Some((user_id, engine)) = self.authenticated_engine(session).await? else {
            return Ok(None);
        };
        let has_path_arg = if treat_option_as_empty {
            !args.is_empty() && !args.starts_with('-')
        } else {
            !args.is_empty()
        };
        let list_path = if has_path_arg {
            session.absolute_path(args)
        } else {
            session.current_dir.clone()
        };
        Ok(Some((user_id, engine, list_path)))
    }

    async fn receive_upload_chunks<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        data_stream: &mut TcpStream,
        engine: &Arc<dyn VfsStorage>,
        context: UploadTransferContext<'_>,
    ) -> bool {
        let mut buf = vec![0u8; 65536];
        let mut offset = context.offset;
        loop {
            let read_bytes = match data_stream.read(&mut buf).await {
                Ok(0) => return true,
                Ok(n) => n,
                Err(e) => {
                    yh_console_log::yhlog(
                        "warn",
                        &format!(
                            "{} for {}: {}",
                            context.read_error_prefix, session.peer_addr, e
                        ),
                    );
                    return false;
                }
            };
            if session.is_aborted() {
                session.reset_abort();
                let _ = writer
                    .write_all(b"426 Transfer aborted by client\r\n")
                    .await;
                return false;
            }
            let chunk = bytes::Bytes::copy_from_slice(&buf[..read_bytes]);
            if let Err(e) = engine.write_at(context.path, offset, chunk).await {
                yh_console_log::yhlog(
                    "error",
                    &format!(
                        "{} at offset {} for {}: {}",
                        context.write_error_prefix, offset, context.path, e
                    ),
                );
                return false;
            }
            offset += read_bytes as u64;
        }
    }

    async fn write_listing_over_data_connection(
        &self,
        data_stream: &mut TcpStream,
        first_entry: Option<VfsFileInfo>,
        entries: &mut VfsListStream,
        mut render_line: impl FnMut(&VfsFileInfo) -> String,
        write_error_prefix: &str,
    ) -> bool {
        let mut success = true;
        if let Some(entry) = first_entry {
            let line = render_line(&entry);
            if let Err(e) = data_stream.write_all(line.as_bytes()).await {
                yh_console_log::yhlog("error", &format!("{}: {}", write_error_prefix, e));
                success = false;
            }
        }
        while let Some(e_res) = entries.next().await {
            if !success {
                break;
            }
            if let Ok(entry) = e_res {
                let line = render_line(&entry);
                if let Err(e) = data_stream.write_all(line.as_bytes()).await {
                    yh_console_log::yhlog("error", &format!("{}: {}", write_error_prefix, e));
                    success = false;
                    break;
                }
            }
        }
        success
    }

    async fn send_download_chunks<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        data_stream: &mut TcpStream,
        stream: &mut VfsReadStream,
        path: &str,
    ) -> (bool, u64) {
        let mut success = true;
        let mut transferred = 0_u64;
        while let Some(chunk_res) = stream.next().await {
            if session.is_aborted() {
                session.reset_abort();
                success = false;
                let _ = writer
                    .write_all(b"426 Transfer aborted by client\r\n")
                    .await;
                break;
            }
            let chunk = match chunk_res {
                Ok(chunk) => chunk,
                Err(e) => {
                    yh_console_log::yhlog("error", &format!("FTP Read Error for {}: {}", path, e));
                    success = false;
                    break;
                }
            };
            if chunk.is_empty() {
                continue;
            }
            if let Err(e) = data_stream.write_all(&chunk).await {
                yh_console_log::yhlog(
                    "warn",
                    &format!(
                        "FTP Data connection write error for {}: {}",
                        session.peer_addr, e
                    ),
                );
                success = false;
                break;
            }
            transferred += chunk.len() as u64;
        }
        (success, transferred)
    }

    #[inline]
    fn format_mlsd_entry(info: &yh_filemanager_vfs_storage_hub::VfsFileInfo) -> String {
        let mtime = match info.modified {
            Some(v) => v,
            None => Utc::now(),
        };
        let time_str = mtime.format("%Y%m%d%H%M%S").to_string();
        format!(
            "Type={};Size={};Modify={}; {}\r\n",
            if info.is_dir { "dir" } else { "file" },
            info.size,
            time_str,
            info.name
        )
    }

    pub async fn handle_list<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
        cmd: &str,
    ) -> anyhow::Result<()> {
        let Some((user_id, engine, list_path)) = self
            .authenticated_engine_and_list_path(session, args, true)
            .await?
        else {
            return Ok(());
        };
        let mut entries = engine.list_stream(&list_path);
        let first_entry = match entries.next().await.transpose() {
            Ok(entry) => entry,
            Err(_) => {
                writer.write_all(b"550 Directory not found\r\n").await?;
                return Ok(());
            }
        };
        match self.start_data_transfer(session, writer, false).await {
            Ok(mut data_stream) => {
                let owner = user_id.as_str();
                let success = self
                    .write_listing_over_data_connection(
                        &mut data_stream,
                        first_entry,
                        &mut entries,
                        |entry| {
                            if cmd == "NLST" {
                                format!("{}\r\n", entry.name)
                            } else {
                                self.format_list_entry(entry, owner)
                            }
                        },
                        "FTP List Data Write Error",
                    )
                    .await;
                let _ = data_stream.shutdown().await;
                if success {
                    writer.write_all(b"226 Listing completed\r\n").await?;
                } else {
                    writer
                        .write_all(b"426 Data connection closed; listing aborted\r\n")
                        .await?;
                }
            }
            Err(e) => {
                writer
                    .write_all(format!("425 Can't open data connection: {}\r\n", e).as_bytes())
                    .await?;
            }
        }
        Ok(())
    }
    pub async fn handle_mlsd<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
    ) -> anyhow::Result<()> {
        let Some((_user_id, engine, list_path)) = self
            .authenticated_engine_and_list_path(session, args, false)
            .await?
        else {
            return Ok(());
        };
        let mut entries = engine.list_stream(&list_path);
        let first_entry = match entries.next().await.transpose() {
            Ok(entry) => entry,
            Err(_) => {
                writer.write_all(b"550 Directory not found\r\n").await?;
                return Ok(());
            }
        };
        match self.start_data_transfer(session, writer, false).await {
            Ok(mut data_stream) => {
                let success = self
                    .write_listing_over_data_connection(
                        &mut data_stream,
                        first_entry,
                        &mut entries,
                        Self::format_mlsd_entry,
                        "FTP MLSD Data Write Error",
                    )
                    .await;
                let _ = data_stream.shutdown().await;
                if success {
                    writer.write_all(b"226 Listing completed\r\n").await?;
                } else {
                    writer
                        .write_all(b"426 Data connection closed; listing aborted\r\n")
                        .await?;
                }
            }
            Err(e) => {
                writer
                    .write_all(format!("425 Can't open data connection: {}\r\n", e).as_bytes())
                    .await?;
            }
        }
        Ok(())
    }
    pub async fn handle_mlst<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
    ) -> anyhow::Result<()> {
        let path = if args.is_empty() {
            Cow::Borrowed(session.current_dir.as_str())
        } else {
            Cow::Owned(session.absolute_path(args))
        };
        let Some((_user_id, engine)) = self.authenticated_engine(session).await? else {
            return Ok(());
        };
        match engine.stat(&path).await {
            Ok(info) => {
                let mtime = match info.modified {
                    Some(v) => v,
                    None => Utc::now(),
                };
                let time_str = mtime.format("%Y%m%d%H%M%S").to_string();
                let filename = match path.split('/').rfind(|s| !s.is_empty()) {
                    Some(name) => name,
                    None => info.name.as_ref(),
                };
                let mlst_line = format!(
                    "Type={};Size={};Modify={}; {}\r\n",
                    if info.is_dir { "dir" } else { "file" },
                    info.size,
                    time_str,
                    filename
                );
                writer
                    .write_all(
                        format!("250- Listing {}\r\n {}\r\n250 End\r\n", args, mlst_line)
                            .as_bytes(),
                    )
                    .await?;
            }
            Err(e) => {
                writer
                    .write_all(format!("550 Stat failed: {}\r\n", e).as_bytes())
                    .await?;
            }
        }
        Ok(())
    }
    pub async fn handle_retr<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
    ) -> anyhow::Result<()> {
        let path = session.absolute_path(args);
        if !matches!(session.auth_state, AuthState::Authenticated { .. }) {
            return Ok(());
        }

        let mut data_stream = match self.start_data_transfer(session, writer, false).await {
            Ok(stream) => stream,
            Err(e) => {
                writer
                    .write_all(format!("425 Can't open data connection: {}\r\n", e).as_bytes())
                    .await?;
                return Ok(());
            }
        };

        let (user_id, role_id) = match &session.auth_state {
            AuthState::Authenticated { user_id, role_id } => (user_id, role_id),
            _ => {
                let _ = data_stream.shutdown().await;
                return Ok(());
            }
        };
        let engine = session.build_storage(user_id, role_id).await?;
        let start_pos = session.restart_pos;
        session.restart_pos = 0;

        let info = match engine.stat(&path).await {
            Ok(info) => info,
            Err(e) => {
                let _ = data_stream.shutdown().await;
                writer
                    .write_all(format!("550 Failed to stat file: {}\r\n", e).as_bytes())
                    .await?;
                return Ok(());
            }
        };

        let file_size = info.size;
        if start_pos > file_size {
            let _ = data_stream.shutdown().await;
            writer
                .write_all(b"551 Restart position exceeds file size\r\n")
                .await?;
            return Ok(());
        }

        let (mut stream, _meta) = match engine.read_stream_range(&path, start_pos..file_size).await
        {
            Ok(value) => value,
            Err(e) => {
                let _ = data_stream.shutdown().await;
                writer
                    .write_all(format!("550 Failed to open file: {}\r\n", e).as_bytes())
                    .await?;
                return Ok(());
            }
        };

        let (success, transferred) = self
            .send_download_chunks(session, writer, &mut data_stream, &mut stream, &path)
            .await;

        let _ = data_stream.shutdown().await;
        if success {
            yh_console_log::yhlog(
                "info",
                &format!("FTP RETR success: {} bytes for {}", transferred, path),
            );
            writer.write_all(b"226 Transfer complete\r\n").await?;
        } else {
            writer
                .write_all(b"426 Data connection closed; transfer aborted\r\n")
                .await?;
        }
        Ok(())
    }
    pub async fn handle_stor<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
    ) -> anyhow::Result<()> {
        let path = session.absolute_path(args);
        if !matches!(session.auth_state, AuthState::Authenticated { .. }) {
            return Ok(());
        }

        let mut data_stream = match self.start_data_transfer(session, writer, false).await {
            Ok(stream) => stream,
            Err(e) => {
                writer
                    .write_all(format!("425 Can't open data connection: {}\r\n", e).as_bytes())
                    .await?;
                return Ok(());
            }
        };
        let (user_id, role_id) = match &session.auth_state {
            AuthState::Authenticated { user_id, role_id } => (user_id, role_id),
            _ => {
                let _ = data_stream.shutdown().await;
                return Ok(());
            }
        };
        let engine = session.build_storage(user_id, role_id).await?;
        let offset = session.restart_pos;
        session.restart_pos = 0;
        let success = self
            .receive_upload_chunks(
                session,
                writer,
                &mut data_stream,
                &engine,
                UploadTransferContext {
                    path: &path,
                    offset,
                    write_error_prefix: "FTP Write Error",
                    read_error_prefix: "FTP Data connection read error",
                },
            )
            .await;

        let _ = data_stream.shutdown().await;
        if success {
            writer.write_all(b"226 Transfer complete\r\n").await?;
        } else {
            writer
                .write_all(b"426 Data connection closed; transfer aborted\r\n")
                .await?;
        }
        Ok(())
    }
    pub async fn handle_appe<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
    ) -> anyhow::Result<()> {
        let path = session.absolute_path(args);
        if !matches!(session.auth_state, AuthState::Authenticated { .. }) {
            return Ok(());
        }

        let (user_id, role_id) = match &session.auth_state {
            AuthState::Authenticated { user_id, role_id } => (user_id, role_id),
            _ => return Ok(()),
        };
        let engine = session.build_storage(user_id, role_id).await?;
        let current_size = match engine.stat(&path).await {
            Ok(info) => info.size,
            Err(yh_filemanager_vfs_storage_hub::vfs::error::VfsError::NotFound(_)) => 0,
            Err(e) => {
                writer
                    .write_all(format!("550 Stat failed: {}\r\n", e).as_bytes())
                    .await?;
                return Ok(());
            }
        };
        let mut data_stream = match self.start_data_transfer(session, writer, false).await {
            Ok(stream) => stream,
            Err(e) => {
                writer
                    .write_all(format!("425 Can't open data connection: {}\r\n", e).as_bytes())
                    .await?;
                return Ok(());
            }
        };

        let success = self
            .receive_upload_chunks(
                session,
                writer,
                &mut data_stream,
                &engine,
                UploadTransferContext {
                    path: &path,
                    offset: current_size,
                    write_error_prefix: "FTP Append Error",
                    read_error_prefix: "FTP Data connection read error",
                },
            )
            .await;

        let _ = data_stream.shutdown().await;
        if success {
            writer.write_all(b"226 Append complete\r\n").await?;
        } else {
            writer
                .write_all(b"426 Data connection closed; transfer aborted\r\n")
                .await?;
        }
        Ok(())
    }
    pub async fn handle_simple_path_cmd<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
        cmd: &str,
    ) -> anyhow::Result<()> {
        let path = session.absolute_path(args);
        if let AuthState::Authenticated {
            ref user_id,
            ref role_id,
        } = session.auth_state
        {
            let engine = session.build_storage(user_id, role_id).await?;
            let res = match cmd {
                "DELE" | "RMD" => engine.delete(&path).await.map(|_| ()),
                "MKD" => engine.create_dir(&path).await.map(|_| ()),
                _ => Err(
                    yh_filemanager_vfs_storage_hub::vfs::error::VfsError::Internal(
                        "Unknown cmd".into(),
                    ),
                ),
            };
            if res.is_ok() {
                match cmd {
                    "MKD" => {
                        writer
                            .write_all(format!("257 \"{}\" created\r\n", path).as_bytes())
                            .await?
                    }
                    _ => writer.write_all(b"250 OK\r\n").await?,
                }
            } else {
                writer.write_all(b"550 Operation failed\r\n").await?;
            }
        } else {
            writer.write_all(b"530 Please login first\r\n").await?;
        }
        Ok(())
    }
    pub async fn handle_rnto<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
    ) -> anyhow::Result<()> {
        if let Some(from) = session.rename_from.take() {
            let to = session.absolute_path(args);
            if let AuthState::Authenticated {
                ref user_id,
                ref role_id,
            } = session.auth_state
            {
                let engine = session.build_storage(user_id, role_id).await?;
                if engine.move_file(&from, &to).await.is_ok() {
                    writer.write_all(b"250 Rename successful\r\n").await?;
                } else {
                    writer.write_all(b"550 Rename failed\r\n").await?;
                }
            }
        } else {
            writer.write_all(b"503 Use RNFR first\r\n").await?;
        }
        Ok(())
    }
    pub async fn handle_size<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
    ) -> anyhow::Result<()> {
        let path = session.absolute_path(args);
        let Some((_user_id, engine)) = self.authenticated_engine(session).await? else {
            return Ok(());
        };
        match engine.stat(&path).await {
            Ok(info) => {
                writer
                    .write_all(format!("213 {}\r\n", info.size).as_bytes())
                    .await?;
            }
            Err(e) => {
                writer
                    .write_all(format!("550 Size failed: {}\r\n", e).as_bytes())
                    .await?;
            }
        }
        Ok(())
    }
    pub async fn handle_mdtm<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
    ) -> anyhow::Result<()> {
        let path = session.absolute_path(args);
        let Some((_user_id, engine)) = self.authenticated_engine(session).await? else {
            return Ok(());
        };
        if let Ok(info) = engine.stat(&path).await {
            if let Some(mtime) = info.modified {
                let time_str = mtime.format("%Y%m%d%H%M%S").to_string();
                writer
                    .write_all(format!("213 {}\r\n", time_str).as_bytes())
                    .await?;
            } else {
                writer
                    .write_all(b"550 No modification time available\r\n")
                    .await?;
            }
        } else {
            writer.write_all(b"550 File not found\r\n").await?;
        }
        Ok(())
    }
    pub async fn handle_stat<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
    ) -> anyhow::Result<()> {
        if !args.is_empty() {
            let path = session.absolute_path(args);
            let Some((user_id, engine)) = self.authenticated_engine(session).await? else {
                writer.write_all(b"530 Not logged in\r\n").await?;
                return Ok(());
            };
            if let Ok(info) = engine.stat(&path).await {
                writer
                    .write_all(format!("213-Status of {}:\r\n", args).as_bytes())
                    .await?;
                let line = self.format_list_entry(&info, user_id.as_str());
                writer.write_all(line.as_bytes()).await?;
                writer.write_all(b"213 End of Status\r\n").await?;
            } else {
                writer.write_all(b"550 File not found\r\n").await?;
            }
        } else {
            let status = format!(
                "211-FileUni FTP Server Status:\r\n Client: {}\r\n Connection: {}\r\n User: {}\r\n Directory: {}\r\n Type: L8\r\n211 End of status\r\n",
                session.peer_addr,
                if let Some(addr) = session.active_addr {
                    format!("Active (PORT to {})", addr)
                } else if session.data_listener.is_some() {
                    "Passive (PASV)".to_string()
                } else {
                    "Idle (No data connection)".to_string()
                },
                if let AuthState::Authenticated { user_id, .. } = &session.auth_state {
                    user_id
                } else {
                    "Guest"
                },
                session.current_dir
            );
            writer.write_all(status.as_bytes()).await?;
        }
        Ok(())
    }
    pub async fn handle_stou<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
    ) -> anyhow::Result<()> {
        use rand::Rng;
        let random_suffix: u32 = rand::thread_rng().gen_range(100000..999999);
        let unique_name = format!(
            "upload_{}_{}.tmp",
            Utc::now().timestamp_millis(),
            random_suffix
        );
        let path = session.absolute_path(&unique_name);
        writer
            .write_all(format!("150 FILE: {}\r\n", unique_name).as_bytes())
            .await?;
        if !matches!(session.auth_state, AuthState::Authenticated { .. }) {
            return Ok(());
        }

        let mut data_stream = match self.start_data_transfer(session, writer, true).await {
            Ok(stream) => stream,
            Err(e) => {
                writer
                    .write_all(format!("425 Can't open data connection: {}\r\n", e).as_bytes())
                    .await?;
                return Ok(());
            }
        };
        let (user_id, role_id) = match &session.auth_state {
            AuthState::Authenticated { user_id, role_id } => (user_id, role_id),
            _ => {
                let _ = data_stream.shutdown().await;
                return Ok(());
            }
        };
        let engine = session.build_storage(user_id, role_id).await?;
        let success = self
            .receive_upload_chunks(
                session,
                writer,
                &mut data_stream,
                &engine,
                UploadTransferContext {
                    path: &path,
                    offset: 0,
                    write_error_prefix: "FTP STOU Write Error",
                    read_error_prefix: "FTP STOU Data connection read error",
                },
            )
            .await;

        let _ = data_stream.shutdown().await;
        if success {
            writer.write_all(b"226 Transfer complete\r\n").await?;
        } else {
            writer
                .write_all(b"426 Data connection closed; transfer aborted\r\n")
                .await?;
        }
        Ok(())
    }
}
