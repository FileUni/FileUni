use super::bridge::{TelegramBridge, start_bridge};
use super::config::TelegramConnectorConfig;
use super::transport::{
    SavedPartMessage, TelegramSignInOutcome, TelegramTransport, TelegramTransportResult,
};
use async_trait::async_trait;
use bytes::Bytes;
use grammers_client::client::{LoginToken, PasswordToken};
use grammers_client::message::InputMessage;
use grammers_client::{Client, SignInError};
use grammers_mtsender::{ConnectionParams, SenderPool};
use grammers_session::Session;
use grammers_session::storages::{MemorySession, MemorySessionError};
use grammers_session::types::{DcOption, PeerId, PeerInfo, UpdateState, UpdatesState};
use grammers_tl_types as tl;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::Mutex;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct PersistedSession {
    home_dc: i32,
    dc_options: Vec<DcOption>,
}

pub struct FileSession {
    inner: MemorySession,
    path: PathBuf,
}

impl FileSession {
    pub fn open(path: &Path) -> Result<Arc<Self>, String> {
        let inner = MemorySession::default();
        if path.exists() {
            let raw = std::fs::read(path).map_err(|err| err.to_string())?;
            if !raw.is_empty() {
                let persisted: PersistedSession =
                    serde_json::from_slice(&raw).map_err(|err| err.to_string())?;
                let session = Self {
                    inner,
                    path: path.to_path_buf(),
                };
                let runtime = tokio::runtime::Handle::try_current()
                    .map_err(|_| "telegram session must be opened inside tokio".to_string())?;
                let _ = runtime;
                futures::executor::block_on(async {
                    let _ = session.inner.set_home_dc_id(persisted.home_dc).await;
                    for dc_option in &persisted.dc_options {
                        let _ = session.inner.set_dc_option(dc_option).await;
                    }
                });
                return Ok(Arc::new(session));
            }
        }
        Ok(Arc::new(Self {
            inner,
            path: path.to_path_buf(),
        }))
    }

    fn persist(&self) {
        let home_dc = self.inner.home_dc_id().unwrap_or_default();
        let mut dc_options = Vec::new();
        for dc_id in 1..=10 {
            if let Ok(Some(option)) = self.inner.dc_option(dc_id) {
                dc_options.push(option);
            }
        }
        let persisted = PersistedSession {
            home_dc,
            dc_options,
        };
        let Ok(raw) = serde_json::to_vec(&persisted) else {
            return;
        };
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let temp_path = self.path.with_extension("tmp");
        if std::fs::write(&temp_path, raw).is_ok() {
            restrict_permissions(&temp_path);
            let _ = std::fs::rename(&temp_path, &self.path);
            restrict_permissions(&self.path);
        }
    }
}

fn restrict_permissions(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

impl Session for FileSession {
    type Error = MemorySessionError;

    fn home_dc_id(&self) -> Result<i32, Self::Error> {
        self.inner.home_dc_id()
    }

    fn set_home_dc_id(
        &self,
        dc_id: i32,
    ) -> grammers_session::BoxFuture<'_, Result<(), Self::Error>> {
        Box::pin(async move {
            let result = self.inner.set_home_dc_id(dc_id).await;
            if result.is_ok() {
                self.persist();
            }
            result
        })
    }

    fn dc_option(&self, dc_id: i32) -> Result<Option<DcOption>, Self::Error> {
        self.inner.dc_option(dc_id)
    }

    fn set_dc_option(
        &self,
        dc_option: &DcOption,
    ) -> grammers_session::BoxFuture<'_, Result<(), Self::Error>> {
        let dc_option = dc_option.clone();
        Box::pin(async move {
            let result = self.inner.set_dc_option(&dc_option).await;
            if result.is_ok() {
                self.persist();
            }
            result
        })
    }

    fn peer(
        &self,
        peer: PeerId,
    ) -> grammers_session::BoxFuture<'_, Result<Option<PeerInfo>, Self::Error>> {
        self.inner.peer(peer)
    }

    fn cache_peer(
        &self,
        peer: PeerInfo,
    ) -> grammers_session::BoxFuture<'_, Result<(), Self::Error>> {
        self.inner.cache_peer(peer)
    }

    fn updates_state(
        &self,
    ) -> grammers_session::BoxFuture<'_, Result<UpdatesState, Self::Error>> {
        self.inner.updates_state()
    }

    fn set_update_state(
        &self,
        update: UpdateState,
    ) -> grammers_session::BoxFuture<'_, Result<(), Self::Error>> {
        self.inner.set_update_state(update)
    }
}

