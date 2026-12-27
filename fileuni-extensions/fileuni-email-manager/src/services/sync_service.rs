use crate::entities::{
    plugin_mail_account as email_account,
    plugin_mail_folder as email_folder,
    plugin_mail_message as email_message,
};
use crate::services::plugin_mail_imap::{PluginImapClient, PluginMailFolderInfo, PluginMailMetadata};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    QuerySelect, Set,
};
use std::sync::Arc;
use uuid::Uuid;

fn log(level: &str, message: &str) {
    eprintln!("[{}] {}", level, message);
}

const DEBUG_UIDS: &[i64] = &[280, 38860, 38861, 38864];

fn should_trace_uid(uid: i64) -> bool {
    DEBUG_UIDS.contains(&uid)
}

pub struct PluginMailSyncService {
    db: Arc<DatabaseConnection>,
    key: [u8; 32],
    allow_insecure: bool,
}
impl PluginMailSyncService {

    pub fn new(db: Arc<DatabaseConnection>, key: [u8; 32], allow_insecure: bool) -> Self {
        Self {
            db,
            key,
            allow_insecure,
        }
    }

    pub async fn sync_account(&self, account_id: &str) -> Result<PluginMailSyncResult, PluginMailSyncError> {

        let account: email_account::Model = email_account::Entity::find_by_id(account_id)
            .one(self.db.as_ref())
            .await
            .map_err(|e| PluginMailSyncError::DatabaseError(e.to_string()))?
            .ok_or(PluginMailSyncError::AccountNotFound)?;
        if !account.is_active {
            return Ok(PluginMailSyncResult {
                folders_synced: 0,
                messages_synced: 0,
                skipped: true,
            });
        }
        self.run_optimized_sync(&account).await
    }

    async fn run_optimized_sync(
        &self,
        account: &email_account::Model,
    ) -> Result<PluginMailSyncResult, PluginMailSyncError> {
        let key = self.key;
        let account_shared = Arc::new(account.to_owned());


        let mut client = PluginImapClient::new_shared(Arc::clone(&account_shared), self.allow_insecure);
        let folder_infos = tokio::task::spawn_blocking(move || {
            let mut session = client.connect(&key).map_err(|e| e.to_string())?;
            let folders = session.list_folders().map_err(|e| e.to_string())?;
            drop(session);
            Ok::<Vec<PluginMailFolderInfo>, String>(folders)
        })
        .await
        .map_err(|e| PluginMailSyncError::ImapError(e.to_string()))?
        .map_err(PluginMailSyncError::ImapError)?;
        let mut total_messages_synced = 0;
        let folders_synced = folder_infos.len() as i32;
        for folder_info in folder_infos {
            let folder = match self.ensure_folder(account, &folder_info).await {
                Ok(f) => f,
                Err(e) => {
                    log(
                        "error",
                        &format!("Failed to ensure folder {} in DB: {}", folder_info.name, e),
                    );
                    continue;
                }
            };
            if !folder_info.is_selectable {
                continue;
            }

            let account_clone = Arc::clone(&account_shared);
            let folder_name = folder_info.name.to_owned();
            let allow_insecure = self.allow_insecure;
            let (uids, server_uid_validity) = tokio::task::spawn_blocking(move || {
                let mut client = PluginImapClient::new_shared(account_clone, allow_insecure);
                let mut session = client.connect(&key).map_err(|e| e.to_string())?;
                let res = session
                    .fetch_uid_list(&folder_name, None)
                    .map_err(|e| e.to_string());
                drop(session);
                res
            })
            .await
            .map_err(|e| PluginMailSyncError::ImapError(e.to_string()))?
            .map_err(PluginMailSyncError::ImapError)?;

            if folder.uid_validity != 0 && folder.uid_validity != server_uid_validity {
                log(
                    "warn",
                    &format!(
                        "UIDVALIDITY changed for folder {}: local={}, server={}. Clearing local messages for resync.",
                        folder.name, folder.uid_validity, server_uid_validity
                    ),
                );

                email_message::Entity::delete_many()
                    .filter(email_message::Column::FolderId.eq(&folder.id))
                    .exec(self.db.as_ref())
                    .await?;


                let mut active_f: email_folder::ActiveModel = folder.to_owned().into();
                active_f.uid_validity = Set(server_uid_validity);
                active_f.update(self.db.as_ref()).await?;


                let account_clone = Arc::clone(&account_shared);
                let folder_name_inner = folder_info.name.to_owned();
                let (all_uids, _) = tokio::task::spawn_blocking(move || {
                    let mut client = PluginImapClient::new_shared(account_clone, allow_insecure);
                    let mut session = client.connect(&key).map_err(|e| e.to_string())?;
                    let res = session
                        .fetch_uid_list(&folder_name_inner, None)
                        .map_err(|e| e.to_string());
                    drop(session);
                    res
                })
                .await
                .map_err(|e| PluginMailSyncError::ImapError(e.to_string()))?
                .map_err(PluginMailSyncError::ImapError)?;

                let synced = self
                    .process_uid_sync(&account_shared, &folder, all_uids, &key)
                    .await?;
                total_messages_synced += synced;
            } else {
                if folder.uid_validity == 0 {

                    let mut active_f: email_folder::ActiveModel = folder.to_owned().into();
                    active_f.uid_validity = Set(server_uid_validity);
                    active_f.update(self.db.as_ref()).await?;
                }

                if !uids.is_empty() {
                    let synced = self
                        .process_uid_sync(&account_shared, &folder, uids, &key)
                        .await?;
                    total_messages_synced += synced;
                }
            }

            self.update_folder_stats(&folder.id).await?;
        }

        self.update_account_total_unread(&account.id).await?;

        crate::services::plugin_mail_cache::invalidate_account_cache(&account.id).await;
        log(
            "info",
            &format!(
                "Account sync completed: {} folders, {} messages synced",
                folders_synced, total_messages_synced
            ),
        );
        Ok(PluginMailSyncResult {
            folders_synced,
            messages_synced: total_messages_synced,
            skipped: false,
        })
    }

