#![cfg_attr(docsrs, feature(doc_cfg))]

use std::sync::{Arc, OnceLock};
use thiserror::Error;

static PROVIDER_INSTALLED: OnceLock<Backend> = OnceLock::new();


#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("Failed to install crypto provider: {0}")]
    InstallFailed(String),
    #[error("Rustls crypto provider is not available")]
    ProviderUnavailable,
    #[error("Failed to load signing key: {0}")]
    KeyLoadFailed(String),
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {

    AwsLcRs,

    RustCrypto,
}

impl Backend {

    pub fn name(&self) -> &'static str {
        match self {
            Backend::AwsLcRs => "aws-lc-rs",
            Backend::RustCrypto => "rustcrypto",
        }
    }
}


pub fn install_default_provider() -> Result<Backend, CryptoError> {
    if let Some(&backend) = PROVIDER_INSTALLED.get() {
        return Ok(backend);
    }

    let backend = selected_backend();

    #[cfg(any(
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
    ))]
    let install_result = rustls::crypto::aws_lc_rs::default_provider().install_default();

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
    let install_result = rustls_rustcrypto::provider().install_default();

    match install_result {
        Ok(()) => {
            let _ = PROVIDER_INSTALLED.set(backend);
            log::info!("Installed rustls crypto provider: {}", backend.name());
            Ok(backend)
        }
        Err(_) => {

            if rustls::crypto::CryptoProvider::get_default().is_some() {
                let _ = PROVIDER_INSTALLED.set(backend);
                Ok(backend)
            } else {
                Err(CryptoError::InstallFailed(format!(
                    "backend={}",
                    backend.name()
                )))
            }
        }
    }
}


pub fn selected_backend() -> Backend {
    #[cfg(any(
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
    ))]
    {
        Backend::AwsLcRs
    }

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
    {
        Backend::RustCrypto
    }
}


pub fn default_provider() -> Result<&'static Arc<rustls::crypto::CryptoProvider>, CryptoError> {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        install_default_provider()?;
    }
    rustls::crypto::CryptoProvider::get_default().ok_or(CryptoError::ProviderUnavailable)
}


pub fn load_signing_key(
    key_der: rustls::pki_types::PrivateKeyDer<'static>,
) -> Result<Arc<dyn rustls::sign::SigningKey>, CryptoError> {
    let provider = default_provider()?;
    provider
        .key_provider
        .load_private_key(key_der)
        .map_err(|e| CryptoError::KeyLoadFailed(e.to_string()))
}


pub fn build_certified_key(
    cert_chain: Vec<rustls::pki_types::CertificateDer<'static>>,
    key_der: rustls::pki_types::PrivateKeyDer<'static>,
) -> Result<rustls::sign::CertifiedKey, CryptoError> {
    let provider = default_provider()?;
    rustls::sign::CertifiedKey::from_der(cert_chain, key_der, provider.as_ref())
        .map_err(|e| CryptoError::KeyLoadFailed(e.to_string()))
}


#[cfg(feature = "russh-backend")]
pub use russh;


pub use rustls;


pub use tokio_rustls;

pub mod crypto {


    pub use aes_gcm::aead::{Aead, AeadCore};
    pub use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
    pub use argon2;
    pub use base64;
    pub use hmac::{Hmac, Mac};
    pub use pbkdf2;
    pub use rand;
    pub use sha2::{Digest, Sha256, Sha384, Sha512};


