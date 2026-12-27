pub mod config;
pub mod entity;
pub mod handlers;
pub mod journal_logger;
pub mod journal_logger_tests;
pub mod types;
pub use journal_logger::{JournalLogger, LogEvent};
use once_cell::sync::OnceCell;
use std::sync::Arc;
pub use types::JournalType;
static GLOBAL_JOURNAL_LOGGER: OnceCell<Arc<JournalLogger>> = OnceCell::new();

pub fn set_global_logger(logger: Arc<JournalLogger>) {
    let _ = GLOBAL_JOURNAL_LOGGER.set(logger);
}

pub fn get_global_logger() -> Option<&'static Arc<JournalLogger>> {
    GLOBAL_JOURNAL_LOGGER.get()
}

pub mod system_actions {
    pub const STARTUP: &str = "STARTUP";
    pub const SHUTDOWN: &str = "SHUTDOWN";
    pub const CONFIG_CHANGE: &str = "CONFIG_CHANGE";
    pub const MAINTENANCE: &str = "MAINTENANCE";
}
