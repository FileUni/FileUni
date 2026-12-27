use crate::auth::{ForwardedUser, bearer_token_from_headers, forwarded_user_from_headers};
use crate::plugin_mail_config::PluginMailConfig;
use crate::embedded_ui;
use crate::host_bridge::HostBridge;
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    response::IntoResponse,
    routing::{delete, get, post, put},
};
use mail_parser::MimeHeaders;
use regex::Regex;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Database, DatabaseConnection, EntityTrait, PaginatorTrait,
    QueryFilter, QueryOrder, Set,
};
use std::sync::Arc;
use tokio::sync::{Mutex, RwLock};
use tower_http::cors::{Any, CorsLayer};
use crate::{
    entities::{
        plugin_mail_account as email_account,
        plugin_mail_draft as email_draft,
        plugin_mail_folder as email_folder,
        plugin_mail_message as email_message,
    },
    init_db,
    services::{
        plugin_mail_imap::PluginImapClient,
        plugin_mail_smtp::{PluginMailComposeRequest, PluginSmtpClient},
        plugin_mail_sync::{PluginMailSyncResult, PluginMailSyncService},
        plugin_secret_crypto::encrypt_password,
    },
};

type ApiResult<T> = Result<Json<T>, (axum::http::StatusCode, Json<ApiError>)>;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<DatabaseConnection>,
    pub host: Arc<HostBridge>,
    pub config: Arc<RwLock<PluginMailConfig>>,
    pub sync_lock: Arc<Mutex<()>>,
}

#[derive(Debug, serde::Serialize)]
pub struct ApiError {
    pub error: String,
}

#[derive(Debug, serde::Serialize)]
struct HealthResponse {
    ok: bool,
}

#[derive(Debug, serde::Serialize)]
pub struct AccountResponse {
    id: String,
    email_address: String,
    display_name: Option<String>,
    imap_host: String,
    imap_port: i32,
    imap_security: String,
    smtp_host: String,
    smtp_port: i32,
    smtp_security: String,
    is_active: bool,
    sync_enabled: bool,
    unread_count: i64,
    last_sync_at: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
pub struct AddAccountRequest {
    pub email_address: String,
    pub password: String,
    pub display_name: Option<String>,
    pub imap_host: String,
    pub imap_port: i32,
    pub imap_security: email_account::ConnectionSecurity,
    pub smtp_host: String,
    pub smtp_port: i32,
    pub smtp_security: email_account::ConnectionSecurity,
    pub sync_enabled: Option<bool>,
}

#[derive(Debug, serde::Deserialize)]
pub struct UpdateAccountRequest {
    pub email_address: Option<String>,
    pub password: Option<String>,
    pub display_name: Option<String>,
    pub imap_host: Option<String>,
    pub imap_port: Option<i32>,
    pub imap_security: Option<email_account::ConnectionSecurity>,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<i32>,
    pub smtp_security: Option<email_account::ConnectionSecurity>,
    pub is_active: Option<bool>,
    pub sync_enabled: Option<bool>,
}

#[derive(Debug, serde::Deserialize)]
pub struct TestConnectionRequest {
    pub email_address: String,
    pub password: String,
    pub imap_host: String,
    pub imap_port: i32,
    pub imap_security: email_account::ConnectionSecurity,
    pub smtp_host: String,
    pub smtp_port: i32,
    pub smtp_security: email_account::ConnectionSecurity,
}

#[derive(Debug, serde::Serialize)]
pub struct TestConnectionResponse {
    pub imap_ok: bool,
    pub imap_error: Option<String>,
    pub smtp_ok: bool,
    pub smtp_error: Option<String>,
}

#[derive(Debug, serde::Serialize)]
pub struct FolderResponse {
    pub id: String,
    pub account_id: String,
    pub name: String,
    pub display_name: Option<String>,
    pub message_count: i64,
    pub unread_count: i64,
    pub is_system: bool,
}

#[derive(Debug, serde::Deserialize)]
pub struct ListMessagesQuery {
    pub page: Option<u64>,
    pub per_page: Option<u64>,
    pub search: Option<String>,
}

#[derive(Debug, serde::Serialize)]
pub struct MessageSummaryResponse {
    pub id: String,
    pub folder_id: String,
    pub account_id: String,
    pub uid: i64,
    pub subject: String,
    pub from_addr: String,
    pub from_name: String,
    pub date: String,
    pub preview_text: Option<String>,
    pub is_read: bool,
    pub has_attachments: bool,
}

#[derive(Debug, serde::Serialize)]
pub struct MessageListResponse {
    pub items: Vec<MessageSummaryResponse>,
    pub page: u64,
    pub per_page: u64,
    pub total_items: u64,
    pub total_pages: u64,
}

#[derive(Debug, serde::Serialize)]
pub struct AttachmentInfo {
    pub id: usize,
    pub filename: String,
    pub size: i64,
    pub content_type: String,
}

#[derive(Debug, serde::Serialize)]
pub struct MessageDetailResponse {
    pub id: String,
    pub folder_id: String,
    pub account_id: String,
    pub uid: i64,
    pub subject: String,
    pub from_addr: String,
    pub from_name: String,
    pub to_addr: Option<String>,
    pub cc_addr: Option<String>,
    pub bcc_addr: Option<String>,
    pub date: String,
    pub body_text: Option<String>,
    pub body_html: Option<String>,
    pub is_read: bool,
    pub has_attachments: bool,
    pub attachments: Vec<AttachmentInfo>,
}

#[derive(Debug, serde::Deserialize)]
pub struct MarkReadRequest {
    pub is_read: bool,
}

#[derive(Debug, serde::Deserialize)]
pub struct PluginMailSendRequest {
    pub from_account_id: String,
    pub to: Vec<String>,
    pub cc: Option<Vec<String>>,
    pub bcc: Option<Vec<String>>,
    pub subject: String,
    pub body_text: String,
    pub body_html: Option<String>,
}

#[derive(Debug, serde::Serialize)]
pub struct PluginMailSendResponse {
    pub message_id: String,
}

#[derive(Debug, serde::Serialize)]
pub struct SyncResponse {
    pub folders_synced: i32,
    pub messages_synced: i32,
}

#[derive(Debug, serde::Serialize)]
pub struct DraftResponse {
    pub id: String,
    pub account_id: Option<String>,
    pub to_addr: Option<String>,
    pub subject: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, serde::Deserialize)]
