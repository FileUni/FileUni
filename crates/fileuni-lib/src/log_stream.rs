use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::broadcast;

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, Clone)]
#[serde(rename_all = "UPPERCASE")]
pub enum LogLevel {
    Info,
    Warn,
    Error,
    Debug,
    Trace,
}
impl std::fmt::Display for LogLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LogLevel::Info => write!(f, "INFO"),
            LogLevel::Warn => write!(f, "WARN"),
            LogLevel::Error => write!(f, "ERROR"),
            LogLevel::Debug => write!(f, "DEBUG"),
            LogLevel::Trace => write!(f, "TRACE"),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LogEntry {
    pub id: String,
    pub timestamp: DateTime<Utc>,
    pub level: LogLevel,
    pub message: String,
    pub source: Option<String>,
}

pub struct LogStream {

    tx: broadcast::Sender<Arc<LogEntry>>,
}
impl LogStream {

    pub fn new(buffer_size: usize) -> Self {
        let (tx, _) = broadcast::channel(buffer_size);
        Self { tx }
    }


    pub fn subscribe(&self) -> broadcast::Receiver<Arc<LogEntry>> {
        self.tx.subscribe()
    }


    pub fn sender(&self) -> broadcast::Sender<Arc<LogEntry>> {
        self.tx.to_owned()
    }


    pub fn send(&self, entry: LogEntry) -> Result<(), crate::YhCoreError> {
        self.tx
            .send(Arc::new(entry))
            .map(|_| ())
            .map_err(|e| crate::YhCoreError::Other(format!("Failed to send log: {}", e)))
    }
}
impl Default for LogStream {
    fn default() -> Self {
        Self::new(1000)
    }
}

pub struct LogCapture {
    tx: broadcast::Sender<Arc<LogEntry>>,
}
impl LogCapture {
    pub fn new(tx: broadcast::Sender<Arc<LogEntry>>) -> Self {
        Self { tx }
    }


    pub async fn capture(&self, level: &str, message: &str) {
        let entry = LogEntry {
            id: uuid::Uuid::now_v7().to_string(),
            timestamp: Utc::now(),
            level: match level {
                "error" => LogLevel::Error,
                "warn" => LogLevel::Warn,
                "debug" => LogLevel::Debug,
                "trace" => LogLevel::Trace,
                _ => LogLevel::Info,
            },
            message: message.to_string(),
            source: Some("backend".to_string()),
        };

        let _ = self.tx.send(Arc::new(entry));
    }
}
