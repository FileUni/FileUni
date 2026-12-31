use ::tklog::*;
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use tokio::sync::{RwLock, broadcast};
pub use yh_config_infra::ConfigDoc;


type LogObserver = Arc<dyn Fn(&str, &str) + Send + Sync>;

type LogSender = broadcast::Sender<(Arc<str>, Arc<str>)>;
static LOG_BROADCAST: Lazy<RwLock<Option<LogSender>>> = Lazy::new(|| RwLock::new(None));

static LOG_OBSERVERS: Lazy<RwLock<Vec<LogObserver>>> = Lazy::new(|| RwLock::new(Vec::new()));

static LOG_BROADCAST_ENABLED: AtomicBool = AtomicBool::new(false);

static LOG_OBSERVER_COUNT: AtomicUsize = AtomicUsize::new(0);


pub async fn init_log_broadcast(buffer_size: usize) {
    let (tx, _rx) = broadcast::channel(buffer_size);
    let mut broadcast = LOG_BROADCAST.write().await;
    *broadcast = Some(tx);
    LOG_BROADCAST_ENABLED.store(true, Ordering::Release);
}


pub async fn subscribe_logs() -> Option<broadcast::Receiver<(Arc<str>, Arc<str>)>> {
    let broadcast = LOG_BROADCAST.read().await;
    broadcast.as_ref().map(|tx| tx.subscribe())
}


pub async fn add_log_observer<F>(observer: F)
where
    F: Fn(&str, &str) + Send + Sync + 'static,
{
    let mut observers = LOG_OBSERVERS.write().await;
    observers.push(Arc::new(observer));
    LOG_OBSERVER_COUNT.store(observers.len(), Ordering::Release);
}


pub async fn clear_log_observers() {
    let mut observers = LOG_OBSERVERS.write().await;
    observers.clear();
    LOG_OBSERVER_COUNT.store(0, Ordering::Release);
}


async fn broadcast_log(level: Arc<str>, message: Arc<str>) {

    let observers = LOG_OBSERVERS.read().await;
    for observer in observers.iter() {
        observer(&level, &message);
    }
    drop(observers);


    let broadcast = LOG_BROADCAST.read().await;
    if let Some(sender) = broadcast.as_ref() {
        let _ = sender.send((level, message));
    }
}


static CURRENT_LEVEL: std::sync::atomic::AtomicI8 = std::sync::atomic::AtomicI8::new(2);

static INIT_ONCE: Once = Once::new();

static USE_ASYNC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn str_to_level_val(level: &str) -> i8 {
    let bytes = level.as_bytes();
    match bytes.len() {
        4 if bytes.eq_ignore_ascii_case(b"warn") => 1,
        4 if bytes.eq_ignore_ascii_case(b"info") => 2,
        5 if bytes.eq_ignore_ascii_case(b"error") => 0,
        5 if bytes.eq_ignore_ascii_case(b"debug") => 3,
        5 if bytes.eq_ignore_ascii_case(b"trace") => 4,
        _ => 2,
    }
}

#[inline]
fn should_broadcast_log() -> bool {
    if LOG_OBSERVER_COUNT.load(Ordering::Acquire) > 0 {
        return true;
    }
    LOG_BROADCAST_ENABLED.load(Ordering::Acquire)
}

#[inline]
fn emit_log(level_val: i8, message: &str) {


    #[cfg(unix)]
    unsafe {

        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }

    if level_val == 0 {
        error!(message);
    } else if level_val == 1 {
        warn!(message);
    } else if level_val == 2 {
        info!(message);
    } else if level_val == 3 {
        debug!(message);
    } else if level_val == 4 {
        trace!(message);
    } else {
        info!(message);
    }
}

fn level_val_to_tk(val: i8) -> LEVEL {
    match val {
        0 => LEVEL::Error,
        1 => LEVEL::Warn,
        2 => LEVEL::Info,
        3 => LEVEL::Debug,
        4 => LEVEL::Trace,
        _ => LEVEL::Info,
    }
}

static CURRENT_CONFIG: Lazy<RwLock<Option<Arc<LogConfig>>>> = Lazy::new(|| RwLock::new(None));


async fn update_config_copy(config: LogConfig) {
    let mut w = CURRENT_CONFIG.write().await;
    *w = Some(Arc::new(config));
}


