use thiserror::Error;
#[derive(Debug, Error)]
pub enum CacheError {
    #[error("Memory limit exceeded: {0}")]
    MemoryLimitExceeded(String),
    #[error("Backend error: {0}")]
    BackendError(String),
    #[error("Connection error: {0}")]
    ConnectionError(String),
    #[error("Config error: {0}")]
    ConfigError(String),
    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),
    #[error("Redis error: {0}")]
    RedisError(#[from] redis::RedisError),
    #[error("Cache system not initialized")]
    NotInitialized,
    #[error("Key not found: {0}")]
    KeyNotFound(String),
    #[error("Internal error: {0}")]
    Internal(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("TOML error: {0}")]
    Toml(#[from] toml::de::Error),
}
impl CacheError {
    pub fn config_error(msg: impl Into<String>) -> Self {
        Self::ConfigError(msg.into())
    }
}
pub type Result<T> = std::result::Result<T, CacheError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_error_display() {
        let err = CacheError::MemoryLimitExceeded("100MB".to_string());
        assert_eq!(format!("{}", err), "Memory limit exceeded: 100MB");

        let err = CacheError::BackendError("connection refused".to_string());
        assert_eq!(format!("{}", err), "Backend error: connection refused");

        let err = CacheError::ConnectionError("timeout".to_string());
        assert_eq!(format!("{}", err), "Connection error: timeout");

        let err = CacheError::ConfigError("invalid format".to_string());
        assert_eq!(format!("{}", err), "Config error: invalid format");

        let err = CacheError::NotInitialized;
        assert_eq!(format!("{}", err), "Cache system not initialized");

        let err = CacheError::KeyNotFound("user:123".to_string());
        assert_eq!(format!("{}", err), "Key not found: user:123");

        let err = CacheError::Internal("unexpected state".to_string());
        assert_eq!(format!("{}", err), "Internal error: unexpected state");
    }

    #[test]
    fn test_cache_error_config_error_helper() {
        let err = CacheError::config_error("missing required field");
        assert!(matches!(err, CacheError::ConfigError(msg) if msg == "missing required field"));
    }

    #[test]
    fn test_cache_error_from_serde_json_error() {
        let json_err = serde_json::from_str::<serde_json::Value>("invalid json");
        let err: CacheError = json_err.unwrap_err().into();
        assert!(matches!(err, CacheError::SerializationError(_)));
    }

    #[test]
    fn test_cache_error_from_io_error() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
        let err: CacheError = io_err.into();
        assert!(matches!(err, CacheError::Io(e) if e.kind() == std::io::ErrorKind::NotFound));
    }

    #[test]
    fn test_cache_error_debug() {
        let err = CacheError::KeyNotFound("test-key".to_string());
        let debug_str = format!("{:?}", err);
        assert!(debug_str.contains("KeyNotFound"));
        assert!(debug_str.contains("test-key"));
    }

    #[test]
    fn test_result_type() {
        fn returns_result() -> Result<String> {
            Ok("success".to_string())
        }
        fn returns_error() -> Result<String> {
            Err(CacheError::NotInitialized)
        }

        assert!(returns_result().is_ok());
        assert!(returns_error().is_err());
    }
}
