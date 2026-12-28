use async_trait::async_trait;
use bytes::Bytes;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelegramSignInOutcome {
    Done { user_label: String },
    PasswordRequired { hint: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedPartMessage {
    pub message_id: i64,
    pub caption: String,
    pub size: u64,
}

pub type TelegramTransportResult<T> = Result<T, String>;

#[async_trait]
pub trait TelegramTransport: Send + Sync {
    async fn is_authorized(&self) -> TelegramTransportResult<bool>;
    async fn account_label(&self) -> TelegramTransportResult<Option<String>>;
    async fn request_login_code(&self, phone: &str) -> TelegramTransportResult<()>;
    async fn sign_in(&self, code: &str) -> TelegramTransportResult<TelegramSignInOutcome>;
    async fn check_password(
        &self,
        password: &str,
    ) -> TelegramTransportResult<TelegramSignInOutcome>;
    async fn upload_part_file(
        &self,
        source: &Path,
        offset: u64,
        len: u64,
        file_name: &str,
        caption: &str,
    ) -> TelegramTransportResult<i64>;
    async fn download_part_range(
        &self,
        message_id: i64,
        offset: u64,
        len: u64,
    ) -> TelegramTransportResult<Bytes>;
    async fn delete_messages(&self, message_ids: &[i64]) -> TelegramTransportResult<()>;
    async fn list_saved_messages(&self) -> TelegramTransportResult<Vec<SavedPartMessage>>;
}

#[derive(Debug, Clone)]
struct FakeMessage {
    caption: String,
    data: Vec<u8>,
}

#[derive(Debug, Default)]
struct FakeState {
    authorized: bool,
    phone: Option<String>,
    code_requested: bool,
    password_required: bool,
    next_message_id: i64,
    messages: HashMap<i64, FakeMessage>,
    upload_calls: usize,
    fail_uploads_after: Option<usize>,
    successful_uploads: usize,
}

#[derive(Debug, Default)]
pub struct FakeTelegramTransport {
    state: Mutex<FakeState>,
    expected_code: String,
    expected_password: Option<String>,
}

impl FakeTelegramTransport {
    pub fn new(expected_code: &str, expected_password: Option<&str>) -> Self {
        Self {
            state: Mutex::new(FakeState {
                next_message_id: 1,
                ..FakeState::default()
            }),
            expected_code: expected_code.to_string(),
            expected_password: expected_password.map(str::to_string),
        }
    }

    pub fn authorized() -> Self {
        let transport = Self::new("12345", None);
        if let Ok(mut state) = transport.state.lock() {
            state.authorized = true;
        }
        transport
    }

    pub fn fail_uploads_after(&self, successful: usize) {
        if let Ok(mut state) = self.state.lock() {
            state.fail_uploads_after = Some(successful);
            state.successful_uploads = 0;
        }
    }

    pub fn clear_upload_failure(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.fail_uploads_after = None;
        }
    }

    pub fn upload_calls(&self) -> usize {
        self.state
            .lock()
            .map(|state| state.upload_calls)
            .unwrap_or_default()
    }

    pub fn message_count(&self) -> usize {
        self.state
            .lock()
            .map(|state| state.messages.len())
            .unwrap_or_default()
    }

    pub fn captions(&self) -> Vec<String> {
        let mut captions: Vec<String> = self
            .state
            .lock()
            .map(|state| {
                state
                    .messages
                    .values()
                    .map(|message| message.caption.clone())
                    .collect()
            })
            .unwrap_or_default();
        captions.sort();
        captions
    }
}

#[async_trait]
impl TelegramTransport for FakeTelegramTransport {
    async fn is_authorized(&self) -> TelegramTransportResult<bool> {
        Ok(self
            .state
            .lock()
            .map_err(|_| "fake telegram state poisoned".to_string())?
            .authorized)
    }

    async fn account_label(&self) -> TelegramTransportResult<Option<String>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "fake telegram state poisoned".to_string())?;
        Ok(state
            .authorized
            .then(|| state.phone.clone().unwrap_or_else(|| "fake-account".to_string())))
    }

    async fn request_login_code(&self, phone: &str) -> TelegramTransportResult<()> {
        if phone.trim().is_empty() {
            return Err("phone number is required".to_string());
        }
        let mut state = self
            .state
            .lock()
            .map_err(|_| "fake telegram state poisoned".to_string())?;
        state.phone = Some(phone.to_string());
        state.code_requested = true;
        Ok(())
    }

    async fn sign_in(&self, code: &str) -> TelegramTransportResult<TelegramSignInOutcome> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "fake telegram state poisoned".to_string())?;
        if !state.code_requested {
            return Err("login code was not requested".to_string());
        }
        if code != self.expected_code {
            return Err("invalid login code".to_string());
        }
        if self.expected_password.is_some() {
            state.password_required = true;
            return Ok(TelegramSignInOutcome::PasswordRequired {
                hint: Some("fake hint".to_string()),
            });
        }
        state.authorized = true;
        Ok(TelegramSignInOutcome::Done {
            user_label: state.phone.clone().unwrap_or_else(|| "fake-account".to_string()),
        })
    }

    async fn check_password(
        &self,
        password: &str,
    ) -> TelegramTransportResult<TelegramSignInOutcome> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "fake telegram state poisoned".to_string())?;
        if !state.password_required {
            return Err("two-step verification password was not requested".to_string());
        }
        if Some(password) != self.expected_password.as_deref() {
            return Err("invalid two-step verification password".to_string());
        }
        state.password_required = false;
        state.authorized = true;
        Ok(TelegramSignInOutcome::Done {
            user_label: state.phone.clone().unwrap_or_else(|| "fake-account".to_string()),
        })
    }

    async fn upload_part_file(
        &self,
        source: &Path,
        offset: u64,
        len: u64,
        _file_name: &str,
        caption: &str,
    ) -> TelegramTransportResult<i64> {
        {
            let mut state = self
                .state
                .lock()
                .map_err(|_| "fake telegram state poisoned".to_string())?;
            if !state.authorized {
                return Err("telegram account is not signed in".to_string());
            }
            state.upload_calls += 1;
            if let Some(limit) = state.fail_uploads_after
                && state.successful_uploads >= limit
            {
                return Err("simulated upload interruption".to_string());
            }
        }
        let mut file = tokio::fs::File::open(source)
            .await
            .map_err(|err| err.to_string())?;
        file.seek(std::io::SeekFrom::Start(offset))
            .await
            .map_err(|err| err.to_string())?;
        let mut data = Vec::with_capacity(len as usize);
        file.take(len)
            .read_to_end(&mut data)
            .await
            .map_err(|err| err.to_string())?;
        if data.len() as u64 != len {
            return Err("source file ended before the part was fully read".to_string());
        }
        let mut state = self
            .state
            .lock()
            .map_err(|_| "fake telegram state poisoned".to_string())?;
        let message_id = state.next_message_id;
        state.next_message_id += 1;
        state.successful_uploads += 1;
        state.messages.insert(
            message_id,
            FakeMessage {
                caption: caption.to_string(),
                data,
            },
        );
        Ok(message_id)
    }

    async fn download_part_range(
        &self,
        message_id: i64,
        offset: u64,
        len: u64,
    ) -> TelegramTransportResult<Bytes> {
        let state = self
            .state
            .lock()
            .map_err(|_| "fake telegram state poisoned".to_string())?;
        let message = state
            .messages
            .get(&message_id)
            .ok_or_else(|| format!("telegram message {message_id} not found"))?;
        let start = offset as usize;
        if start > message.data.len() {
            return Ok(Bytes::new());
        }
        let end = start
            .saturating_add(len as usize)
            .min(message.data.len());
        Ok(Bytes::copy_from_slice(&message.data[start..end]))
    }

    async fn delete_messages(&self, message_ids: &[i64]) -> TelegramTransportResult<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "fake telegram state poisoned".to_string())?;
        for message_id in message_ids {
            state.messages.remove(message_id);
        }
        Ok(())
    }

    async fn list_saved_messages(&self) -> TelegramTransportResult<Vec<SavedPartMessage>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "fake telegram state poisoned".to_string())?;
        let mut messages: Vec<SavedPartMessage> = state
            .messages
            .iter()
            .map(|(message_id, message)| SavedPartMessage {
                message_id: *message_id,
                caption: message.caption.clone(),
                size: message.data.len() as u64,
            })
            .collect();
        messages.sort_by_key(|message| message.message_id);
        Ok(messages)
    }
}