struct LoginTokens {
    login: Option<LoginToken>,
    password: Option<PasswordToken>,
}

pub struct GrammersTransport {
    client: Client,
    api_hash: String,
    tokens: Mutex<LoginTokens>,
    _bridge: TelegramBridge,
    _pool_task: tokio::task::JoinHandle<()>,
}

impl GrammersTransport {
    pub async fn connect(config: &TelegramConnectorConfig) -> TelegramTransportResult<Arc<Self>> {
        if let Some(parent) = config.session_file.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|err| err.to_string())?;
        }
        tokio::fs::create_dir_all(&config.temp_dir)
            .await
            .map_err(|err| err.to_string())?;
        let bridge = start_bridge(config)
            .await
            .map_err(|err| format!("telegram bridge failed to start: {err}"))?;
        let session = FileSession::open(&config.session_file)?;
        let params = ConnectionParams {
            proxy_url: Some(bridge.socks5_url.clone()),
            ..ConnectionParams::default()
        };
        let pool = SenderPool::with_configuration(session, config.api_id, params);
        let client = Client::new(pool.handle.clone());
        let pool_task = tokio::spawn(pool.runner.run());
        Ok(Arc::new(Self {
            client,
            api_hash: config.api_hash.clone(),
            tokens: Mutex::new(LoginTokens {
                login: None,
                password: None,
            }),
            _bridge: bridge,
            _pool_task: pool_task,
        }))
    }

    fn self_peer(&self) -> grammers_session::types::PeerRef {
        tl::types::InputPeerSelf {}.into()
    }

    async fn media_for_message(
        &self,
        message_id: i64,
    ) -> TelegramTransportResult<grammers_client::media::Media> {
        let id = i32::try_from(message_id)
            .map_err(|_| format!("telegram message id {message_id} is out of range"))?;
        let messages = self
            .client
            .get_messages_by_id(self.self_peer(), &[id])
            .await
            .map_err(|err| err.to_string())?;
        let message = messages
            .into_iter()
            .next()
            .flatten()
            .ok_or_else(|| format!("telegram message {message_id} not found"))?;
        message
            .media()
            .ok_or_else(|| format!("telegram message {message_id} has no document"))
    }
}

#[async_trait]
impl TelegramTransport for GrammersTransport {
    async fn is_authorized(&self) -> TelegramTransportResult<bool> {
        self.client
            .is_authorized()
            .await
            .map_err(|err| err.to_string())
    }

    async fn account_label(&self) -> TelegramTransportResult<Option<String>> {
        match self.client.get_me().await {
            Ok(user) => Ok(Some(
                user.username()
                    .map(|name| format!("@{name}"))
                    .or_else(|| user.first_name().map(str::to_string))
                    .unwrap_or_else(|| "telegram-account".to_string()),
            )),
            Err(_) => Ok(None),
        }
    }

    async fn request_login_code(&self, phone: &str) -> TelegramTransportResult<()> {
        let token = self
            .client
            .request_login_code(phone, &self.api_hash)
            .await
            .map_err(|err| err.to_string())?;
        let mut tokens = self.tokens.lock().await;
        tokens.login = Some(token);
        tokens.password = None;
        Ok(())
    }

    async fn sign_in(&self, code: &str) -> TelegramTransportResult<TelegramSignInOutcome> {
        let token = {
            let tokens = self.tokens.lock().await;
            tokens
                .login
                .as_ref()
                .map(|_| ())
                .ok_or_else(|| "login code was not requested".to_string())?
        };
        let _ = token;
        let login_token = {
            let mut tokens = self.tokens.lock().await;
            tokens
                .login
                .take()
                .ok_or_else(|| "login code was not requested".to_string())?
        };
        match self.client.sign_in(&login_token, code).await {
            Ok(user) => Ok(TelegramSignInOutcome::Done {
                user_label: user
                    .username()
                    .map(|name| format!("@{name}"))
                    .or_else(|| user.first_name().map(str::to_string))
                    .unwrap_or_else(|| "telegram-account".to_string()),
            }),
            Err(SignInError::PasswordRequired(password_token)) => {
                let hint = password_token.hint().map(str::to_string);
                let mut tokens = self.tokens.lock().await;
                tokens.password = Some(password_token);
                Ok(TelegramSignInOutcome::PasswordRequired { hint })
            }
            Err(SignInError::InvalidCode) => Err("invalid login code".to_string()),
            Err(err) => Err(err.to_string()),
        }
    }