pub struct SaveDraftRequest {
    pub id: Option<String>,
    pub account_id: Option<String>,
    pub to_addr: Option<String>,
    pub cc_addr: Option<String>,
    pub bcc_addr: Option<String>,
    pub subject: Option<String>,
    pub body_html: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
pub struct SaveAttachmentRequest {
    pub target_path: String,
}

#[derive(Debug)]
struct PluginMailParsedMessage {
    subject: Option<String>,
    from_name: Option<String>,
    from_addr: Option<String>,
    to_addr: Option<String>,
    cc_addr: Option<String>,
    bcc_addr: Option<String>,
    body_text: Option<String>,
    body_html: Option<String>,
    attachments: Vec<AttachmentInfo>,
}

struct PluginMailAttachmentPayload {
    filename: String,
    content_type: String,
    bytes: Vec<u8>,
}

fn error_response(message: impl Into<String>) -> (axum::http::StatusCode, Json<ApiError>) {
    (
        axum::http::StatusCode::BAD_REQUEST,
        Json(ApiError {
            error: message.into(),
        }),
    )
}

async fn require_user(
    headers: &HeaderMap,
    host: &HostBridge,
) -> Result<ForwardedUser, (axum::http::StatusCode, Json<ApiError>)> {
    if let Some(user) = forwarded_user_from_headers(headers) {
        return Ok(user);
    }
    if let Some(token) = bearer_token_from_headers(headers) {
        return host
            .resolve_user_from_access_token(&token)
            .await
            .map_err(error_response);
    }
    Err((
        axum::http::StatusCode::UNAUTHORIZED,
        Json(ApiError {
            error: "missing forwarded user headers".to_string(),
        }),
    ))
}

fn account_to_response(model: email_account::Model) -> AccountResponse {
    AccountResponse {
        id: model.id,
        email_address: model.email_address,
        display_name: model.display_name,
        imap_host: model.imap_host,
        imap_port: model.imap_port,
        imap_security: format!("{:?}", model.imap_security),
        smtp_host: model.smtp_host,
        smtp_port: model.smtp_port,
        smtp_security: format!("{:?}", model.smtp_security),
        is_active: model.is_active,
        sync_enabled: model.sync_enabled,
        unread_count: model.unread_count.unwrap_or(0),
        last_sync_at: model.last_sync_at.map(|value| value.to_rfc3339()),
    }
}

async fn owned_account(
    db: &DatabaseConnection,
    user: &ForwardedUser,
    account_id: &str,
) -> Result<email_account::Model, (axum::http::StatusCode, Json<ApiError>)> {
    let account = email_account::Entity::find_by_id(account_id)
        .one(db)
        .await
        .map_err(|error| error_response(format!("failed to query account: {}", error)))?
        .ok_or_else(|| error_response("email account not found"))?;
    if account.user_id != user.user_id {
        return Err((
            axum::http::StatusCode::FORBIDDEN,
            Json(ApiError {
                error: "access denied".to_string(),
            }),
        ));
    }
    Ok(account)
}

async fn message_with_folder(
    db: &DatabaseConnection,
    user: &ForwardedUser,
    message_id: &str,
) -> Result<
    (
        email_message::Model,
        email_folder::Model,
        email_account::Model,
    ),
    (axum::http::StatusCode, Json<ApiError>),
> {
    let message = email_message::Entity::find_by_id(message_id)
        .one(db)
        .await
        .map_err(|error| error_response(format!("failed to query message: {}", error)))?
        .ok_or_else(|| error_response("email message not found"))?;
    let folder = email_folder::Entity::find_by_id(&message.folder_id)
        .one(db)
        .await
        .map_err(|error| error_response(format!("failed to query folder: {}", error)))?
        .ok_or_else(|| error_response("email folder not found"))?;
    let account = owned_account(db, user, &message.account_id).await?;
    Ok((message, folder, account))
}

fn parse_email_content(content: &[u8]) -> PluginMailParsedMessage {
    let message = mail_parser::MessageParser::default().parse(content);
    match message {
        Some(msg) => {
            let mut attachments = Vec::new();
            for (index, attachment) in msg.attachments().enumerate() {
                let filename = attachment
                    .attachment_name()
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| format!("attachment_{}", index));
                let content_type = attachment
                    .content_type()
                    .map(|ct| match &ct.c_subtype {
                        Some(subtype) => format!("{}/{}", ct.c_type, subtype),
                        None => ct.c_type.to_string(),
                    })
                    .unwrap_or_else(|| "application/octet-stream".to_string());
                attachments.push(AttachmentInfo {
                    id: index,
                    filename,
                    size: attachment.len() as i64,
                    content_type,
                });
            }

            let address_regex = Regex::new(
                r#"(?:\"?([^\"]*)\"?\s*<([^>]+)>)|([a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,})"#,
            )
            .ok();
            let clean_debug_addr = |value: String| -> Option<String> {
                let regex = address_regex.as_ref()?;
                let mut addrs = Vec::new();
                for cap in regex.captures_iter(&value) {
                    if let Some(addr) = cap.get(2) {
                        let name = cap.get(1).map(|part| part.as_str().trim()).unwrap_or("");
                        if name.is_empty() {
                            addrs.push(addr.as_str().trim().to_string());
                        } else {
                            addrs.push(format!("{} <{}>", name, addr.as_str().trim()));
                        }
                    } else if let Some(addr) = cap.get(3) {
                        addrs.push(addr.as_str().trim().to_string());
                    }
                }
                if addrs.is_empty() {
                    None
                } else {
                    Some(addrs.join(", "))
                }
            };

            PluginMailParsedMessage {
                subject: msg.subject().map(|value| value.to_string()),
                from_name: msg
                    .from()
                    .and_then(|value| clean_debug_addr(format!("{:?}", value))),
                from_addr: msg
                    .from()
                    .and_then(|value| clean_debug_addr(format!("{:?}", value))),
                to_addr: msg
                    .to()
                    .and_then(|value| clean_debug_addr(format!("{:?}", value))),
                cc_addr: msg
                    .cc()
                    .and_then(|value| clean_debug_addr(format!("{:?}", value))),
                bcc_addr: msg
                    .bcc()
                    .and_then(|value| clean_debug_addr(format!("{:?}", value))),
                body_text: msg.body_text(0).map(|value| value.to_string()),
                body_html: msg.body_html(0).map(|value| value.to_string()),
                attachments,
            }
        }
        None => PluginMailParsedMessage {
            subject: None,
            from_name: None,
            from_addr: None,
            to_addr: None,
            cc_addr: None,
            bcc_addr: None,
            body_text: None,
            body_html: None,
            attachments: Vec::new(),
        },
    }
}

