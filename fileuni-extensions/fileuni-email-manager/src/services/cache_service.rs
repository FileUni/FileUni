use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::HashMap;
use std::sync::OnceLock;
use tokio::sync::RwLock;

type CacheStore = RwLock<HashMap<String, Vec<u8>>>;

fn cache_store() -> &'static CacheStore {
    static STORE: OnceLock<CacheStore> = OnceLock::new();
    STORE.get_or_init(|| RwLock::new(HashMap::new()))
}

async fn put_json<T: Serialize>(key: &str, value: &T) {
    if let Ok(bytes) = serde_json::to_vec(value) {
        cache_store().write().await.insert(key.to_string(), bytes);
    }
}

async fn get_json<T: DeserializeOwned>(key: &str) -> Option<T> {
    let bytes = cache_store().read().await.get(key).cloned()?;
    serde_json::from_slice(&bytes).ok()
}

async fn put_text(key: &str, value: &str) {
    cache_store()
        .write()
        .await
        .insert(key.to_string(), value.as_bytes().to_vec());
}

async fn get_text(key: &str) -> Option<String> {
    let bytes = cache_store().read().await.get(key).cloned()?;
    String::from_utf8(bytes).ok()
}

async fn delete_key(key: &str) {
    cache_store().write().await.remove(key);
}

const CACHE_PREFIX: &str = "email:";

pub async fn cache_folders(
    account_id: &str,
    folders: &[crate::entities::plugin_mail_folder::Model],
    _ttl_minutes: u64,
) {
    let key = format!("{}folders:{}", CACHE_PREFIX, account_id);
    let cache_data: Vec<FolderCache> = folders
        .iter()
        .map(|folder| FolderCache {
            id: folder.id.to_owned(),
            name: folder.name.to_owned(),
            display_name: folder.display_name.to_owned(),
            message_count: folder.message_count,
            unread_count: folder.unread_count,
            is_system: folder.is_system,
        })
        .collect();
    put_json(&key, &cache_data).await;
}

pub async fn get_cached_folders(account_id: &str) -> Option<Vec<FolderCache>> {
    let key = format!("{}folders:{}", CACHE_PREFIX, account_id);
    get_json(&key).await
}

pub async fn cache_messages(
    folder_id: &str,
    messages: &[crate::entities::plugin_mail_message::Model],
    _ttl_minutes: u64,
) {
    let key = format!("{}messages:{}", CACHE_PREFIX, folder_id);
    let cache_data: Vec<MessageCache> = messages
        .iter()
        .map(|message| MessageCache {
            id: message.id.to_owned(),
            uid: message.uid,
            subject: message.subject.to_owned(),
            from_addr: message.from_addr.to_owned(),
            from_name: message.from_name.to_owned(),
            date: message.date.to_owned(),
            is_read: message.is_read,
            is_flagged: message.is_flagged,
            has_attachments: message.has_attachments,
            size: message.size,
            preview_text: message.preview_text.to_owned(),
        })
        .collect();
    put_json(&key, &cache_data).await;
}

pub async fn get_cached_messages(folder_id: &str) -> Option<Vec<MessageCache>> {
    let key = format!("{}messages:{}", CACHE_PREFIX, folder_id);
    get_json(&key).await
}

pub async fn invalidate_folder_cache(folder_id: &str) {
    let key = format!("{}messages:{}", CACHE_PREFIX, folder_id);
    delete_key(&key).await;
}

pub async fn invalidate_account_cache(account_id: &str) {
    let folder_key = format!("{}folders:{}", CACHE_PREFIX, account_id);
    delete_key(&folder_key).await;
}

pub async fn set_sync_status(account_id: &str, status: &str, _ttl_secs: u64) {
    let key = format!("{}sync_status:{}", CACHE_PREFIX, account_id);
    put_text(&key, status).await;
}

pub async fn get_sync_status(account_id: &str) -> Option<String> {
    let key = format!("{}sync_status:{}", CACHE_PREFIX, account_id);
    get_text(&key).await
}

pub async fn clear_sync_status(account_id: &str) {
    let key = format!("{}sync_status:{}", CACHE_PREFIX, account_id);
    delete_key(&key).await;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderCache {
    pub id: String,
    pub name: String,
    pub display_name: Option<String>,
    pub message_count: i64,
    pub unread_count: i64,
    pub is_system: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageCache {
    pub id: String,
    pub uid: i64,
    pub subject: String,
    pub from_addr: String,
    pub from_name: String,
    pub date: String,
    pub is_read: bool,
    pub is_flagged: bool,
    pub has_attachments: bool,
    pub size: i64,
    pub preview_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageContentCache {
    pub body_text: Option<String>,
    pub body_html: Option<String>,
}

pub async fn cache_message_content(
    message_id: &str,
    content: &MessageContentCache,
    _ttl_hours: u64,
) {
    let key = format!("{}content:{}", CACHE_PREFIX, message_id);
    put_json(&key, content).await;
}

pub async fn get_cached_message_content(message_id: &str) -> Option<MessageContentCache> {
    let key = format!("{}content:{}", CACHE_PREFIX, message_id);
    get_json(&key).await
}