    async fn check_password(
        &self,
        password: &str,
    ) -> TelegramTransportResult<TelegramSignInOutcome> {
        let password_token = {
            let mut tokens = self.tokens.lock().await;
            tokens
                .password
                .take()
                .ok_or_else(|| "two-step verification password was not requested".to_string())?
        };
        match self.client.check_password(password_token, password).await {
            Ok(user) => Ok(TelegramSignInOutcome::Done {
                user_label: user
                    .username()
                    .map(|name| format!("@{name}"))
                    .or_else(|| user.first_name().map(str::to_string))
                    .unwrap_or_else(|| "telegram-account".to_string()),
            }),
            Err(SignInError::InvalidPassword(password_token)) => {
                let mut tokens = self.tokens.lock().await;
                tokens.password = Some(password_token);
                Err("invalid two-step verification password".to_string())
            }
            Err(err) => Err(err.to_string()),
        }
    }

    async fn upload_part_file(
        &self,
        source: &Path,
        offset: u64,
        len: u64,
        file_name: &str,
        caption: &str,
    ) -> TelegramTransportResult<i64> {
        let mut file = tokio::fs::File::open(source)
            .await
            .map_err(|err| err.to_string())?;
        file.seek(std::io::SeekFrom::Start(offset))
            .await
            .map_err(|err| err.to_string())?;
        let mut limited = file.take(len);
        let uploaded = self
            .client
            .upload_stream(&mut limited, len as usize, file_name.to_string())
            .await
            .map_err(|err| err.to_string())?;
        let message = self
            .client
            .send_message(
                self.self_peer(),
                InputMessage::new().text(caption).file(uploaded),
            )
            .await
            .map_err(|err| err.to_string())?;
        Ok(message.id() as i64)
    }

    async fn download_part_range(
        &self,
        message_id: i64,
        offset: u64,
        len: u64,
    ) -> TelegramTransportResult<Bytes> {
        use grammers_client::media::Downloadable;
        let media = self.media_for_message(message_id).await?;
        let location = media
            .to_raw_input_location()
            .ok_or_else(|| "telegram document has no download location".to_string())?;
        let dc_id = media.dc_id();
        let mut out = Vec::with_capacity(len as usize);
        let mut current = offset;
        let end = offset.saturating_add(len);
        while current < end {
            let want = (end - current).min(512 * 1024);
            let limit = want.div_ceil(4096) * 4096;
            let request = tl::functions::upload::GetFile {
                precise: true,
                cdn_supported: false,
                location: location.clone(),
                offset: current as i64,
                limit: limit as i32,
            };
            let result = match dc_id {
                Some(dc) => self.client.invoke_in_dc(dc, &request).await,
                None => self.client.invoke(&request).await,
            }
            .map_err(|err| err.to_string())?;
            let bytes = match result {
                tl::enums::upload::File::File(file) => file.bytes,
                tl::enums::upload::File::CdnRedirect(_) => {
                    return Err("telegram returned a CDN redirect".to_string());
                }
            };
            if bytes.is_empty() {
                break;
            }
            let take = (bytes.len() as u64).min(end - current) as usize;
            out.extend_from_slice(&bytes[..take]);
            current += take as u64;
            if (bytes.len() as u64) < want {
                break;
            }
        }
        Ok(Bytes::from(out))
    }

    async fn delete_messages(&self, message_ids: &[i64]) -> TelegramTransportResult<()> {
        let mut ids = Vec::with_capacity(message_ids.len());
        for message_id in message_ids {
            ids.push(
                i32::try_from(*message_id)
                    .map_err(|_| format!("telegram message id {message_id} is out of range"))?,
            );
        }
        for chunk in ids.chunks(100) {
            self.client
                .delete_messages(self.self_peer(), chunk)
                .await
                .map_err(|err| err.to_string())?;
        }
        Ok(())
    }

    async fn list_saved_messages(&self) -> TelegramTransportResult<Vec<SavedPartMessage>> {
        let mut iter = self.client.iter_messages(self.self_peer());
        let mut messages = Vec::new();
        while let Some(message) = iter.next().await.map_err(|err| err.to_string())? {
            let size = message
                .media()
                .and_then(|media| media.size())
                .unwrap_or_default() as u64;
            messages.push(SavedPartMessage {
                message_id: message.id() as i64,
                caption: message.text().to_string(),
                size,
            });
        }
        Ok(messages)
    }
}
