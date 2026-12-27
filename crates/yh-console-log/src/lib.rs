pub mod console_logger;
pub use console_logger::{
    LogAppConfig, LogConfig, add_log_observer, clear_log_observers, init, init_full,
    init_log_broadcast, subscribe_logs, yhlog,
};

pub mod config {
    pub use super::{LogAppConfig, LogConfig};
    pub async fn update_logger_config(config: LogConfig) {
        super::init_full(config);
    }
}
