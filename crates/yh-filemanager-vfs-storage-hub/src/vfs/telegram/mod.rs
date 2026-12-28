pub mod bridge;
pub mod caption;
pub mod config;
pub mod grammers_transport;
pub mod login;
pub mod manager;
pub mod storage;
pub mod transport;

pub use config::{TelegramConnectorConfig, TelegramProxyMode, TELEGRAM_DRIVER};
pub use login::{TelegramLoginFlow, TelegramLoginStatus, TelegramLoginStep};
pub use manager::TelegramBackend;
pub use storage::TelegramStorage;
pub use transport::{
    FakeTelegramTransport, SavedPartMessage, TelegramSignInOutcome, TelegramTransport,
};

#[cfg(test)]
mod tests;