fn internal_init(config: LogConfig) {

    if let Err(e) = config.validate() {
        eprintln!("Log configuration validation failed: {}", e);
        std::process::exit(1);
    }
    let config_ref = &config;

    let log_level = yh_config_infra::config_require_str!(config_ref.log_level, "log", "log_level");
    let level_val = str_to_level_val(log_level);
    CURRENT_LEVEL.store(level_val, std::sync::atomic::Ordering::SeqCst);
    let tk_level = level_val_to_tk(level_val);


    let log_template =
        yh_config_infra::config_require_str!(config_ref.log_template, "log", "log_template");
    let template = if log_template.ends_with('\n') {
        log_template.to_string()
    } else {
        let mut s = String::with_capacity(log_template.len() + 1);
        s.push_str(log_template);
        s.push('\n');
        s
    };

    let enable_async =
        *yh_config_infra::config_require!(config_ref.enable_async, "log", "enable_async");
    if enable_async {

        USE_ASYNC.store(true, std::sync::atomic::Ordering::SeqCst);
        let async_log = ASYNC_LOG;
        async_log
            .set_console(true)
            .set_level(tk_level)
            .set_format(Format::LevelFlag | Format::Time | Format::ShortFileName)
            .set_formatter(&template);
        let enable_file_log =
            *yh_config_infra::config_require!(config_ref.enable_file_log, "log", "enable_file_log");
        let log_file = yh_config_infra::config_require_str!(config_ref.log_file, "log", "log_file");
        if enable_file_log && !log_file.is_empty() {
            if let Some(parent) = Path::new(log_file)
                .parent()
                .filter(|p| !p.as_os_str().is_empty() && !p.exists())
                && let Err(e) = std::fs::create_dir_all(parent)
            {
                eprintln!("Failed to create log directory {:?}: {}", parent, e);
            }
            let log_file_path = log_file.to_owned();
            let max_size =
                *yh_config_infra::config_require!(config_ref.log_max_size, "log", "log_max_size");
            let max_files =
                *yh_config_infra::config_require!(config_ref.log_max_files, "log", "log_max_files");
            let compress =
                *yh_config_infra::config_require!(config_ref.log_compress, "log", "log_compress");
            tokio::spawn(async move {
                let async_log = ASYNC_LOG;
                let _ = tokio::time::timeout(
                    std::time::Duration::from_secs(30),
                    async_log.set_cutmode_by_size(&log_file_path, max_size, max_files, compress),
                )
                .await;
            });
        }
    } else {
        USE_ASYNC.store(false, std::sync::atomic::Ordering::SeqCst);
        let log = LOG;
        log.set_console(true)
            .set_level(tk_level)
            .set_format(Format::LevelFlag | Format::Time | Format::ShortFileName)
            .set_formatter(&template);
        let enable_file_log =
            *yh_config_infra::config_require!(config_ref.enable_file_log, "log", "enable_file_log");
        let log_file = yh_config_infra::config_require_str!(config_ref.log_file, "log", "log_file");
        if enable_file_log && !log_file.is_empty() {
            if let Some(parent) = Path::new(log_file)
                .parent()
                .filter(|p| !p.as_os_str().is_empty() && !p.exists())
                && let Err(e) = std::fs::create_dir_all(parent)
            {
                eprintln!("Failed to create log directory {:?}: {}", parent, e);
            }
            let max_size =
                *yh_config_infra::config_require!(config_ref.log_max_size, "log", "log_max_size");
            let max_files =
                *yh_config_infra::config_require!(config_ref.log_max_files, "log", "log_max_files");
            let compress =
                *yh_config_infra::config_require!(config_ref.log_compress, "log", "log_compress");
            let _ = log.set_cutmode_by_size(log_file, max_size, max_files, compress);
        }
    }


    futures::executor::block_on(update_config_copy(config));
}


#[allow(clippy::borrow_interior_mutable_const)]
pub fn init(level: &str) {
    INIT_ONCE.call_once(|| {
        let level_val = str_to_level_val(level);
        CURRENT_LEVEL.store(level_val, std::sync::atomic::Ordering::SeqCst);
        let tk_level = level_val_to_tk(level_val);
        LOG.set_console(true)
            .set_level(tk_level)
            .set_format(Format::LevelFlag | Format::Time | Format::ShortFileName);
    });
}


pub fn init_full(config: LogConfig) {
    internal_init(config);
}


pub fn yhlog(level: &str, message: &str) {
    let level_val = str_to_level_val(level);
    if level_val <= CURRENT_LEVEL.load(std::sync::atomic::Ordering::SeqCst) {

        if should_broadcast_log() {
            let level_owned: Arc<str> = level.into();
            let message_owned: Arc<str> = message.into();
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(async move {
                    broadcast_log(level_owned, message_owned).await;
                });
            } else {
                futures::executor::block_on(broadcast_log(level_owned, message_owned));
            }
        }

        emit_log(level_val, message);
    }
}


pub fn get_log_level() -> String {
    let level = match CURRENT_LEVEL.load(std::sync::atomic::Ordering::SeqCst) {
        0 => "error",
        1 => "warn",
        2 => "info",
        3 => "debug",
        4 => "trace",
        _ => "info",
    };
    level.to_string()
}