    async fn process_uid_sync(
        &self,
        account: &Arc<email_account::Model>,
        folder: &email_folder::Model,
        uids: Vec<i64>,
        key: &[u8; 32],
    ) -> Result<i32, PluginMailSyncError> {
        let mut total_messages_synced = 0;


        let mut uids_to_fetch = Vec::new();
        let chunk_size = 500;
        for chunk in uids.chunks(chunk_size).rev() {
            let existing_uids: Vec<i64> = email_message::Entity::find()
                .filter(email_message::Column::FolderId.eq(&folder.id))
                .filter(email_message::Column::Uid.is_in(chunk.to_vec()))
                .select_only()
                .column(email_message::Column::Uid)
                .into_tuple()
                .all(self.db.as_ref())
                .await?
                .into_iter()
                .map(|(uid,): (i64,)| uid)
                .collect();
            let existing_set: std::collections::HashSet<i64> = existing_uids.into_iter().collect();
            for &uid in chunk.iter().rev() {
                if !existing_set.contains(&uid) {
                    uids_to_fetch.push(uid);
                }
            }
        }
        if uids_to_fetch.is_empty() {
            return Ok(0);
        }
        let traced_uids = uids_to_fetch
            .iter()
            .copied()
            .filter(|uid| should_trace_uid(*uid))
            .collect::<Vec<_>>();
        if !traced_uids.is_empty() {
            log(
                "info",
                &format!(
                    "Tracing sync for folder '{}' candidate UIDs: {:?}",
                    folder.name, traced_uids
                ),
            );
        }
        log(
            "info",
            &format!(
                "Fetching {} new messages for folder: {}",
                uids_to_fetch.len(),
                folder.name
            ),
        );
        let account_inner = Arc::clone(account);
        let folder_name_inner = folder.name.to_owned();
        let key_inner = *key;
        let allow_insecure = self.allow_insecure;

        let metadata_list = tokio::task::spawn_blocking(move || {
            let mut metas = Vec::new();
            for uid in uids_to_fetch {
                if should_trace_uid(uid) {
                    log(
                        "info",
                        &format!(
                            "Tracing sync for folder '{}' uid {} via direct RFC822 mode",
                            folder_name_inner, uid
                        ),
                    );
                }
                let mut client = PluginImapClient::new_shared(Arc::clone(&account_inner), allow_insecure);
                let mut session = client.connect(&key_inner).map_err(|e| e.to_string())?;
                let content = session
                    .fetch_content(&folder_name_inner, uid)
                    .map_err(|error| {
                        format!(
                            "Failed to fetch RFC822 for folder '{}' uid {}: {}",
                            folder_name_inner, uid, error
                        )
                    });
                drop(session);
                match content {
                    Ok(content) => match parse_email_metadata_from_rfc822(uid, &content) {
                        Ok(meta) => {
                            if should_trace_uid(uid) {
                                log(
                                    "info",
                                    &format!(
                                        "Tracing sync RFC822 metadata ready for uid {}: subject='{}' date='{}'",
                                        uid, meta.subject, meta.date
                                    ),
                                );
                            }
                            metas.push(meta);
                        }
                        Err(error) => {
                            log(
                                "warn",
                                &format!(
                                    "Failed to parse RFC822 metadata for folder '{}' uid {}: {}",
                                    folder_name_inner, uid, error
                                ),
                            );
                        }
                    },
                    Err(error) => {
                        log("warn", &error);
                    }
                }
            }
            Ok::<Vec<crate::services::plugin_mail_imap::PluginMailMetadata>, String>(metas)
        })
        .await
        .map_err(|e| PluginMailSyncError::ImapError(e.to_string()))?
        .map_err(PluginMailSyncError::ImapError)?;

        for metadata in metadata_list {
            let crate::services::plugin_mail_imap::PluginMailMetadata {
                uid,
                message_id,
                subject,
                from,
                date,
                size,
                has_attachments,
                is_read,
                is_flagged,
            } = metadata;
            if should_trace_uid(uid) {
                log(
                    "info",
                    &format!(
                        "Tracing DB insert for uid {} folder '{}' subject='{}'",
                        uid, folder.name, subject
                    ),
                );
            }
            let from_name = from.as_str().to_owned();
            let new_message = email_message::ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                folder_id: Set(folder.id.to_owned()),
                account_id: Set(account.id.to_owned()),
                uid: Set(uid),
                message_id: Set(match message_id {
                    Some(v) => v,
                    None => format!("{}_{}", account.id, uid),
                }),
                subject: Set(subject),
                from_addr: Set(from),
                from_name: Set(from_name),
                to_addr: Set("[]".to_string()),
                cc_addr: Set(None),
                bcc_addr: Set(None),
                date: Set(date),
                size: Set(size),
                has_attachments: Set(has_attachments),
                attachment_names: Set(None),
                is_read: Set(is_read),
                is_flagged: Set(is_flagged),
                is_replied: Set(false),
                preview_text: Set(None),
                storage_path: Set(None),
                fetched_at: Set(chrono::Utc::now()),
                created_at: Set(chrono::Utc::now()),
            };
            match new_message.insert(self.db.as_ref()).await {
                Ok(_) => {
                    if should_trace_uid(uid) {
                        log(
                            "info",
                            &format!("Tracing DB insert success for uid {}", uid),
                        );
                    }
                    total_messages_synced += 1;
                }
                Err(e) => {
                    log(
                        "error",
                        &format!(
                            "Failed to insert email to DB: {} - {}",
                            account.email_address, e
                        ),
                    );
                    if should_trace_uid(uid) {
                        log(
                            "error",
                            &format!("Tracing DB insert failure for uid {}: {}", uid, e),
                        );
                    }
                }
            }
        }