async fn load_attachment_payload(
    state: &AppState,
    account: email_account::Model,
    folder: email_folder::Model,
    message: &email_message::Model,
    index: usize,
) -> Result<PluginMailAttachmentPayload, String> {
    let config = state.config.read().await.clone();
    let key = config.encryption_key()?;
    let uid = message.uid;
    let content = tokio::task::spawn_blocking(move || {
        let mut client = PluginImapClient::new(account, config.allow_insecure_imap);
        let mut session = client.connect(&key).map_err(|error| error.to_string())?;
        let content = session
            .fetch_content(&folder.name, uid)
            .map_err(|error| error.to_string())?;
        let _ = session.disconnect();
        Ok::<Vec<u8>, String>(content)
    })
    .await
    .map_err(|error| format!("attachment fetch task failed: {}", error))??;
    let parsed = mail_parser::MessageParser::default()
        .parse(&content)
        .ok_or_else(|| "failed to parse email body".to_string())?;
    let attachment = parsed
        .attachments()
        .nth(index)
        .ok_or_else(|| "attachment not found".to_string())?;
    Ok(PluginMailAttachmentPayload {
        filename: attachment
            .attachment_name()
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("attachment-{}", index)),
        content_type: attachment
            .content_type()
            .map(|ct| match &ct.c_subtype {
                Some(subtype) => format!("{}/{}", ct.c_type, subtype),
                None => ct.c_type.to_string(),
            })
            .unwrap_or_else(|| "application/octet-stream".to_string()),
        bytes: attachment.contents().to_vec(),
    })
}