    pub fn sha256(data: &[u8]) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(data);
        hasher.finalize().into()
    }


    pub fn fill_random_bytes(dest: &mut [u8]) {
        use rand::RngCore;
        rand::thread_rng().fill_bytes(dest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backend_name() {
        assert_eq!(Backend::AwsLcRs.name(), "aws-lc-rs");
        assert_eq!(Backend::RustCrypto.name(), "rustcrypto");
    }

    #[test]
    fn test_backend_equality() {
        assert_eq!(Backend::AwsLcRs, Backend::AwsLcRs);
        assert_eq!(Backend::RustCrypto, Backend::RustCrypto);
        assert_ne!(Backend::AwsLcRs, Backend::RustCrypto);
    }

    #[test]
    fn test_selected_backend_returns_valid_backend() {
        let backend = selected_backend();

        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        assert_eq!(backend, Backend::AwsLcRs);
    }

    #[test]
    fn test_crypto_sha256_empty() {
        let hash = crypto::sha256(&[]);
        assert_eq!(hash.len(), 32);

        let expected: [u8; 32] = [
            0xe3, 0xb0, 0xc4, 0x42, 0x98, 0xfc, 0x1c, 0x14, 0x9a, 0xfb, 0xf4, 0xc8, 0x99, 0x6f,
            0xb9, 0x24, 0x27, 0xae, 0x41, 0xe4, 0x64, 0x9b, 0x93, 0x4c, 0xa4, 0x95, 0x99, 0x1b,
            0x78, 0x52, 0xb8, 0x55,
        ];
        assert_eq!(hash, expected);
    }

    #[test]
    fn test_crypto_sha256_hello() {
        let hash = crypto::sha256(b"hello");
        assert_eq!(hash.len(), 32);

        let expected: [u8; 32] = [
            0x2c, 0xf2, 0x4d, 0xba, 0x5f, 0xb0, 0xa3, 0x0e, 0x26, 0xe8, 0x3b, 0x2a, 0xc5, 0xb9,
            0xe2, 0x9e, 0x1b, 0x16, 0x1e, 0x5c, 0x1f, 0xa7, 0x42, 0x5e, 0x73, 0x04, 0x33, 0x62,
            0x93, 0x8b, 0x98, 0x24,
        ];
        assert_eq!(hash, expected);
    }

    #[test]
    fn test_crypto_sha256_deterministic() {
        let data = b"test data for hashing";
        let hash1 = crypto::sha256(data);
        let hash2 = crypto::sha256(data);
        assert_eq!(hash1, hash2);
    }

    #[test]
    fn test_crypto_random_bytes_length() {
        let mut bytes = [0u8; 16];
        crypto::fill_random_bytes(&mut bytes);
        assert_eq!(bytes.len(), 16);

        let mut bytes = [0u8; 0];
        crypto::fill_random_bytes(&mut bytes);
        assert_eq!(bytes.len(), 0);

        let mut bytes = [0u8; 1024];
        crypto::fill_random_bytes(&mut bytes);
        assert_eq!(bytes.len(), 1024);
    }

    #[test]
    fn test_crypto_random_bytes_uniqueness() {
        let mut bytes1 = [0u8; 32];
        let mut bytes2 = [0u8; 32];
        crypto::fill_random_bytes(&mut bytes1);
        crypto::fill_random_bytes(&mut bytes2);

        assert_ne!(bytes1, bytes2);
    }

    #[test]
    fn test_crypto_random_bytes_not_all_zeros() {
        let mut bytes = [0u8; 256];
        crypto::fill_random_bytes(&mut bytes);

        assert!(bytes.iter().any(|&b| b != 0));
    }

    #[test]
    fn test_crypto_error_display() {
        let err = CryptoError::InstallFailed("test error".to_string());
        assert_eq!(
            format!("{}", err),
            "Failed to install crypto provider: test error"
        );

        let err = CryptoError::ProviderUnavailable;
        assert_eq!(
            format!("{}", err),
            "Rustls crypto provider is not available"
        );

        let err = CryptoError::KeyLoadFailed("invalid key format".to_string());
        assert_eq!(
            format!("{}", err),
            "Failed to load signing key: invalid key format"
        );
    }

    #[test]
    fn test_install_default_provider_idempotent() {
        let result1 = install_default_provider();
        let result2 = install_default_provider();

        assert!(
            result1.is_ok() && result2.is_ok(),
            "install_default_provider failed: result1={result1:?}, result2={result2:?}"
        );
        if let (Ok(v1), Ok(v2)) = (result1, result2) {
            assert_eq!(v1, v2);
        }
    }

    #[test]
    fn test_default_provider_after_install() {
        install_default_provider().ok();
        let provider = default_provider();
        assert!(provider.is_ok());
    }
}
