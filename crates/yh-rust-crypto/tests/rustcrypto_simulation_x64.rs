#[cfg(target_arch = "x86_64")]
mod rustcrypto_simulation_x64_tests {
    use std::sync::{Arc, Once};

    use yh_rust_crypto::Backend;

    static INSTALL_RUSTCRYPTO_PROVIDER: Once = Once::new();

    fn install_rustcrypto_provider_for_simulation() {
        INSTALL_RUSTCRYPTO_PROVIDER.call_once(|| {
            let _ = rustls_rustcrypto::provider().install_default();
        });
    }

    #[test]
    fn x64_policy_is_aws_lc_but_simulation_forces_rustcrypto_provider() {
        assert_eq!(yh_rust_crypto::selected_backend(), Backend::AwsLcRs);
        install_rustcrypto_provider_for_simulation();

        let provider = yh_rust_crypto::rustls::crypto::CryptoProvider::get_default();
        assert!(provider.is_some());
    }

    #[test]
    fn x64_simulation_rustls_smoke() {
        install_rustcrypto_provider_for_simulation();

        let cfg = yh_rust_crypto::rustls::ClientConfig::builder()
            .with_root_certificates(yh_rust_crypto::rustls::RootCertStore::empty())
            .with_no_client_auth();
        let schemes = cfg
            .crypto_provider()
            .signature_verification_algorithms
            .supported_schemes();
        assert!(!schemes.is_empty());
    }

    #[test]
    fn x64_simulation_reqwest_rustls_smoke() {
        install_rustcrypto_provider_for_simulation();
        let client = reqwest::Client::builder().build();
        assert!(client.is_ok());
    }

    #[test]
    fn x64_simulation_redis_rustls_smoke() {
        install_rustcrypto_provider_for_simulation();
        let client = redis::Client::open("rediss://127.0.0.1:1");
        assert!(client.is_ok());
    }

    #[test]
    fn x64_simulation_tungstenite_rustls_smoke() {
        install_rustcrypto_provider_for_simulation();
        let cfg = yh_rust_crypto::rustls::ClientConfig::builder()
            .with_root_certificates(yh_rust_crypto::rustls::RootCertStore::empty())
            .with_no_client_auth();
        let _ = tokio_tungstenite::Connector::Rustls(Arc::new(cfg));
    }
}