async fn sync_account_internal(
    state: &AppState,
    user: &ForwardedUser,
    account: &email_account::Model,
) -> Result<PluginMailSyncResult, String> {
    let _guard = state.sync_lock.lock().await;
    let config = state.config.read().await.clone();
    let key = config.encryption_key()?;
    let before_count = email_message::Entity::find()
        .filter(email_message::Column::AccountId.eq(&account.id))
        .count(state.db.as_ref())
        .await
        .map_err(|error| format!("failed to count messages before sync: {}", error))?;
    let service = PluginMailSyncService::new(Arc::clone(&state.db), key, config.allow_insecure_imap);
    let result = service
        .sync_account(&account.id)
        .await
        .map_err(|error| format!("sync failed: {}", error))?;
    let after_count = email_message::Entity::find()
        .filter(email_message::Column::AccountId.eq(&account.id))
        .count(state.db.as_ref())
        .await
        .map_err(|error| format!("failed to count messages after sync: {}", error))?;
    let new_count = after_count.saturating_sub(before_count) as usize;
    if new_count > 0 && config.enable_notifications {
        let _ = state
            .host
            .send_new_mail_notification(user, &account.email_address, new_count)
            .await;
    }
    Ok(result)
}

async fn background_sync_loop(state: AppState) {
    loop {
        let interval_minutes = state.config.read().await.sync_interval_minutes.max(1);
        let cron = Some(format!("every {} minute(s)", interval_minutes));
        let _ = state
            .host
            .upsert_task_status("account-sync", "sleeping", cron.clone(), None)
            .await;
        tokio::time::sleep(tokio::time::Duration::from_secs(interval_minutes * 60)).await;

        let accounts = match email_account::Entity::find()
            .filter(email_account::Column::IsActive.eq(true))
            .filter(email_account::Column::SyncEnabled.eq(true))
            .all(state.db.as_ref())
            .await
        {
            Ok(accounts) => accounts,
            Err(error) => {
                let _ = state
                    .host
                    .upsert_task_status(
                        "account-sync",
                        "error",
                        cron.clone(),
                        Some(format!("failed to query accounts: {}", error)),
                    )
                    .await;
                continue;
            }
        };

        let _ = state
            .host
            .upsert_task_status("account-sync", "running", cron.clone(), None)
            .await;
        for account in accounts {
            let user = ForwardedUser {
                user_id: account.user_id.clone(),
                username: None,
                role_id: 100,
            };
            if let Err(error) = sync_account_internal(&state, &user, &account).await {
                let _ = state
                    .host
                    .upsert_task_status("account-sync", "error", cron.clone(), Some(error))
                    .await;
            }
        }
        let _ = state
            .host
            .upsert_task_status("account-sync", "idle", cron, None)
            .await;
    }
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { ok: true })
}