        Ok(total_messages_synced)
    }

    async fn update_account_total_unread(&self, account_id: &str) -> Result<(), PluginMailSyncError> {


        let total_unread: i64 = email_folder::Entity::find()
            .filter(email_folder::Column::AccountId.eq(account_id))
            .select_only()
            .column(email_folder::Column::UnreadCount)
            .into_tuple()
            .all(self.db.as_ref())
            .await?
            .into_iter()
            .map(|(unread_count,): (i64,)| unread_count)
            .sum();

        let account = email_account::Entity::find_by_id(account_id)
            .one(self.db.as_ref())
            .await?
            .ok_or(PluginMailSyncError::AccountNotFound)?;
        let mut active: email_account::ActiveModel = account.into();
        active.unread_count = Set(Some(total_unread));
        active.last_sync_at = Set(Some(chrono::Utc::now()));
        active.update(self.db.as_ref()).await?;
        log(
            "debug",
            &format!(
                "Updated account {} total unread to: {}",
                account_id, total_unread
            ),
        );
        Ok(())
    }
    async fn ensure_folder(
        &self,
        account: &email_account::Model,
        info: &PluginMailFolderInfo,
    ) -> Result<email_folder::Model, PluginMailSyncError> {
        let existing = email_folder::Entity::find()
            .filter(email_folder::Column::AccountId.eq(&account.id))
            .filter(email_folder::Column::Name.eq(&info.name))
            .one(self.db.as_ref())
            .await
            .map_err(|e| PluginMailSyncError::DatabaseError(e.to_string()))?;
        match existing {
            Some(f) => {
                let mut active: email_folder::ActiveModel = f.into();
                active.display_name = Set(Some(info.display_name.to_owned()));
                active.is_system = Set(info.is_system);
                active
                    .update(self.db.as_ref())
                    .await
                    .map_err(|e| PluginMailSyncError::DatabaseError(e.to_string()))
            }
            None => {
                let new_f = email_folder::ActiveModel {
                    id: Set(Uuid::now_v7().to_string()),
                    account_id: Set(account.id.to_owned()),
                    name: Set(info.name.to_owned()),
                    display_name: Set(Some(info.display_name.to_owned())),
                    parent_id: Set(None),
                    uid_validity: Set(0),
                    uid_next: Set(0),
                    message_count: Set(0),
                    unread_count: Set(0),
                    is_system: Set(info.is_system),
                    sort_order: Set(0),
                    created_at: Set(chrono::Utc::now()),
                    updated_at: Set(chrono::Utc::now()),
                };
                new_f
                    .insert(self.db.as_ref())
                    .await
                    .map_err(|e| PluginMailSyncError::DatabaseError(e.to_string()))
            }
        }
    }
    async fn update_folder_stats(&self, folder_id: &str) -> Result<(), PluginMailSyncError> {
        let message_count = email_message::Entity::find()
            .filter(email_message::Column::FolderId.eq(folder_id))
            .count(self.db.as_ref())
            .await
            .map_err(|e| PluginMailSyncError::DatabaseError(e.to_string()))?;
        let unread_count = email_message::Entity::find()
            .filter(email_message::Column::FolderId.eq(folder_id))
            .filter(email_message::Column::IsRead.eq(false))
            .count(self.db.as_ref())
            .await
            .map_err(|e| PluginMailSyncError::DatabaseError(e.to_string()))?;
        let folder = email_folder::Entity::find_by_id(folder_id)
            .one(self.db.as_ref())
            .await
            .map_err(|e| PluginMailSyncError::DatabaseError(e.to_string()))?
            .ok_or(PluginMailSyncError::DatabaseError("Folder vanished".to_string()))?;
        let mut active: email_folder::ActiveModel = folder.into();
        active.message_count = Set(message_count as i64);
        active.unread_count = Set(unread_count as i64);
        active
            .update(self.db.as_ref())
            .await
            .map_err(|e| PluginMailSyncError::DatabaseError(e.to_string()))?;
        Ok(())
    }

    pub async fn get_enabled_accounts(&self) -> Result<Vec<email_account::Model>, PluginMailSyncError> {
        email_account::Entity::find()
            .filter(email_account::Column::IsActive.eq(true))
            .filter(email_account::Column::SyncEnabled.eq(true))
            .all(self.db.as_ref())
            .await
            .map_err(|e| PluginMailSyncError::DatabaseError(e.to_string()))
    }
}