#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc, Clone)]
pub struct LogConfig {
    #[config(
        desc_zh = "日志级别 (trace, debug, info, warn, error)",
        desc_en = "Log level",
        example = "info"
    )]
    pub log_level: Option<Arc<str>>,
    #[config(
        desc_zh = "是否启用文件日志",
        desc_en = "Enable file logging",
        example = "false"
    )]
    pub enable_file_log: Option<bool>,
    #[config(
        desc_zh = "日志文件路径",
        desc_en = "Log file path",
        example = "{RUNTIMEDIR}/logs/fileuni.log"
    )]
    pub log_file: Option<Arc<str>>,
    #[config(
        desc_zh = "单个日志文件最大大小（字节）",
        desc_en = "Max size per log file",
        example = "10485760"
    )]
    pub log_max_size: Option<u64>,
    #[config(
        desc_zh = "保留的历史日志文件数量",
        desc_en = "Number of historical log files to keep",
        example = "10"
    )]
    pub log_max_files: Option<u32>,
    #[config(
        desc_zh = "是否压缩历史日志文件",
        desc_en = "Compress historical logs",
        example = "true"
    )]
    pub log_compress: Option<bool>,
    #[config(
        desc_zh = "是否启用异步日志",
        desc_en = "Enable async logging",
        example = "false"
    )]
    pub enable_async: Option<bool>,
    #[config(
        desc_zh = "日志格式模板",
        desc_en = "Log format template",
        example = "{level} {time} {module} {message}\\n"
    )]
    pub log_template: Option<Arc<str>>,
}

impl LogConfig {
    pub fn validate(&self) -> Result<(), String> {
        let s = "log";
        yh_config_infra::config_check_not_empty!(self.log_level, s, "log_level");
        yh_config_infra::config_check_gt_zero!(self.log_max_size, s, "log_max_size");
        yh_config_infra::config_check_not_empty!(self.log_template, s, "log_template");

        if let Some(true) = self.enable_file_log {
            yh_config_infra::config_check_not_empty!(self.log_file, s, "log_file");
        }

        let valid_levels = ["trace", "debug", "info", "warn", "error"];
        let level = match self.log_level.as_ref() {
            Some(v) => v.to_lowercase(),
            None => return Err("log_level is required".to_string()),
        };
        if !valid_levels.contains(&level.as_str()) {
            return Err(format!(
                "log_level has invalid value '{}' (must be one of: trace, debug, info, warn, error)",
                level
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LogAppConfig {
    pub log: LogConfig,
}

impl LogAppConfig {
    pub fn to_yaml_string(&self, _prefix: &str) -> String {
        let mut yaml = String::new();
        yaml.push_str("log:\n");
        yaml.push_str("# 日志级别 (trace, debug, info, warn, error) / Log level (trace, debug, info, warn, error)\n");
        let log_level =
            yh_config_infra::config_require_str!(self.log.log_level, "log", "log_level");
        yaml.push_str(&format!("  log_level: \"{}\"\n", log_level));
        yaml.push_str(
            "# 是否启用文件日志 (true/false) / Whether to enable file logging (true/false)\n",
        );
        let enable_file_log =
            *yh_config_infra::config_require!(self.log.enable_file_log, "log", "enable_file_log");
        yaml.push_str(&format!("  enable_file_log: {}\n", enable_file_log));
        yaml.push_str("# 日志文件路径 / Log file path\n");
        let log_file = yh_config_infra::config_require_str!(self.log.log_file, "log", "log_file");
        yaml.push_str(&format!("  log_file: \"{}\"\n", log_file));
        yaml.push_str("# 单个日志文件最大大小（字节） / Maximum size of single log file (bytes)\n");
        let log_max_size =
            *yh_config_infra::config_require!(self.log.log_max_size, "log", "log_max_size");
        yaml.push_str(&format!("  log_max_size: {}\n", log_max_size));
        yaml.push_str("# 保留的历史日志文件数量 / Number of historical log files to keep\n");
        let log_max_files =
            *yh_config_infra::config_require!(self.log.log_max_files, "log", "log_max_files");
        yaml.push_str(&format!("  log_max_files: {}\n", log_max_files));
        yaml.push_str("# 是否压缩历史日志文件 / Whether to compress historical log files\n");
        let log_compress =
            *yh_config_infra::config_require!(self.log.log_compress, "log", "log_compress");
        yaml.push_str(&format!("  log_compress: {}\n", log_compress));
        yaml.push_str("# 是否启用异步日志 / Whether to enable async logging\n");
        let enable_async =
            *yh_config_infra::config_require!(self.log.enable_async, "log", "enable_async");
        yaml.push_str(&format!("  enable_async: {}\n", enable_async));
        yaml.push_str("# 日志格式模板 / Log format template\n");
        let log_template =
            yh_config_infra::config_require_str!(self.log.log_template, "log", "log_template");
        yaml.push_str(&format!("  log_template: \"{}\"\n", log_template));
        yaml
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_str_to_level_val() {
        assert_eq!(str_to_level_val("error"), 0);
        assert_eq!(str_to_level_val("WARN"), 1);
        assert_eq!(str_to_level_val("Info"), 2);
        assert_eq!(str_to_level_val("debug"), 3);
        assert_eq!(str_to_level_val("trace"), 4);
        assert_eq!(str_to_level_val("unknown"), 2);
    }
    #[test]
    fn test_log_config_validation() {
        let config = LogConfig {
            log_level: Some("info".into()),
            enable_file_log: Some(false),
            log_template: Some("{message}".into()),
            log_file: None,
            log_max_size: Some(1024),
            log_max_files: Some(10),
            log_compress: Some(true),
            enable_async: Some(false),
        };
        assert!(config.validate().is_ok());
    }
}