async fn list_accounts(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Vec<AccountResponse>> {
    let user = require_user(&headers, state.host.as_ref()).await?;
    let accounts = email_account::Entity::find()
        .filter(email_account::Column::UserId.eq(user.user_id))
        .order_by_asc(email_account::Column::EmailAddress)
        .all(state.db.as_ref())
        .await
        .map_err(|error| error_response(format!("failed to list accounts: {}", error)))?;
    Ok(Json(
        accounts.into_iter().map(account_to_response).collect(),
    ))
}

async fn add_account(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<AddAccountRequest>,
) -> ApiResult<AccountResponse> {
    let user = require_user(&headers, state.host.as_ref()).await?;
    let key = state
        .config
        .read()
        .await
        .encryption_key()
        .map_err(error_response)?;
    let encrypted_password = encrypt_password(&payload.password, &key)
        .map_err(|error| error_response(format!("failed to encrypt password: {}", error)))?;
    let model = email_account::ActiveModel {
        id: Set(uuid::Uuid::now_v7().to_string()),
        user_id: Set(user.user_id),
        email_address: Set(payload.email_address),
        password: Set(encrypted_password),
        imap_host: Set(payload.imap_host),
        imap_port: Set(payload.imap_port),
        smtp_host: Set(payload.smtp_host),
        smtp_port: Set(payload.smtp_port),
        is_ssl: Set(matches!(
            payload.imap_security,
            email_account::ConnectionSecurity::SslTls
        )),
        imap_security: Set(payload.imap_security),
        smtp_security: Set(payload.smtp_security),
        display_name: Set(payload.display_name),
        is_active: Set(true),
        sync_enabled: Set(payload.sync_enabled.unwrap_or(true)),
        last_sync_at: Set(None),
        unread_count: Set(Some(0)),
        created_at: Set(chrono::Utc::now()),
        updated_at: Set(chrono::Utc::now()),
    };
    let inserted = model
        .insert(state.db.as_ref())
        .await
        .map_err(|error| error_response(format!("failed to insert account: {}", error)))?;
    Ok(Json(account_to_response(inserted)))
}

async fn update_account(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(account_id): Path<String>,
    Json(payload): Json<UpdateAccountRequest>,
) -> ApiResult<AccountResponse> {
    let user = require_user(&headers, state.host.as_ref()).await?;
    let account = owned_account(state.db.as_ref(), &user, &account_id).await?;
    let key = state
        .config
        .read()
        .await
        .encryption_key()
        .map_err(error_response)?;
    let mut active: email_account::ActiveModel = account.into();
    if let Some(value) = payload.email_address {
        active.email_address = Set(value);
    }
    if let Some(value) = payload.password {
        active.password = Set(encrypt_password(&value, &key)
            .map_err(|error| error_response(format!("failed to encrypt password: {}", error)))?);
    }
    if let Some(value) = payload.display_name {
        active.display_name = Set(Some(value));
    }
    if let Some(value) = payload.imap_host {
        active.imap_host = Set(value);
    }
    if let Some(value) = payload.imap_port {
        active.imap_port = Set(value);
    }
    if let Some(value) = payload.imap_security {
        active.is_ssl = Set(matches!(value, email_account::ConnectionSecurity::SslTls));
        active.imap_security = Set(value);
    }
    if let Some(value) = payload.smtp_host {
        active.smtp_host = Set(value);
    }
    if let Some(value) = payload.smtp_port {
        active.smtp_port = Set(value);
    }
    if let Some(value) = payload.smtp_security {
        active.smtp_security = Set(value);
    }
    if let Some(value) = payload.is_active {
        active.is_active = Set(value);
    }
    if let Some(value) = payload.sync_enabled {
        active.sync_enabled = Set(value);
    }
    active.updated_at = Set(chrono::Utc::now());
    let updated = active
        .update(state.db.as_ref())
        .await
        .map_err(|error| error_response(format!("failed to update account: {}", error)))?;
    Ok(Json(account_to_response(updated)))
}

async fn delete_account(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(account_id): Path<String>,
) -> ApiResult<serde_json::Value> {
    let user = require_user(&headers, state.host.as_ref()).await?;
    let account = owned_account(state.db.as_ref(), &user, &account_id).await?;
    email_account::Entity::delete_by_id(account.id)
        .exec(state.db.as_ref())
        .await
        .map_err(|error| error_response(format!("failed to delete account: {}", error)))?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}

async fn test_connection(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<TestConnectionRequest>,
) -> ApiResult<TestConnectionResponse> {
    let _user = require_user(&headers, state.host.as_ref()).await?;
    let temp_account = email_account::Model {
        id: "temp".to_string(),
        user_id: "temp".to_string(),
        email_address: payload.email_address,
        password: payload.password.clone(),
        imap_host: payload.imap_host,
        imap_port: payload.imap_port,
        smtp_host: payload.smtp_host,
        smtp_port: payload.smtp_port,
        is_ssl: matches!(
            payload.imap_security,
            email_account::ConnectionSecurity::SslTls
        ),
        imap_security: payload.imap_security,
        smtp_security: payload.smtp_security,
        display_name: None,
        is_active: true,
        sync_enabled: true,
        last_sync_at: None,
        unread_count: Some(0),
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    };
    let allow_insecure = state.config.read().await.allow_insecure_imap;
    let mut imap_client = PluginImapClient::new(temp_account.clone(), allow_insecure);
    let imap_result = imap_client.connect_with_plain_password(&payload.password);
    let mut smtp_client = PluginSmtpClient::new(temp_account);
    let smtp_result = smtp_client
        .connect_with_plain_password(&payload.password)
        .await;
    Ok(Json(TestConnectionResponse {
        imap_ok: imap_result.is_ok(),
        imap_error: imap_result.err().map(|error| error.to_string()),
        smtp_ok: smtp_result.is_ok(),
        smtp_error: smtp_result.err().map(|error| error.to_string()),
    }))
}

async fn sync_account(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(account_id): Path<String>,
) -> ApiResult<SyncResponse> {
    let user = require_user(&headers, state.host.as_ref()).await?;
    let account = owned_account(state.db.as_ref(), &user, &account_id).await?;
    let result = sync_account_internal(&state, &user, &account)
        .await
        .map_err(error_response)?;
    Ok(Json(SyncResponse {
        folders_synced: result.folders_synced,
        messages_synced: result.messages_synced,
    }))
}

async fn list_folders(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(account_id): Path<String>,
) -> ApiResult<Vec<FolderResponse>> {
    let user = require_user(&headers, state.host.as_ref()).await?;
    let _account = owned_account(state.db.as_ref(), &user, &account_id).await?;
    let folders = email_folder::Entity::find()
        .filter(email_folder::Column::AccountId.eq(account_id))
        .order_by_desc(email_folder::Column::IsSystem)
        .order_by_asc(email_folder::Column::DisplayName)
        .all(state.db.as_ref())
        .await
        .map_err(|error| error_response(format!("failed to list folders: {}", error)))?;
    Ok(Json(
        folders
            .into_iter()
            .map(|folder| FolderResponse {
                id: folder.id,
                account_id: folder.account_id,
                name: folder.name,
                display_name: folder.display_name,
                message_count: folder.message_count,
                unread_count: folder.unread_count,
                is_system: folder.is_system,
            })
            .collect(),
    ))
}

async fn list_messages(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(folder_id): Path<String>,
    Query(query): Query<ListMessagesQuery>,
) -> ApiResult<MessageListResponse> {
    let user = require_user(&headers, state.host.as_ref()).await?;
    let folder = email_folder::Entity::find_by_id(&folder_id)
        .one(state.db.as_ref())
        .await
        .map_err(|error| error_response(format!("failed to query folder: {}", error)))?
        .ok_or_else(|| error_response("folder not found"))?;
    let _account = owned_account(state.db.as_ref(), &user, &folder.account_id).await?;
    let page = query.page.unwrap_or(1);
    let per_page = query.per_page.unwrap_or(50).max(1);
    let mut select =
        email_message::Entity::find().filter(email_message::Column::FolderId.eq(folder_id));
    if let Some(search) = query.search.as_deref() {
        let pattern = format!("%{}%", search);
        select = select.filter(
            sea_orm::Condition::any()
                .add(email_message::Column::Subject.like(&pattern))
                .add(email_message::Column::FromAddr.like(&pattern))
                .add(email_message::Column::PreviewText.like(&pattern)),
        );
    }
    let paginator = select
        .order_by_desc(email_message::Column::Uid)
        .paginate(state.db.as_ref(), per_page);
    let total_items = paginator
        .num_items()
        .await
        .map_err(|error| error_response(format!("failed to count messages: {}", error)))?;
    let total_pages = paginator
        .num_pages()
        .await
        .map_err(|error| error_response(format!("failed to count pages: {}", error)))?;
    let items = paginator
        .fetch_page(page.saturating_sub(1))
        .await
        .map_err(|error| error_response(format!("failed to fetch messages: {}", error)))?;
    Ok(Json(MessageListResponse {
        items: items
            .into_iter()
            .map(|message| MessageSummaryResponse {
                id: message.id,
                folder_id: message.folder_id,
                account_id: message.account_id,
                uid: message.uid,
                subject: message.subject,
                from_addr: message.from_addr,
                from_name: message.from_name,
                date: message.date,
                preview_text: message.preview_text,
                is_read: message.is_read,
                has_attachments: message.has_attachments,
            })
            .collect(),
        page,
        per_page,
        total_items,
        total_pages,
    }))
}

async fn get_message(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(message_id): Path<String>,
) -> ApiResult<MessageDetailResponse> {
    let user = require_user(&headers, state.host.as_ref()).await?;
    let (message, folder, account) =
        message_with_folder(state.db.as_ref(), &user, &message_id).await?;
    let config = state.config.read().await.clone();
    let key = config.encryption_key().map_err(error_response)?;
    let content = tokio::task::spawn_blocking(move || {
        let mut client = PluginImapClient::new(account, config.allow_insecure_imap);
        let mut session = client.connect(&key).map_err(|error| error.to_string())?;
        let content = session
            .fetch_content(&folder.name, message.uid)
            .map_err(|error| error.to_string())?;
        let _ = session.disconnect();
        Ok::<Vec<u8>, String>(content)
    })
    .await
    .map_err(|error| error_response(format!("message fetch task failed: {}", error)))?
    .map_err(error_response)?;
    let parsed = parse_email_content(&content);
    Ok(Json(MessageDetailResponse {
        id: message.id,
        folder_id: message.folder_id,
        account_id: message.account_id,
        uid: message.uid,
        subject: parsed.subject.unwrap_or(message.subject),
        from_addr: parsed.from_addr.unwrap_or(message.from_addr),
        from_name: parsed.from_name.unwrap_or(message.from_name),
        to_addr: parsed.to_addr,
        cc_addr: parsed.cc_addr,
        bcc_addr: parsed.bcc_addr,
        date: message.date,
        body_text: parsed.body_text,
        body_html: parsed.body_html,
        is_read: message.is_read,
        has_attachments: message.has_attachments || !parsed.attachments.is_empty(),
        attachments: parsed.attachments,
    }))
}

async fn download_attachment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((message_id, index)): Path<(String, usize)>,
) -> Result<impl IntoResponse, (axum::http::StatusCode, Json<ApiError>)> {
    let user = require_user(&headers, state.host.as_ref()).await?;
    let (message, folder, account) =
        message_with_folder(state.db.as_ref(), &user, &message_id).await?;
    let attachment = load_attachment_payload(&state, account, folder, &message, index)
        .await
        .map_err(error_response)?;
    let safe_filename = attachment.filename.replace('"', "_");
    Ok((
        [
            (axum::http::header::CONTENT_TYPE, attachment.content_type),
            (
                axum::http::header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{}\"", safe_filename),
            ),
            (
                axum::http::header::CONTENT_LENGTH,
                attachment.bytes.len().to_string(),
            ),
        ],
        attachment.bytes,
    ))
}

