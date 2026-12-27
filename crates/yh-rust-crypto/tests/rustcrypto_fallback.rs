#[cfg(not(any(
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ),
    all(target_os = "android", target_arch = "aarch64"),
    all(
        target_os = "windows",
        any(target_arch = "x86_64", target_arch = "x86")
    ),
    all(
        target_os = "macos",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ),
    all(target_os = "freebsd", target_arch = "x86_64"),
    all(target_os = "netbsd", target_arch = "x86_64")
)))]
mod rustcrypto_fallback_tests {
    use std::sync::Arc;

    use yh_rust_crypto::{Backend, default_provider, install_default_provider, selected_backend};

    #[test]
    fn fallback_target_selects_rustcrypto_backend() {
        assert_eq!(selected_backend(), Backend::RustCrypto);
    }

    #[test]
    fn fallback_target_installs_rustcrypto_provider() {
        let install_result = install_default_provider();
        assert!(install_result.is_ok());
        let backend = install_result.ok();
        assert_eq!(backend, Some(Backend::RustCrypto));

        let provider_result = default_provider();
        assert!(provider_result.is_ok());
        if let Ok(provider) = provider_result {
            assert!(
                !provider
                    .signature_verification_algorithms
                    .supported_schemes()
                    .is_empty()
            );
        }
    }

    #[test]
    fn fallback_target_reqwest_rustls_smoke() {
        let install_result = install_default_provider();
        assert!(install_result.is_ok());

        let client_result = reqwest::Client::builder().build();
        assert!(client_result.is_ok());
    }

    #[test]
    fn fallback_target_redis_rustls_smoke() {
        let install_result = install_default_provider();
        assert!(install_result.is_ok());

        let client_result = redis::Client::open("rediss://127.0.0.1:1");
        assert!(client_result.is_ok());
    }

    #[test]
    fn fallback_target_tungstenite_rustls_connector_smoke() {
        let install_result = install_default_provider();
        assert!(install_result.is_ok());

        let config = yh_rust_crypto::rustls::ClientConfig::builder()
            .with_root_certificates(yh_rust_crypto::rustls::RootCertStore::empty())
            .with_no_client_auth();
        let _ = tokio_tungstenite::Connector::Rustls(Arc::new(config));
    }

    #[cfg(feature = "sqlx-tls")]
    #[test]
    fn fallback_target_sqlx_compile_smoke() {
        let _ = sqlx::postgres::PgConnectOptions::new();
        let _ = sqlx::sqlite::SqliteConnectOptions::new();
    }

    #[cfg(feature = "russh-backend")]
    #[test]
    fn fallback_target_russh_compile_smoke() {
        let _ = yh_rust_crypto::russh::client::Config::default();
    }
}
