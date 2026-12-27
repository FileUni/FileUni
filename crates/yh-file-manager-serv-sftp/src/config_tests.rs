#[cfg(test)]
mod sftp_config_tests {
    use crate::config::{SftpAppConfig, SftpConfig};

    #[tokio::test]
    async fn test_sftp_config_defaults() {
        let cfg = SftpConfig::default();
        assert_eq!(cfg.enabled, None);
        assert_eq!(cfg.port, None);
        assert_eq!(cfg.server, None);
    }

    fn valid_cfg() -> SftpAppConfig {
        SftpAppConfig {
            file_manager_sftp: SftpConfig {
                enabled: Some(true),
                server: Some("127.0.0.1".to_string()),
                port: Some(19022),
                host_key: Some("dummy-key".to_string()),
                host_key_type: Some("ed25519".to_string()),
                max_auth_attempts: Some(3),
                session_timeout: Some(3600),
                max_connections: Some(20),
                worker_threads: Some(2),
            },
        }
    }

    #[test]
    fn test_sftp_config_validate_accepts_valid_values() {
        let cfg = valid_cfg();
        let mut errors = Vec::new();
        cfg.validate(&mut errors);
        assert!(errors.is_empty());
    }

    #[test]
    fn test_sftp_config_validate_rejects_zero_limits() {
        let mut cfg = valid_cfg();
        cfg.file_manager_sftp.max_connections = Some(0);
        cfg.file_manager_sftp.worker_threads = Some(0);

        let mut errors = Vec::new();
        cfg.validate(&mut errors);
        let merged = errors.join("|");

        assert!(merged.contains("max_connections"));
        assert!(merged.contains("worker_threads"));
    }
}