async fn save_attachment_to_vfs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((message_id, index)): Path<(String, usize)>,
    Json(payload): Json<SaveAttachmentRequest>,
) -> ApiResult<serde_json::Value> {
    let user = require_user(&headers, state.host.as_ref()).await?;
    let (message, folder, account) =
        message_with_folder(state.db.as_ref(), &user, &message_id).await?;
    let attachment = load_attachment_payload(&state, account, folder, &message, index)
        .await
        .map_err(error_response)?;
    let mut target = payload.target_path.trim().to_string();
    if target.is_empty() {
        return Err(error_response("target path is required"));
    }
    if !target.starts_with('/') {
        target = format!("/{}", target);
    }
    if target.ends_with('/') {
        target.push_str(&attachment.filename);
    }
    state
        .host
        .write_vfs_bytes(&target, &attachment.bytes, &user)
        .await
        .map_err(error_response)?;
    Ok(Json(serde_json::json!({ "ok": true, "path": target })))
}

async fn mark_read(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(message_id): Path<String>,
    Json(payload): Json<MarkReadRequest>,
) -> ApiResult<serde_json::Value> {
    let user = require_user(&headers, state.host.as_ref()).await?;
    let (message, folder, account) =
        message_with_folder(state.db.as_ref(), &user, &message_id).await?;
    let config = state.config.read().await.clone();
    let key = config.encryption_key().map_err(error_response)?;
    tokio::task::spawn_blocking(move || {
        let mut client = PluginImapClient::new(account, config.allow_insecure_imap);
        let mut session = client.connect(&key).map_err(|error| error.to_string())?;
        session
            .mark_read(&folder.name, message.uid, payload.is_read)
            .map_err(|error| error.to_string())?;
        let _ = session.disconnect();
        Ok::<(), String>(())
    })
    .await
    .map_err(|error| error_response(format!("mark-read task failed: {}", error)))?
    .map_err(error_response)?;
    let mut active: email_message::ActiveModel = message.into();
    active.is_read = Set(payload.is_read);
    active
        .update(state.db.as_ref())
        .await
        .map_err(|error| error_response(format!("failed to update read status: {}", error)))?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn send_email(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<PluginMailSendRequest>,
) -> ApiResult<PluginMailSendResponse> {
    let user = require_user(&headers, state.host.as_ref()).await?;
    let account = owned_account(state.db.as_ref(), &user, &payload.from_account_id).await?;
    let key = state
        .config
        .read()
        .await
        .encryption_key()
        .map_err(error_response)?;
    let mut client = PluginSmtpClient::new(account.clone());
    client
        .connect(&key)
        .await
        .map_err(|error| error_response(format!("failed to connect to SMTP server: {}", error)))?;
    let message_id = client
        .send_email(PluginMailComposeRequest {
            to: payload.to,
            cc: payload.cc,
            bcc: payload.bcc,
            subject: &payload.subject,
            body_text: &payload.body_text,
            body_html: payload.body_html.as_deref(),
            attachments: None,
        })
        .await
        .map_err(|error| error_response(format!("failed to send email: {}", error)))?;
    client.disconnect();
    let _ = sync_account_internal(&state, &user, &account).await;
    Ok(Json(PluginMailSendResponse { message_id }))
}

async fn list_drafts(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Vec<DraftResponse>> {
    let user = require_user(&headers, state.host.as_ref()).await?;
    let drafts = email_draft::Entity::find()
        .filter(email_draft::Column::UserId.eq(user.user_id))
        .order_by_desc(email_draft::Column::UpdatedAt)
        .all(state.db.as_ref())
        .await
        .map_err(|error| error_response(format!("failed to list drafts: {}", error)))?;
    Ok(Json(
        drafts
            .into_iter()
            .map(|draft| DraftResponse {
                id: draft.id,
                account_id: draft.account_id,
                to_addr: draft.to_addr,
                subject: draft.subject,
                updated_at: draft.updated_at.to_rfc3339(),
            })
            .collect(),
    ))
}

async fn save_draft(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<SaveDraftRequest>,
) -> ApiResult<DraftResponse> {
    let user = require_user(&headers, state.host.as_ref()).await?;
    let now = chrono::Utc::now();
    let saved = if let Some(id) = payload.id.as_deref() {
        let draft = email_draft::Entity::find_by_id(id)
            .one(state.db.as_ref())
            .await
            .map_err(|error| error_response(format!("failed to query draft: {}", error)))?
            .ok_or_else(|| error_response("draft not found"))?;
        if draft.user_id != user.user_id {
            return Err((
                axum::http::StatusCode::FORBIDDEN,
                Json(ApiError {
                    error: "access denied".to_string(),
                }),
            ));
        }
        let mut active: email_draft::ActiveModel = draft.into();
        active.account_id = Set(payload.account_id);
        active.to_addr = Set(payload.to_addr);
        active.cc_addr = Set(payload.cc_addr);
        active.bcc_addr = Set(payload.bcc_addr);
        active.subject = Set(payload.subject);
        active.body_html = Set(payload.body_html);
        active.updated_at = Set(now);
        active
            .update(state.db.as_ref())
            .await
            .map_err(|error| error_response(format!("failed to update draft: {}", error)))?
    } else {
        email_draft::ActiveModel {
            id: Set(uuid::Uuid::now_v7().to_string()),
            user_id: Set(user.user_id),
            account_id: Set(payload.account_id),
            to_addr: Set(payload.to_addr),
            cc_addr: Set(payload.cc_addr),
            bcc_addr: Set(payload.bcc_addr),
            subject: Set(payload.subject),
            body_html: Set(payload.body_html),
            attachments_json: Set(None),
            context_type: Set("new".to_string()),
            context_ref_id: Set(None),
            created_at: Set(now),
            updated_at: Set(now),
        }
        .insert(state.db.as_ref())
        .await
        .map_err(|error| error_response(format!("failed to insert draft: {}", error)))?
    };
    Ok(Json(DraftResponse {
        id: saved.id,
        account_id: saved.account_id,
        to_addr: saved.to_addr,
        subject: saved.subject,
        updated_at: saved.updated_at.to_rfc3339(),
    }))
}

async fn delete_draft(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(draft_id): Path<String>,
) -> ApiResult<serde_json::Value> {
    let user = require_user(&headers, state.host.as_ref()).await?;
    let draft = email_draft::Entity::find_by_id(&draft_id)
        .one(state.db.as_ref())
        .await
        .map_err(|error| error_response(format!("failed to query draft: {}", error)))?
        .ok_or_else(|| error_response("draft not found"))?;
    if draft.user_id != user.user_id {
        return Err((
            axum::http::StatusCode::FORBIDDEN,
            Json(ApiError {
                error: "access denied".to_string(),
            }),
        ));
    }
    email_draft::Entity::delete_by_id(draft_id)
        .exec(state.db.as_ref())
        .await
        .map_err(|error| error_response(format!("failed to delete draft: {}", error)))?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}

pub async fn build_state(
    host: Arc<HostBridge>,
    config: Arc<RwLock<PluginMailConfig>>,
    config_file: &str,
) -> Result<AppState, String> {
    let config_path = std::path::Path::new(config_file);
    let config_dir = config_path.parent().ok_or_else(|| {
        format!(
            "failed to resolve plugin config directory from '{}'",
            config_file
        )
    })?;
    let db_path = config_dir.join("email-cache.db");
    let dsn = format!("sqlite://{}?mode=rwc", db_path.to_string_lossy());
    let db = Database::connect(&dsn)
        .await
        .map_err(|error| format!("failed to connect plugin sqlite: {}", error))?;
    let db = Arc::new(db);
    init_db(db.as_ref())
        .await
        .map_err(|error| format!("failed to initialize email tables: {}", error))?;
    Ok(AppState {
        db,
        host,
        config,
        sync_lock: Arc::new(Mutex::new(())),
    })
}

pub fn router(state: AppState) -> Router {
    let background_state = state.clone();
    tokio::spawn(background_sync_loop(background_state));
    Router::new()
        .route("/health", get(health))
        .route("/api/embedded-ui", get(embedded_ui::serve_embedded_ui))
        .route("/api/accounts", get(list_accounts).post(add_account))
        .route("/api/accounts/test", post(test_connection))
        .route(
            "/api/accounts/{id}",
            put(update_account).delete(delete_account),
        )
        .route("/api/accounts/{id}/sync", post(sync_account))
        .route("/api/accounts/{account_id}/folders", get(list_folders))
        .route("/api/folders/{folder_id}/messages", get(list_messages))
        .route("/api/messages/{id}", get(get_message))
        .route(
            "/api/messages/{id}/attachments/{index}",
            get(download_attachment),
        )
        .route(
            "/api/messages/{id}/attachments/{index}/save",
            post(save_attachment_to_vfs),
        )
        .route("/api/messages/{id}/read", put(mark_read))
        .route("/api/messages/send", post(send_email))
        .route("/api/drafts", get(list_drafts).post(save_draft))
        .route("/api/drafts/{id}", delete(delete_draft))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .with_state(state)
}
