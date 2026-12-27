use thiserror::Error;
#[derive(Debug, Error)]
pub enum CaptchaError {
    #[error("Configuration error: {0}")]
    Config(String),
    #[error("Cache error: {0}")]
    Cache(#[from] yh_fast_kv_storage_hub::error::CacheError),
    #[error("Verification failed: {0}")]
    Verification(String),
    #[error("Rate limit exceeded: {0}")]
    RateLimit(String),
    #[error("Encryption error: {0}")]
    Encryption(String),
    #[error("Message sending failed: {0}")]
    MessageSend(String),
    #[error("Internal error: {0}")]
    Internal(String),
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("Blocking task error: {0}")]
    BlockingTask(String),
    #[error("Invalid target: {0}")]
    InvalidTarget(String),
}
impl CaptchaError {
    pub fn biz_code(&self) -> &'static str {
        match self {
            CaptchaError::RateLimit(_) => "TOO_MANY_ATTEMPTS",
            CaptchaError::Verification(_) => "INVALID_CAPTCHA",
            CaptchaError::Encryption(msg) if msg == "DECRYPTION_TIMEOUT" => "SECURITY_TIMEOUT",
            CaptchaError::InvalidTarget(_) => "INVALID_PARAMETER",
            CaptchaError::Config(_) => "INTERNAL_CONFIG_ERROR",
            CaptchaError::MessageSend(_) => "MESSAGE_SEND_FAILED",
            _ => "INTERNAL_ERROR",
        }
    }
}
impl From<String> for CaptchaError {
    fn from(s: String) -> Self {
        CaptchaError::Internal(s)
    }
}
impl From<&str> for CaptchaError {
    fn from(s: &str) -> Self {
        CaptchaError::Internal(s.to_string())
    }
}
