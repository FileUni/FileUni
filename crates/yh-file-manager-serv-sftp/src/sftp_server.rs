use crate::auth::{SftpAuthenticator, SftpSessionState};
use crate::config::SftpConfig;
use crate::error::{Result, SftpError};
use crate::handlers::SftpChannelHandler;
use sea_orm::DatabaseConnection;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use yh_filemanager_vfs_storage_hub::VfsStorageHub;
use yh_rust_crypto::russh;
use yh_rust_crypto::russh::keys::{PrivateKey, PublicKey};
use yh_rust_crypto::russh::server::{Auth, Handler, Server as RusshServer, Session};
use yh_rust_crypto::russh::{ChannelId, CryptoVec};

pub struct SftpServer {
    config: SftpConfig,
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    _sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
    authenticator: Arc<SftpAuthenticator>,
}
impl SftpServer {
    pub fn new(
        config: SftpConfig,
        db: Arc<DatabaseConnection>,
        storage_hub: Arc<VfsStorageHub>,
        journal_logger: Arc<yh_journal_log::JournalLogger>,
        sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
        config_path: String,
    ) -> Self {
        let authenticator = Arc::new(SftpAuthenticator::new(
            Arc::clone(&db),
            Arc::clone(&storage_hub),
            Arc::clone(&journal_logger),
            Arc::clone(&sentinel),
            Arc::from(config_path),
        ));
        Self {
            config,
            db,
            storage_hub,
            journal_logger,
            _sentinel: sentinel,
            authenticator,
        }
    }
    pub async fn start(&self) -> Result<()> {
        let server = self.config.get_server();
        let port = self.config.get_port();
        let addr = yh_config_infra::utils::socket_addr_from_ip_port(server, port)
            .map_err(SftpError::InvalidParameter)?;
        let addr_text = addr.to_string();
        let key = self.load_host_key().await?;
        let russh_config = Arc::new(russh::server::Config {
            auth_rejection_time: std::time::Duration::from_secs(3),
            keys: vec![key],
            ..Default::default()
        });
        let mut server_factory = SshServerFactory {
            db: Arc::clone(&self.db),
            storage_hub: Arc::clone(&self.storage_hub),
            _journal_logger: Arc::clone(&self.journal_logger),
            authenticator: Arc::clone(&self.authenticator),
        };
        yh_console_log::yhlog("info", &format!("SFTP server listening on {}", addr_text));
        server_factory
            .run_on_address(russh_config, &addr_text)
            .await
            .map_err(|e| SftpError::Connection(e.to_string()))?;
        Ok(())
    }
    async fn load_host_key(&self) -> Result<PrivateKey> {
        let host_key = self
            .config
            .host_key
            .as_ref()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                SftpError::Key(
                    "file_manager_sftp.host_key is required and cannot be empty".to_string(),
                )
            })?;
        PrivateKey::from_openssh(host_key)
            .map_err(|e| SftpError::Key(format!("Invalid host key: {}", e)))
    }
}
struct SshServerFactory {
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    _journal_logger: Arc<yh_journal_log::JournalLogger>,
    authenticator: Arc<SftpAuthenticator>,
}
impl RusshServer for SshServerFactory {
    type Handler = SshHandler;
    fn new_client(&mut self, peer_addr: Option<std::net::SocketAddr>) -> Self::Handler {
        let client_addr = match peer_addr {
            Some(addr) => Arc::from(addr.to_string()),
            None => Arc::from(""),
        };
        SshHandler::new(
            Arc::clone(&self.db),
            Arc::clone(&self.storage_hub),
            Arc::clone(&self.authenticator),
            client_addr,
        )
    }
}
pub struct SshHandler {
    _db: Arc<DatabaseConnection>,
    authenticator: Arc<SftpAuthenticator>,
    _client_addr: Arc<str>,
    session_state: Arc<Mutex<SftpSessionState>>,
    sftp_sessions: Arc<Mutex<HashMap<ChannelId, SftpChannelHandler>>>,
}
impl SshHandler {
    fn new(
        db: Arc<DatabaseConnection>,
        _storage_hub: Arc<VfsStorageHub>,
        authenticator: Arc<SftpAuthenticator>,
        client_addr: Arc<str>,
    ) -> Self {
        let config_path = authenticator.config_path();
        Self {
            _db: db,
            authenticator,
            _client_addr: client_addr,
            session_state: Arc::new(Mutex::new(SftpSessionState::new(config_path))),
            sftp_sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}
impl Handler for SshHandler {
    type Error = SftpError;

    async fn channel_open_session(
        &mut self,
        _channel: yh_rust_crypto::russh::Channel<yh_rust_crypto::russh::server::Msg>,
        _session: &mut Session,
    ) -> std::result::Result<bool, Self::Error> {


        Ok(true)
    }
    fn auth_password(
        &mut self,
        user: &str,
        password: &str,
    ) -> impl std::future::Future<Output = std::result::Result<Auth, Self::Error>> + Send {
        let auth = Arc::clone(&self.authenticator);
        let state = Arc::clone(&self.session_state);
        let user = user.to_string();
        let pwd = password.to_string();
        let ip = Arc::clone(&self._client_addr);
        async move {
            if let Ok(res) = auth
                .authenticate_and_get_dir(&user, &pwd, ip.as_ref())
                .await
            {
                state.lock().await.set_auth_result(res);
                Ok(Auth::Accept)
            } else {
                Ok(Auth::Reject {
                    proceed_with_methods: None,
                    partial_success: false,
                })
            }
        }
    }
    fn auth_publickey(
        &mut self,
        user: &str,
        key: &PublicKey,
    ) -> impl std::future::Future<Output = std::result::Result<Auth, Self::Error>> + Send {
        let auth = Arc::clone(&self.authenticator);
        let state = Arc::clone(&self.session_state);
        let user = user.to_string();
        let key_str = key.to_string();
        let ip = Arc::clone(&self._client_addr);
        async move {
            if let Ok(res) = auth.verify_public_key(&user, &key_str, ip.as_ref()).await {
                state.lock().await.set_auth_result(res);
                Ok(Auth::Accept)
            } else {
                Ok(Auth::Reject {
                    proceed_with_methods: None,
                    partial_success: false,
                })
            }
        }
    }
    fn auth_publickey_offered(
        &mut self,
        user: &str,
        key: &PublicKey,
    ) -> impl std::future::Future<Output = std::result::Result<Auth, Self::Error>> + Send {
        let auth = Arc::clone(&self.authenticator);
        let user = user.to_string();
        let key_str = key.to_string();
        let ip = Arc::clone(&self._client_addr);
        async move {
            if auth
                .verify_public_key(&user, &key_str, ip.as_ref())
                .await
                .is_ok()
            {
                Ok(Auth::Accept)
            } else {
                Ok(Auth::Reject {
                    proceed_with_methods: None,
                    partial_success: false,
                })
            }
        }
    }
    fn subsystem_request(
        &mut self,
        channel: ChannelId,
        name: &str,
        session: &mut Session,
    ) -> impl std::future::Future<Output = std::result::Result<(), Self::Error>> + Send {
        let name = name.to_string();
        let state = Arc::clone(&self.session_state);
        let sessions = Arc::clone(&self.sftp_sessions);
        async move {

            let ok = name == "sftp" && session.channel_success(channel).is_ok();
            if ok {
                let state_guard = state.lock().await;
                if state_guard.is_authenticated()
                    && let Some(engine) = state_guard.get_engine()
                {
                    let handler = SftpChannelHandler::new(engine);
                    sessions.lock().await.insert(channel, handler);
                }
            } else {

                let _ = session.channel_failure(channel);
            }
            Ok(())
        }
    }
    fn data(
        &mut self,
        channel: ChannelId,
        data: &[u8],
        session: &mut Session,
    ) -> impl std::future::Future<Output = std::result::Result<(), Self::Error>> + Send {
        let sessions = Arc::clone(&self.sftp_sessions);
        async move {
            let mut sessions_guard = sessions.lock().await;
            if let Some(handler) = sessions_guard.get_mut(&channel) {
                match handler.handle_packet(data).await {
                    Ok(reply) => {
                        let _ = session.data(channel, CryptoVec::from_slice(&reply));
                    }
                    Err(e) => {
                        yh_console_log::yhlog(
                            "warn",
                            &format!(
                                "SFTP packet handling failed on channel {:?}: {}",
                                channel, e
                            ),
                        );
                    }
                }
            } else {
                yh_console_log::yhlog(
                    "warn",
                    &format!("SFTP data received for unknown channel {:?}", channel),
                );
            }
            Ok(())
        }
    }
}
