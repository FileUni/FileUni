use crate::auth::FtpAuthenticator;
use crate::session::FtpSession;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{Duration, timeout};
use yh_filemanager_vfs_storage_hub::VfsStorageHub;
pub struct YhFtpServer {
    pub(crate) storage_hub: Arc<VfsStorageHub>,
    pub(crate) authenticator: Arc<FtpAuthenticator>,
    pub(crate) passive_host: IpAddr,
    pub(crate) passive_bind_host: IpAddr,
    pub(crate) passive_ports: std::ops::Range<u16>,
    pub(crate) strict_active_ip_check: bool,
    pub(crate) db: Arc<sea_orm::DatabaseConnection>,
    pub(crate) journal_logger: Arc<yh_journal_log::JournalLogger>,
    pub(crate) greeting: String,
    pub(crate) transfer_timeout_secs: u64,
    pub(crate) idle_timeout_secs: u64,
    pub(crate) max_connections: Arc<tokio::sync::Semaphore>,
}

#[derive(Debug, Clone)]
pub struct FtpServerOptions {
    pub passive_host: IpAddr,
    pub passive_bind_host: IpAddr,
    pub passive_ports: std::ops::Range<u16>,
    pub strict_active_ip_check: bool,
    pub greeting: String,
    pub transfer_timeout_secs: u64,
    pub idle_timeout_secs: u64,
    pub max_connections: u32,
}
impl YhFtpServer {
    pub fn new(
        db: Arc<sea_orm::DatabaseConnection>,
        storage_hub: Arc<VfsStorageHub>,
        journal_logger: Arc<yh_journal_log::JournalLogger>,
        authenticator: Arc<FtpAuthenticator>,
        options: FtpServerOptions,
    ) -> Self {
        Self {
            db,
            storage_hub,
            journal_logger,
            authenticator,
            passive_host: options.passive_host,
            passive_bind_host: options.passive_bind_host,
            passive_ports: options.passive_ports,
            strict_active_ip_check: options.strict_active_ip_check,
            greeting: options.greeting,
            transfer_timeout_secs: options.transfer_timeout_secs,
            idle_timeout_secs: options.idle_timeout_secs,
            max_connections: Arc::new(tokio::sync::Semaphore::new(
                options.max_connections as usize,
            )),
        }
    }
    pub async fn listen(self: Arc<Self>, addr: &str) -> anyhow::Result<()> {
        let listener = TcpListener::bind(addr).await?;
        yh_console_log::yhlog("info", &format!("Minimal FTP Server listening on {}", addr));
        loop {
            let (mut stream, peer_addr) = listener.accept().await?;
            let server = Arc::clone(&self);
            let permit = Arc::clone(&server.max_connections).acquire_owned().await;
            match permit {
                Ok(permit) => {
                    tokio::spawn(async move {
                        if let Err(e) = server.handle_connection(stream, peer_addr).await {
                            yh_console_log::yhlog(
                                "warn",
                                &format!("FTP session error for {}: {}", peer_addr, e),
                            );
                        }
                        drop(permit);
                    });
                }
                Err(_) => {
                    yh_console_log::yhlog(
                        "warn",
                        &format!(
                            "FTP connection rejected: max connections reached from {}",
                            peer_addr
                        ),
                    );
                    let _ = stream.shutdown().await;
                }
            }
        }
    }
    pub(crate) async fn start_data_transfer(
        &self,
        session: &mut FtpSession,
        writer: &mut (impl AsyncWriteExt + Unpin),
        skip_150: bool,
    ) -> anyhow::Result<TcpStream> {
        let timeout_dur = Duration::from_secs(self.transfer_timeout_secs);
        if let Some(listener) = session.data_listener.take() {
            if !skip_150 {
                writer
                    .write_all(b"150 File status okay; about to open data connection.\r\n")
                    .await?;
            }
            match timeout(timeout_dur, listener.accept()).await {
                Ok(Ok((stream, _))) => {
                    session.data_connection_used = true;
                    Ok(stream)
                }
                Ok(Err(e)) => anyhow::bail!("Failed to accept data connection: {}", e),
                Err(_) => anyhow::bail!("Timeout waiting for client to connect to passive port"),
            }
        } else if let Some(addr) = session.active_addr.take() {
            if !skip_150 {
                writer
                    .write_all(b"150 Opening active data connection.\r\n")
                    .await?;
            }
            match timeout(timeout_dur, TcpStream::connect(addr)).await {
                Ok(Ok(stream)) => {
                    session.data_connection_used = true;
                    Ok(stream)
                }
                Ok(Err(e)) => anyhow::bail!("Failed to connect to client: {}", e),
                Err(_) => anyhow::bail!("Timeout connecting to client active port"),
            }
        } else {
            anyhow::bail!("No PASV/PORT mode set")
        }
    }
    async fn handle_connection(
        &self,
        stream: TcpStream,
        peer_addr: SocketAddr,
    ) -> anyhow::Result<()> {
        let mut session = FtpSession::new(
            peer_addr,
            Arc::clone(&self.db),
            Arc::clone(&self.storage_hub),
            Arc::clone(&self.journal_logger),
        );
        let (reader, mut writer) = stream.into_split();
        let mut reader = BufReader::new(reader);
        let greeting = format!("220 {}\r\n", self.greeting);
        writer.write_all(greeting.as_bytes()).await?;
        let idle_timeout_dur = Duration::from_secs(self.idle_timeout_secs);
        let cmd_timeout_dur = Duration::from_secs(60);

        let (cmd_tx, mut cmd_rx) = tokio::sync::mpsc::channel::<(String, String)>(32);

        let abort_flag = Arc::clone(&session.abort_transfer);
        let peer_addr_clone = peer_addr;
        tokio::spawn(async move {
            let mut line = String::new();
            loop {
                line.clear();
                match timeout(idle_timeout_dur, reader.read_line(&mut line)).await {
                    Ok(Ok(0)) => break,
                    Ok(Ok(_)) => {
                        let cmd_line = line.trim();
                        if cmd_line.is_empty() {
                            continue;
                        }
                        let (cmd, args) = match cmd_line.split_once(char::is_whitespace) {
                            Some((raw_cmd, raw_args)) => (raw_cmd.to_uppercase(), raw_args.trim()),
                            None => (cmd_line.to_uppercase(), ""),
                        };

                        if cmd == "ABOR" {
                            abort_flag.store(true, std::sync::atomic::Ordering::SeqCst);
                        }
                        if cmd_tx.send((cmd, args.to_string())).await.is_err() {
                            break;
                        }
                    }
                    Ok(Err(_)) => break,
                    Err(_) => break,
                }
            }
            yh_console_log::yhlog(
                "debug",
                &format!(
                    "FTP Control stream reader task ended for {}",
                    peer_addr_clone
                ),
            );
        });
        while let Some((cmd, args_str)) = cmd_rx.recv().await {
            let args = &args_str;
            let mut should_break = false;

            let res_result = timeout(cmd_timeout_dur, async {
                match cmd.as_str() {

                    "USER" => self.handle_user(&mut session, &mut writer, args).await,
                    "PASS" => self.handle_pass(&mut session, &mut writer, args).await,
                    "REIN" => self.handle_rein(&mut session, &mut writer).await,
                    "QUIT" => {
                        writer.write_all(b"221 Goodbye\r\n").await?;
                        should_break = true;
                        Ok(())
                    }

                    "NOOP" => {
                        writer.write_all(b"200 OK\r\n").await?;
                        Ok(())
                    }
                    "SYST" => {
                        writer.write_all(b"215 UNIX Type: L8\r\n").await?;
                        Ok(())
                    }
                    "FEAT" => self.handle_feat(&mut writer).await,
                    "OPTS" => {
                        writer.write_all(b"200 OK\r\n").await?;
                        Ok(())
                    }
                    "TYPE" => self.handle_type(&mut writer, args).await,
                    "STRU" => {
                        writer.write_all(b"200 STRU F ok\r\n").await?;
                        Ok(())
                    }
                    "MODE" => {
                        writer.write_all(b"200 MODE S ok\r\n").await?;
                        Ok(())
                    }
                    "STAT" => self.handle_stat(&mut session, &mut writer, args).await,
                    "HELP" => {
                        writer
                            .write_all(
                                b"214-Supported commands:\r\n USER PASS REIN QUIT PWD CWD CDUP PASV EPSV PORT EPRT REST ABOR LIST NLST MLST MLSD RETR STOR STOU APPE DELE RMD MKD RNFR RNTO SIZE MDTM STAT HELP NOOP SYST FEAT OPTS TYPE STRU MODE XMD5 XSHA1 XSHA256 XSHA512\r\n214 End help\r\n",
                            )
                            .await?;
                        Ok(())
                    }

                    "XMD5" | "MD5" => self.handle_hash(&mut session, &mut writer, args, "MD5").await,
                    "XSHA1" | "SHA1" => self.handle_hash(&mut session, &mut writer, args, "SHA1").await,
                    "XSHA256" | "SHA256" => self.handle_hash(&mut session, &mut writer, args, "SHA256").await,
                    "XSHA512" | "SHA512" => self.handle_hash(&mut session, &mut writer, args, "SHA512").await,

                    "ACCT" | "SMNT" => {
                        writer.write_all(b"202 Command not implemented, superfluous at this site\r\n").await?;
                        Ok(())
                    }
                    _ if !session.is_authenticated() => {
                        writer.write_all(b"530 Please login first\r\n").await?;
                        Ok(())
                    }

                    "PWD" => {
                        writer.write_all(format!("257 \"{}\" is current directory\r\n", session.current_dir).as_bytes()).await?;
                        Ok(())
                    }
                    "CWD" => self.handle_cwd(&mut session, &mut writer, args).await,
                    "CDUP" => self.handle_cdup(&mut session, &mut writer).await,

                    "PASV" => self.handle_pasv(&mut session, &mut writer, false).await,
                    "EPSV" => self.handle_pasv(&mut session, &mut writer, true).await,
                    "PORT" => self.handle_port(&mut session, &mut writer, args, false).await,
                    "EPRT" => self.handle_port(&mut session, &mut writer, args, true).await,
                    "REST" => self.handle_rest(&mut session, &mut writer, args).await,
                    "ABOR" => {
                        session.set_abort(true);
                        writer.write_all(b"226 Abort successful\r\n").await?;
                        Ok(())
                    }

                    "LIST" | "NLST" => self.handle_list(&mut session, &mut writer, args, cmd.as_str()).await,
                    "MLST" => self.handle_mlst(&mut session, &mut writer, args).await,
                    "MLSD" => self.handle_mlsd(&mut session, &mut writer, args).await,
                    "RETR" => self.handle_retr(&mut session, &mut writer, args).await,
                    "STOR" => self.handle_stor(&mut session, &mut writer, args).await,
                    "STOU" => self.handle_stou(&mut session, &mut writer).await,
                    "APPE" => self.handle_appe(&mut session, &mut writer, args).await,
                    "DELE" => self.handle_simple_path_cmd(&mut session, &mut writer, args, "DELE").await,
                    "RMD" => self.handle_simple_path_cmd(&mut session, &mut writer, args, "RMD").await,
                    "MKD" => self.handle_simple_path_cmd(&mut session, &mut writer, args, "MKD").await,
                    "RNFR" => {
                        session.rename_from = Some(session.absolute_path(args));
                        writer.write_all(b"350 Ready for RNTO\r\n").await?;
                        Ok(())
                    }
                    "RNTO" => self.handle_rnto(&mut session, &mut writer, args).await,
                    "SIZE" => self.handle_size(&mut session, &mut writer, args).await,
                    "MDTM" => self.handle_mdtm(&mut session, &mut writer, args).await,
                    _ => {
                        writer.write_all(b"502 Command not implemented\r\n").await?;
                        Ok(())
                    }
                }
            })
            .await;
            match res_result {
                Ok(Ok(())) => {
                    if should_break {
                        break;
                    }
                }
                Ok(Err(e)) => {
                    yh_console_log::yhlog(
                        "error",
                        &format!("FTP Command '{}' failed for {}: {}", cmd, peer_addr, e),
                    );
                    let _ = writer.write_all(b"451 Internal processing error\r\n").await;
                }
                Err(_) => {
                    yh_console_log::yhlog(
                        "error",
                        &format!("FTP Command '{}' timed out for {}", cmd, peer_addr),
                    );
                    let _ = writer
                        .write_all(b"421 Processing timed out, closing connection\r\n")
                        .await;
                    break;
                }
            }
        }
        Ok(())
    }
}
