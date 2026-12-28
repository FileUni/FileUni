use super::transport::{TelegramSignInOutcome, TelegramTransport};
use serde::Serialize;
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TelegramLoginStep {
    Phone,
    Code,
    Password,
    Done,
}

#[derive(Debug, Clone, Serialize)]
pub struct TelegramLoginStatus {
    pub configured: bool,
    pub authorized: bool,
    pub step: TelegramLoginStep,
    pub account_label: Option<String>,
    pub password_hint: Option<String>,
}

#[derive(Debug)]
struct LoginState {
    step: TelegramLoginStep,
    password_hint: Option<String>,
}

pub struct TelegramLoginFlow {
    transport: Arc<dyn TelegramTransport>,
    state: Mutex<LoginState>,
}

impl TelegramLoginFlow {
    pub fn new(transport: Arc<dyn TelegramTransport>) -> Self {
        Self {
            transport,
            state: Mutex::new(LoginState {
                step: TelegramLoginStep::Phone,
                password_hint: None,
            }),
        }
    }

    pub fn transport(&self) -> Arc<dyn TelegramTransport> {
        Arc::clone(&self.transport)
    }

    pub async fn status(&self) -> Result<TelegramLoginStatus, String> {
        let authorized = self.transport.is_authorized().await?;
        let account_label = if authorized {
            self.transport.account_label().await?
        } else {
            None
        };
        let mut state = self.state.lock().await;
        if authorized {
            state.step = TelegramLoginStep::Done;
            state.password_hint = None;
        } else if state.step == TelegramLoginStep::Done {
            state.step = TelegramLoginStep::Phone;
        }
        Ok(TelegramLoginStatus {
            configured: true,
            authorized,
            step: state.step,
            account_label,
            password_hint: state.password_hint.clone(),
        })
    }

    pub async fn request_code(&self, phone: &str) -> Result<TelegramLoginStatus, String> {
        if phone.trim().is_empty() {
            return Err("phone number is required".to_string());
        }
        self.transport.request_login_code(phone.trim()).await?;
        let mut state = self.state.lock().await;
        state.step = TelegramLoginStep::Code;
        state.password_hint = None;
        drop(state);
        self.status().await
    }

    pub async fn submit_code(&self, code: &str) -> Result<TelegramLoginStatus, String> {
        {
            let state = self.state.lock().await;
            if state.step != TelegramLoginStep::Code {
                return Err("request a login code before submitting it".to_string());
            }
        }
        if code.trim().is_empty() {
            return Err("login code is required".to_string());
        }
        match self.transport.sign_in(code.trim()).await? {
            TelegramSignInOutcome::Done { .. } => {
                let mut state = self.state.lock().await;
                state.step = TelegramLoginStep::Done;
                state.password_hint = None;
            }
            TelegramSignInOutcome::PasswordRequired { hint } => {
                let mut state = self.state.lock().await;
                state.step = TelegramLoginStep::Password;
                state.password_hint = hint;
            }
        }
        self.status().await
    }

    pub async fn submit_password(&self, password: &str) -> Result<TelegramLoginStatus, String> {
        {
            let state = self.state.lock().await;
            if state.step != TelegramLoginStep::Password {
                return Err(
                    "two-step verification password is not required at this step".to_string(),
                );
            }
        }
        if password.is_empty() {
            return Err("two-step verification password is required".to_string());
        }
        match self.transport.check_password(password).await? {
            TelegramSignInOutcome::Done { .. } => {
                let mut state = self.state.lock().await;
                state.step = TelegramLoginStep::Done;
                state.password_hint = None;
            }
            TelegramSignInOutcome::PasswordRequired { hint } => {
                let mut state = self.state.lock().await;
                state.step = TelegramLoginStep::Password;
                state.password_hint = hint;
            }
        }
        self.status().await
    }
}