fn parse_email_metadata_from_rfc822(uid: i64, content: &[u8]) -> Result<PluginMailMetadata, String> {
    let Some(message) = mail_parser::MessageParser::default().parse(content) else {
        return Err("failed to parse RFC822 content".to_string());
    };
    let subject = message
        .subject()
        .map(|value| value.to_string())
        .unwrap_or_else(|| "(no subject)".to_string());
    let from_addr = message
        .from()
        .map(|value| format!("{:?}", value))
        .unwrap_or_else(|| "unknown".to_string());
    let date = message
        .date()
        .map(|value| value.to_rfc3339())
        .unwrap_or_default();
    let message_id = message
        .message_id()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let has_attachments = message.attachments().next().is_some();
    let is_read = false;
    let is_flagged = false;
    let size = content.len() as i64;
    Ok(PluginMailMetadata {
        uid,
        message_id,
        subject,
        from: from_addr.clone(),
        date,
        size,
        is_flagged,
        is_read,
        has_attachments,
    })
}

#[derive(Debug, Clone)]
pub struct PluginMailSyncResult {
    pub folders_synced: i32,
    pub messages_synced: i32,
    pub skipped: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum PluginMailSyncError {
    #[error("Database error: {0}")]
    DatabaseError(String),
    #[error("IMAP error: {0}")]
    ImapError(String),
    #[error("Account not found")]
    AccountNotFound,
}
impl From<sea_orm::DbErr> for PluginMailSyncError {
    fn from(err: sea_orm::DbErr) -> Self {
        PluginMailSyncError::DatabaseError(err.to_string())
    }
}
