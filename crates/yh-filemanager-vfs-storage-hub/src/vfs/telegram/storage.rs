use super::caption::{PartCaption, build_caption, parse_caption};
use super::config::TelegramConnectorConfig;
use super::transport::TelegramTransport;
use crate::business::entities::{telegram_file, telegram_file_part, telegram_part};
use crate::utils::VfsTempFileGuard;
use crate::vfs::types::{VfsBatchError, VfsBatchResult, VfsFileInfo, VfsMetadata};
use crate::vfs::{VfsError, VfsResult, VfsStorage};
use async_trait::async_trait;
use bytes::Bytes;
use futures::{Stream, StreamExt};
use futures::stream::BoxStream;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, EntityTrait, QueryFilter, QueryOrder,
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

pub const STATE_READY: &str = "ready";
pub const STATE_UPLOADING: &str = "uploading";

struct RangeStream {
    rx: std::sync::Mutex<tokio::sync::mpsc::Receiver<VfsResult<Bytes>>>,
}

impl Stream for RangeStream {
    type Item = VfsResult<Bytes>;

    fn poll_next(
        self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        match self.rx.lock() {
            Ok(mut rx) => rx.poll_recv(cx),
            Err(_) => std::task::Poll::Ready(None),
        }
    }
}

#[derive(Clone)]
pub struct TelegramStorage {
    db: Arc<sea_orm::DatabaseConnection>,
    transport: Arc<dyn TelegramTransport>,
    config: Arc<TelegramConnectorConfig>,
    user_id: String,
}

pub fn normalize_path(path: &str) -> VfsResult<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                return Err(VfsError::Internal(format!(
                    "path must not contain '..': {path}"
                )));
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        Ok("/".to_string())
    } else {
        Ok(format!("/{}", parts.join("/")))
    }
}

fn parent_and_name(path: &str) -> (String, String) {
    match path.rsplit_once('/') {
        Some(("", name)) => ("/".to_string(), name.to_string()),
        Some((parent, name)) => (parent.to_string(), name.to_string()),
        None => ("/".to_string(), path.to_string()),
    }
}

fn now() -> chrono::DateTime<chrono::FixedOffset> {
    chrono::Utc::now().fixed_offset()
}

fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

async fn hash_file(path: &Path) -> VfsResult<(u64, String)> {
    let mut file = tokio::fs::File::open(path).await?;
    let mut hasher = Sha256::new();
    let mut size = 0u64;
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        size += n as u64;
    }
    Ok((size, hex::encode(hasher.finalize())))
}

async fn hash_file_slice(path: &Path, offset: u64, len: u64) -> VfsResult<String> {
    let mut file = tokio::fs::File::open(path).await?;
    file.seek(std::io::SeekFrom::Start(offset)).await?;
    let mut hasher = Sha256::new();
    let mut remaining = len;
    let mut buf = vec![0u8; 1024 * 1024];
    while remaining > 0 {
        let want = remaining.min(buf.len() as u64) as usize;
        let n = file.read(&mut buf[..want]).await?;
        if n == 0 {
            return Err(VfsError::Internal(
                "source file ended before the part was fully read".to_string(),
            ));
        }
        hasher.update(&buf[..n]);
        remaining -= n as u64;
    }
    Ok(hex::encode(hasher.finalize()))
}

impl TelegramStorage {
    pub fn new(
        db: Arc<sea_orm::DatabaseConnection>,
        transport: Arc<dyn TelegramTransport>,
        config: Arc<TelegramConnectorConfig>,
        user_id: String,
    ) -> Self {
        Self {
            db,
            transport,
            config,
            user_id,
        }
    }

    pub fn transport(&self) -> Arc<dyn TelegramTransport> {
        Arc::clone(&self.transport)
    }

    fn storage_id(&self) -> &str {
        &self.config.connector_name
    }

    fn info(model: &telegram_file::Model) -> VfsFileInfo {
        VfsFileInfo {
            name: Arc::from(model.name.as_str()),
            path: Arc::from(model.path.as_str()),
            is_dir: model.is_dir,
            size: model.size.max(0) as u64,
            modified: Some(model.updated_at.with_timezone(&chrono::Utc)),
            favorite_color: model.favorite_color,
            has_active_share: None,
            has_active_direct: None,
            trashed_at: model
                .trashed_at
                .map(|value| value.with_timezone(&chrono::Utc)),
            original_path: model.original_path.as_deref().map(Arc::from),
        }
    }

    fn root_info() -> VfsFileInfo {
        VfsFileInfo {
            name: Arc::from(""),
            path: Arc::from("/"),
            is_dir: true,
            size: 0,
            modified: None,
            favorite_color: 0,
            has_active_share: None,
            has_active_direct: None,
            trashed_at: None,
            original_path: None,
        }
    }

    async fn find_ready(&self, path: &str) -> VfsResult<Option<telegram_file::Model>> {
        Ok(telegram_file::Entity::find()
            .filter(telegram_file::Column::StorageId.eq(self.storage_id()))
            .filter(telegram_file::Column::UserId.eq(&self.user_id))
            .filter(telegram_file::Column::Path.eq(path))
            .filter(telegram_file::Column::State.eq(STATE_READY))
            .filter(telegram_file::Column::TrashedAt.is_null())
            .one(self.db.as_ref())
            .await?)
    }

    async fn require_ready(&self, path: &str) -> VfsResult<telegram_file::Model> {
        if path == "/" {
            return Err(VfsError::Internal("root is not a file".to_string()));
        }
        self.find_ready(path)
            .await?
            .ok_or_else(|| VfsError::NotFound(path.to_string()))
    }

    async fn rows_under(&self, path: &str, include_trashed: bool) -> VfsResult<Vec<telegram_file::Model>> {
        let prefix = format!("{path}/");
        let rows = telegram_file::Entity::find()
            .filter(telegram_file::Column::StorageId.eq(self.storage_id()))
            .filter(telegram_file::Column::UserId.eq(&self.user_id))
            .filter(telegram_file::Column::State.eq(STATE_READY))
            .all(self.db.as_ref())
            .await?;
        Ok(rows
            .into_iter()
            .filter(|row| {
                (row.path == path || row.path.starts_with(&prefix))
                    && (include_trashed || row.trashed_at.is_none())
            })
            .collect())
    }

    async fn ensure_parent_dirs(&self, path: &str) -> VfsResult<()> {
        let (parent, _) = parent_and_name(path);
        if parent != "/" {
            self.create_dir_all(&parent).await?;
        }
        Ok(())
    }

    async fn insert_dir_row(&self, path: &str) -> VfsResult<telegram_file::Model> {
        if let Some(existing) = self.find_ready(path).await? {
            if existing.is_dir {
                return Ok(existing);
            }
            return Err(VfsError::Internal(format!(
                "path already exists as a file: {path}"
            )));
        }
        let (parent_path, name) = parent_and_name(path);
        let timestamp = now();
        let model = telegram_file::ActiveModel {
            id: ActiveValue::Set(uuid::Uuid::now_v7().to_string()),
            storage_id: ActiveValue::Set(self.storage_id().to_string()),
            user_id: ActiveValue::Set(self.user_id.clone()),
            parent_path: ActiveValue::Set(parent_path),
            name: ActiveValue::Set(name),
            path: ActiveValue::Set(path.to_string()),
            is_dir: ActiveValue::Set(true),
            size: ActiveValue::Set(0),
            sha256: ActiveValue::Set(None),
            part_count: ActiveValue::Set(0),
            part_size: ActiveValue::Set(0),
            state: ActiveValue::Set(STATE_READY.to_string()),
            favorite_color: ActiveValue::Set(0),
            original_path: ActiveValue::Set(None),
            trashed_at: ActiveValue::Set(None),
            created_at: ActiveValue::Set(timestamp),
            updated_at: ActiveValue::Set(timestamp),
        };
        Ok(model.insert(self.db.as_ref()).await?)
    }

    async fn links_for(&self, file_id: &str) -> VfsResult<Vec<telegram_file_part::Model>> {
        Ok(telegram_file_part::Entity::find()
            .filter(telegram_file_part::Column::FileId.eq(file_id))
            .order_by_asc(telegram_file_part::Column::PartIndex)
            .all(self.db.as_ref())
            .await?)
    }

    async fn part_by_id(&self, part_id: &str) -> VfsResult<telegram_part::Model> {
        telegram_part::Entity::find_by_id(part_id.to_string())
            .one(self.db.as_ref())
            .await?
            .ok_or_else(|| VfsError::Internal(format!("telegram part {part_id} is missing")))
    }

    async fn release_file_parts(&self, file_id: &str) -> VfsResult<Vec<i64>> {
        let links = self.links_for(file_id).await?;
        telegram_file_part::Entity::delete_many()
            .filter(telegram_file_part::Column::FileId.eq(file_id))
            .exec(self.db.as_ref())
            .await?;
        let mut messages_to_delete = Vec::new();
        for link in links {
            if let Some(part) = telegram_part::Entity::find_by_id(link.part_id.clone())
                .one(self.db.as_ref())
                .await?
            {
                let next_ref = part.ref_count - 1;
                if next_ref <= 0 {
                    messages_to_delete.push(part.message_id);
                    telegram_part::Entity::delete_by_id(part.id)
                        .exec(self.db.as_ref())
                        .await?;
                } else {
                    let mut active = telegram_part::ActiveModel::from(part);
                    active.ref_count = ActiveValue::Set(next_ref);
                    active.updated_at = ActiveValue::Set(now());
                    active.update(self.db.as_ref()).await?;
                }
            }
        }
        Ok(messages_to_delete)
    }

    async fn delete_messages_best_effort(&self, message_ids: Vec<i64>) {
        if !message_ids.is_empty() {
            let _ = self.transport.delete_messages(&message_ids).await;
        }
    }

    async fn upload_temp_file(
        &self,
        path: &str,
        temp_path: &Path,
        size: u64,
        file_sha256: &str,
    ) -> VfsResult<VfsFileInfo> {
        self.ensure_parent_dirs(path).await?;
        let part_size = self.config.part_size_bytes;
        let part_count = if size == 0 {
            1
        } else {
            size.div_ceil(part_size)
        };
        let uploading_rows = telegram_file::Entity::find()
            .filter(telegram_file::Column::StorageId.eq(self.storage_id()))
            .filter(telegram_file::Column::UserId.eq(&self.user_id))
            .filter(telegram_file::Column::Path.eq(path))
            .filter(telegram_file::Column::State.eq(STATE_UPLOADING))
            .all(self.db.as_ref())
            .await?;
        let mut resume: Option<telegram_file::Model> = None;
        for row in uploading_rows {
            if row.size == size as i64
                && row.sha256.as_deref() == Some(file_sha256)
                && row.part_size == part_size as i64
            {
                resume = Some(row);
            } else {
                let messages = self.release_file_parts(&row.id).await?;
                telegram_file::Entity::delete_by_id(row.id)
                    .exec(self.db.as_ref())
                    .await?;
                self.delete_messages_best_effort(messages).await;
            }
        }
        let file_row = match resume {
            Some(row) => row,
            None => {
                let (parent_path, name) = parent_and_name(path);
                let timestamp = now();
                telegram_file::ActiveModel {
                    id: ActiveValue::Set(uuid::Uuid::now_v7().to_string()),
                    storage_id: ActiveValue::Set(self.storage_id().to_string()),
                    user_id: ActiveValue::Set(self.user_id.clone()),
                    parent_path: ActiveValue::Set(parent_path),
                    name: ActiveValue::Set(name),
                    path: ActiveValue::Set(path.to_string()),
                    is_dir: ActiveValue::Set(false),
                    size: ActiveValue::Set(size as i64),
                    sha256: ActiveValue::Set(Some(file_sha256.to_string())),
                    part_count: ActiveValue::Set(part_count as i64),
                    part_size: ActiveValue::Set(part_size as i64),
                    state: ActiveValue::Set(STATE_UPLOADING.to_string()),
                    favorite_color: ActiveValue::Set(0),
                    original_path: ActiveValue::Set(None),
                    trashed_at: ActiveValue::Set(None),
                    created_at: ActiveValue::Set(timestamp),
                    updated_at: ActiveValue::Set(timestamp),
                }
                .insert(self.db.as_ref())
                .await?
            }
        };
        let existing: HashMap<i64, telegram_file_part::Model> = self
            .links_for(&file_row.id)
            .await?
            .into_iter()
            .map(|link| (link.part_index, link))
            .collect();
        let file_name = parent_and_name(path).1;
        for index in 0..part_count {
            if existing.contains_key(&(index as i64)) {
                continue;
            }
            let offset = index * part_size;
            let len = if size == 0 {
                0
            } else {
                (size - offset).min(part_size)
            };
            let part_sha256 = hash_file_slice(temp_path, offset, len).await?;
            let caption = build_caption(&PartCaption {
                file_id: file_row.id.clone(),
                user_id: self.user_id.clone(),
                path: path.to_string(),
                file_size: size,
                file_sha256: file_sha256.to_string(),
                part_index: index,
                part_count,
                part_size: len,
                part_sha256: part_sha256.clone(),
            });
            let message_id = self
                .transport
                .upload_part_file(temp_path, offset, len, &file_name, &caption)
                .await
                .map_err(VfsError::Internal)?;
            let timestamp = now();
            let part = telegram_part::ActiveModel {
                id: ActiveValue::Set(uuid::Uuid::now_v7().to_string()),
                storage_id: ActiveValue::Set(self.storage_id().to_string()),
                message_id: ActiveValue::Set(message_id),
                size: ActiveValue::Set(len as i64),
                sha256: ActiveValue::Set(part_sha256),
                ref_count: ActiveValue::Set(1),
                created_at: ActiveValue::Set(timestamp),
                updated_at: ActiveValue::Set(timestamp),
            }
            .insert(self.db.as_ref())
            .await?;
            telegram_file_part::ActiveModel {
                file_id: ActiveValue::Set(file_row.id.clone()),
                part_index: ActiveValue::Set(index as i64),
                part_id: ActiveValue::Set(part.id),
                offset: ActiveValue::Set(offset as i64),
                size: ActiveValue::Set(len as i64),
            }
            .insert(self.db.as_ref())
            .await?;
        }
        if let Some(old) = self.find_ready(path).await? {
            if old.is_dir {
                return Err(VfsError::Internal(format!(
                    "path already exists as a directory: {path}"
                )));
            }
            let messages = self.release_file_parts(&old.id).await?;
            telegram_file::Entity::delete_by_id(old.id)
                .exec(self.db.as_ref())
                .await?;
            self.delete_messages_best_effort(messages).await;
        }
        let mut active = telegram_file::ActiveModel::from(file_row);
        active.state = ActiveValue::Set(STATE_READY.to_string());
        active.updated_at = ActiveValue::Set(now());
        let ready = active.update(self.db.as_ref()).await?;
        Ok(Self::info(&ready))
    }

    pub async fn rebuild_index(&self) -> VfsResult<usize> {
        let messages = self
            .transport
            .list_saved_messages()
            .await
            .map_err(VfsError::Internal)?;
        let mut groups: BTreeMap<String, Vec<(i64, PartCaption)>> = BTreeMap::new();
        for message in messages {
            if let Some(caption) = parse_caption(&message.caption)
                && caption.user_id == self.user_id
            {
                groups
                    .entry(caption.file_id.clone())
                    .or_default()
                    .push((message.message_id, caption));
            }
        }
        let mut rebuilt = 0usize;
        for (file_id, mut parts) in groups {
            parts.sort_by_key(|(_, caption)| caption.part_index);
            let Some(first) = parts.first().map(|(_, caption)| caption.clone()) else {
                continue;
            };
            if parts.len() as u64 != first.part_count {
                continue;
            }
            let complete = parts
                .iter()
                .enumerate()
                .all(|(index, (_, caption))| caption.part_index == index as u64);
            if !complete {
                continue;
            }
            if telegram_file::Entity::find_by_id(file_id.clone())
                .one(self.db.as_ref())
                .await?
                .is_some()
            {
                continue;
            }
            let path = normalize_path(&first.path)?;
            if self.find_ready(&path).await?.is_some() {
                continue;
            }
            self.ensure_parent_dirs(&path).await?;
            let (parent_path, name) = parent_and_name(&path);
            let timestamp = now();
            let part_size = parts
                .iter()
                .map(|(_, caption)| caption.part_size)
                .max()
                .unwrap_or_default();
            telegram_file::ActiveModel {
                id: ActiveValue::Set(file_id.clone()),
                storage_id: ActiveValue::Set(self.storage_id().to_string()),
                user_id: ActiveValue::Set(self.user_id.clone()),
                parent_path: ActiveValue::Set(parent_path),
                name: ActiveValue::Set(name),
                path: ActiveValue::Set(path),
                is_dir: ActiveValue::Set(false),
                size: ActiveValue::Set(first.file_size as i64),
                sha256: ActiveValue::Set(Some(first.file_sha256.clone())),
                part_count: ActiveValue::Set(first.part_count as i64),
                part_size: ActiveValue::Set(part_size as i64),
                state: ActiveValue::Set(STATE_READY.to_string()),
                favorite_color: ActiveValue::Set(0),
                original_path: ActiveValue::Set(None),
                trashed_at: ActiveValue::Set(None),
                created_at: ActiveValue::Set(timestamp),
                updated_at: ActiveValue::Set(timestamp),
            }
            .insert(self.db.as_ref())
            .await?;
            let mut offset = 0i64;
            for (message_id, caption) in parts {
                let existing_part = telegram_part::Entity::find()
                    .filter(telegram_part::Column::StorageId.eq(self.storage_id()))
                    .filter(telegram_part::Column::MessageId.eq(message_id))
                    .one(self.db.as_ref())
                    .await?;
                let part_id = match existing_part {
                    Some(part) => {
                        let mut active = telegram_part::ActiveModel::from(part.clone());
                        active.ref_count = ActiveValue::Set(part.ref_count + 1);
                        active.updated_at = ActiveValue::Set(now());
                        active.update(self.db.as_ref()).await?;
                        part.id
                    }
                    None => {
                        telegram_part::ActiveModel {
                            id: ActiveValue::Set(uuid::Uuid::now_v7().to_string()),
                            storage_id: ActiveValue::Set(self.storage_id().to_string()),
                            message_id: ActiveValue::Set(message_id),
                            size: ActiveValue::Set(caption.part_size as i64),
                            sha256: ActiveValue::Set(caption.part_sha256.clone()),
                            ref_count: ActiveValue::Set(1),
                            created_at: ActiveValue::Set(now()),
                            updated_at: ActiveValue::Set(now()),
                        }
                        .insert(self.db.as_ref())
                        .await?
                        .id
                    }
                };
                telegram_file_part::ActiveModel {
                    file_id: ActiveValue::Set(file_id.clone()),
                    part_index: ActiveValue::Set(caption.part_index as i64),
                    part_id: ActiveValue::Set(part_id),
                    offset: ActiveValue::Set(offset),
                    size: ActiveValue::Set(caption.part_size as i64),
                }
                .insert(self.db.as_ref())
                .await?;
                offset += caption.part_size as i64;
            }
            rebuilt += 1;
        }
        Ok(rebuilt)
    }

    async fn read_range_bytes(
        &self,
        model: &telegram_file::Model,
        start: u64,
        end: u64,
    ) -> VfsResult<Bytes> {
        let size = model.size.max(0) as u64;
        if start >= size || end <= start {
            return Ok(Bytes::new());
        }
        let end = end.min(size);
        let links = self.links_for(&model.id).await?;
        let mut out = Vec::with_capacity((end - start) as usize);
        for link in links {
            let link_start = link.offset.max(0) as u64;
            let link_end = link_start + link.size.max(0) as u64;
            if link_end <= start || link_start >= end {
                continue;
            }
            let part = self.part_by_id(&link.part_id).await?;
            let slice_start = start.max(link_start) - link_start;
            let slice_end = end.min(link_end) - link_start;
            let data = self
                .transport
                .download_part_range(part.message_id, slice_start, slice_end - slice_start)
                .await
                .map_err(VfsError::Internal)?;
            if data.len() as u64 != slice_end - slice_start {
                return Err(VfsError::Internal(format!(
                    "telegram part {} returned {} bytes, expected {}",
                    link.part_index,
                    data.len(),
                    slice_end - slice_start
                )));
            }
            out.extend_from_slice(&data);
        }
        if out.len() as u64 != end - start {
            return Err(VfsError::Internal(
                "telegram index is missing parts for this file".to_string(),
            ));
        }
        Ok(Bytes::from(out))
    }
}

#[async_trait]
impl VfsStorage for TelegramStorage {
    async fn read(&self, path: &str) -> VfsResult<(Bytes, VfsFileInfo)> {
        let path = normalize_path(path)?;
        let model = self.require_ready(&path).await?;
        if model.is_dir {
            return Err(VfsError::Internal(format!("path is a directory: {path}")));
        }
        let data = self
            .read_range_bytes(&model, 0, model.size.max(0) as u64)
            .await?;
        if let Some(expected) = &model.sha256
            && &sha256_hex(&data) != expected
        {
            return Err(VfsError::Internal(format!(
                "telegram file checksum mismatch: {path}"
            )));
        }
        Ok((data, Self::info(&model)))
    }

    async fn write(&self, path: &str, data: Bytes) -> VfsResult<VfsFileInfo> {
        let stream = futures::stream::once(async move { Ok(data) });
        self.write_stream(path, Box::pin(stream)).await
    }

    async fn delete(&self, path: &str) -> VfsResult<VfsFileInfo> {
        let path = normalize_path(path)?;
        if path == "/" {
            return Err(VfsError::Internal("cannot delete the root directory".to_string()));
        }
        let rows = self.rows_under(&path, true).await?;
        let target = rows
            .iter()
            .find(|row| row.path == path)
            .cloned()
            .ok_or_else(|| VfsError::NotFound(path.clone()))?;
        let mut messages = Vec::new();
        let mut sorted = rows;
        sorted.sort_by_key(|row| std::cmp::Reverse(row.path.len()));
        for row in sorted {
            if !row.is_dir {
                messages.extend(self.release_file_parts(&row.id).await?);
            }
            telegram_file::Entity::delete_by_id(row.id)
                .exec(self.db.as_ref())
                .await?;
        }
        self.delete_messages_best_effort(messages).await;
        Ok(Self::info(&target))
    }

    async fn list(&self, path: &str) -> VfsResult<Vec<VfsFileInfo>> {
        let path = normalize_path(path)?;
        if path != "/" {
            let model = self.require_ready(&path).await?;
            if !model.is_dir {
                return Err(VfsError::Internal(format!(
                    "path is not a directory: {path}"
                )));
            }
        }
        let rows = telegram_file::Entity::find()
            .filter(telegram_file::Column::StorageId.eq(self.storage_id()))
            .filter(telegram_file::Column::UserId.eq(&self.user_id))
            .filter(telegram_file::Column::ParentPath.eq(&path))
            .filter(telegram_file::Column::State.eq(STATE_READY))
            .filter(telegram_file::Column::TrashedAt.is_null())
            .order_by_desc(telegram_file::Column::IsDir)
            .order_by_asc(telegram_file::Column::Name)
            .all(self.db.as_ref())
            .await?;
        Ok(rows.iter().map(Self::info).collect())
    }

    fn list_stream(&self, path: &str) -> BoxStream<'static, VfsResult<VfsFileInfo>> {
        let storage = self.clone();
        let path = path.to_string();
        Box::pin(futures::stream::once(async move {
            storage.list(&path).await
        })
        .flat_map(|result| match result {
            Ok(items) => futures::stream::iter(items.into_iter().map(Ok)).left_stream(),
            Err(err) => futures::stream::once(async move { Err(err) }).right_stream(),
        }))
    }

    async fn list_recursive(&self, path: &str) -> VfsResult<Vec<VfsFileInfo>> {
        let path = normalize_path(path)?;
        let rows = if path == "/" {
            telegram_file::Entity::find()
                .filter(telegram_file::Column::StorageId.eq(self.storage_id()))
                .filter(telegram_file::Column::UserId.eq(&self.user_id))
                .filter(telegram_file::Column::State.eq(STATE_READY))
                .filter(telegram_file::Column::TrashedAt.is_null())
                .order_by_asc(telegram_file::Column::Path)
                .all(self.db.as_ref())
                .await?
        } else {
            let mut rows = self.rows_under(&path, false).await?;
            rows.sort_by(|a, b| a.path.cmp(&b.path));
            rows
        };
        Ok(rows.iter().map(Self::info).collect())
    }

    async fn exists(&self, path: &str) -> VfsResult<bool> {
        let path = normalize_path(path)?;
        if path == "/" {
            return Ok(true);
        }
        Ok(self.find_ready(&path).await?.is_some())
    }

    async fn stat(&self, path: &str) -> VfsResult<VfsFileInfo> {
        let path = normalize_path(path)?;
        if path == "/" {
            return Ok(Self::root_info());
        }
        Ok(Self::info(&self.require_ready(&path).await?))
    }

    async fn read_stream(
        &self,
        path: &str,
    ) -> VfsResult<(
        Pin<Box<dyn Stream<Item = VfsResult<Bytes>> + Send + Sync>>,
        VfsFileInfo,
    )> {
        let info = self.stat(path).await?;
        self.read_stream_range(path, 0..info.size).await
    }

    async fn read_stream_range(
        &self,
        path: &str,
        range: std::ops::Range<u64>,
    ) -> VfsResult<(
        Pin<Box<dyn Stream<Item = VfsResult<Bytes>> + Send + Sync>>,
        VfsFileInfo,
    )> {
        let path = normalize_path(path)?;
        let model = self.require_ready(&path).await?;
        if model.is_dir {
            return Err(VfsError::Internal(format!("path is a directory: {path}")));
        }
        let info = Self::info(&model);
        let storage = self.clone();
        let (tx, rx) = tokio::sync::mpsc::channel::<VfsResult<Bytes>>(4);
        tokio::spawn(async move {
            let mut start = range.start;
            while start < range.end {
                let next = (start + 1024 * 1024).min(range.end);
                match storage.read_range_bytes(&model, start, next).await {
                    Ok(data) => {
                        if tx.send(Ok(data)).await.is_err() {
                            return;
                        }
                    }
                    Err(error) => {
                        let _ = tx.send(Err(error)).await;
                        return;
                    }
                }
                start = next;
            }
        });
        Ok((Box::pin(RangeStream { rx: std::sync::Mutex::new(rx) }), info))
    }

    async fn write_stream(
        &self,
        path: &str,
        mut stream: BoxStream<'static, VfsResult<Bytes>>,
    ) -> VfsResult<VfsFileInfo> {
        let path = normalize_path(path)?;
        if path == "/" {
            return Err(VfsError::Internal("cannot write to the root directory".to_string()));
        }
        tokio::fs::create_dir_all(&self.config.temp_dir).await?;
        let temp_path: PathBuf = self
            .config
            .temp_dir
            .join(format!("upload-{}.tmp", uuid::Uuid::now_v7()));
        let result = async {
            let mut file = tokio::fs::File::create(&temp_path).await?;
            let mut hasher = Sha256::new();
            let mut size = 0u64;
            while let Some(chunk) = stream.next().await {
                let chunk = chunk?;
                hasher.update(&chunk);
                size += chunk.len() as u64;
                file.write_all(&chunk).await?;
            }
            file.flush().await?;
            drop(file);
            let file_sha256 = hex::encode(hasher.finalize());
            let (stored_size, stored_sha256) = hash_file(&temp_path).await?;
            if stored_size != size || stored_sha256 != file_sha256 {
                return Err(VfsError::Internal(
                    "temporary upload file checksum mismatch".to_string(),
                ));
            }
            self.upload_temp_file(&path, &temp_path, size, &file_sha256)
                .await
        }
        .await;
        let _ = tokio::fs::remove_file(&temp_path).await;
        result
    }

    async fn metadata(&self, path: &str) -> VfsResult<VfsMetadata> {
        let info = self.stat(path).await?;
        Ok(VfsMetadata {
            content_type: mime_guess::from_path(info.path.as_ref())
                .first()
                .map(|mime| Arc::from(mime.as_ref())),
            etag: None,
            path: info.path,
            is_dir: info.is_dir,
            size: info.size,
            modified: info.modified,
        })
    }

    async fn read_range(&self, path: &str, start: u64, end: u64) -> VfsResult<(Bytes, VfsFileInfo)> {
        let path = normalize_path(path)?;
        let model = self.require_ready(&path).await?;
        if model.is_dir {
            return Err(VfsError::Internal(format!("path is a directory: {path}")));
        }
        let data = self.read_range_bytes(&model, start, end).await?;
        Ok((data, Self::info(&model)))
    }

    async fn write_at(&self, _path: &str, _offset: u64, _data: Bytes) -> VfsResult<VfsFileInfo> {
        Err(VfsError::Internal(
            "random write is not supported by the telegram storage backend".to_string(),
        ))
    }

    async fn set_times(
        &self,
        path: &str,
        _atime: Option<u64>,
        _mtime: Option<u64>,
    ) -> VfsResult<VfsFileInfo> {
        self.stat(path).await
    }

    async fn check_quota(&self, _additional_size: i64) -> VfsResult<()> {
        Ok(())
    }

    async fn get_quota(&self) -> VfsResult<(u64, Option<u64>)> {
        let used = self.get_recursive_size("/").await?.max(0) as u64;
        Ok((used, None))
    }

    async fn create_dir(&self, path: &str) -> VfsResult<VfsFileInfo> {
        let path = normalize_path(path)?;
        if path == "/" {
            return Ok(Self::root_info());
        }
        self.ensure_parent_dirs(&path).await?;
        Ok(Self::info(&self.insert_dir_row(&path).await?))
    }

    async fn create_dir_all(&self, path: &str) -> VfsResult<VfsFileInfo> {
        let path = normalize_path(path)?;
        if path == "/" {
            return Ok(Self::root_info());
        }
        let mut current = String::new();
        let mut last = Self::root_info();
        for part in path.trim_start_matches('/').split('/') {
            current.push('/');
            current.push_str(part);
            last = Self::info(&self.insert_dir_row(&current).await?);
        }
        Ok(last)
    }

    async fn move_file(&self, src: &str, dst: &str) -> VfsResult<VfsFileInfo> {
        let src = normalize_path(src)?;
        let dst = normalize_path(dst)?;
        if src == "/" || dst == "/" {
            return Err(VfsError::Internal("cannot move the root directory".to_string()));
        }
        if dst == src || dst.starts_with(&format!("{src}/")) {
            return Err(VfsError::Internal(
                "cannot move a path into itself".to_string(),
            ));
        }
        if self.find_ready(&dst).await?.is_some() {
            return Err(VfsError::Internal(format!(
                "destination already exists: {dst}"
            )));
        }
        let rows = self.rows_under(&src, false).await?;
        if !rows.iter().any(|row| row.path == src) {
            return Err(VfsError::NotFound(src));
        }
        self.ensure_parent_dirs(&dst).await?;
        let mut moved = None;
        for row in rows {
            let suffix = row.path.strip_prefix(&src).unwrap_or_default().to_string();
            let new_path = format!("{dst}{suffix}");
            let (parent_path, name) = parent_and_name(&new_path);
            let mut active = telegram_file::ActiveModel::from(row);
            active.parent_path = ActiveValue::Set(parent_path);
            active.name = ActiveValue::Set(name);
            active.path = ActiveValue::Set(new_path);
            active.updated_at = ActiveValue::Set(now());
            let updated = active.update(self.db.as_ref()).await?;
            if suffix.is_empty() {
                moved = Some(updated);
            }
        }
        moved
            .map(|model| Self::info(&model))
            .ok_or_else(|| VfsError::NotFound(src))
    }

    async fn copy_file(&self, src: &str, dst: &str) -> VfsResult<VfsFileInfo> {
        let src = normalize_path(src)?;
        let dst = normalize_path(dst)?;
        if src == "/" || dst == "/" {
            return Err(VfsError::Internal("cannot copy the root directory".to_string()));
        }
        if dst == src || dst.starts_with(&format!("{src}/")) {
            return Err(VfsError::Internal(
                "cannot copy a path into itself".to_string(),
            ));
        }
        if self.find_ready(&dst).await?.is_some() {
            return Err(VfsError::Internal(format!(
                "destination already exists: {dst}"
            )));
        }
        let rows = self.rows_under(&src, false).await?;
        if !rows.iter().any(|row| row.path == src) {
            return Err(VfsError::NotFound(src));
        }
        self.ensure_parent_dirs(&dst).await?;
        let mut copied = None;
        let mut sorted = rows;
        sorted.sort_by_key(|row| row.path.len());
        for row in sorted {
            let suffix = row.path.strip_prefix(&src).unwrap_or_default().to_string();
            let new_path = format!("{dst}{suffix}");
            let (parent_path, name) = parent_and_name(&new_path);
            let timestamp = now();
            let new_row = telegram_file::ActiveModel {
                id: ActiveValue::Set(uuid::Uuid::now_v7().to_string()),
                storage_id: ActiveValue::Set(self.storage_id().to_string()),
                user_id: ActiveValue::Set(self.user_id.clone()),
                parent_path: ActiveValue::Set(parent_path),
                name: ActiveValue::Set(name),
                path: ActiveValue::Set(new_path),
                is_dir: ActiveValue::Set(row.is_dir),
                size: ActiveValue::Set(row.size),
                sha256: ActiveValue::Set(row.sha256.clone()),
                part_count: ActiveValue::Set(row.part_count),
                part_size: ActiveValue::Set(row.part_size),
                state: ActiveValue::Set(STATE_READY.to_string()),
                favorite_color: ActiveValue::Set(0),
                original_path: ActiveValue::Set(None),
                trashed_at: ActiveValue::Set(None),
                created_at: ActiveValue::Set(timestamp),
                updated_at: ActiveValue::Set(timestamp),
            }
            .insert(self.db.as_ref())
            .await?;
            if !row.is_dir {
                for link in self.links_for(&row.id).await? {
                    let part = self.part_by_id(&link.part_id).await?;
                    let mut active = telegram_part::ActiveModel::from(part.clone());
                    active.ref_count = ActiveValue::Set(part.ref_count + 1);
                    active.updated_at = ActiveValue::Set(now());
                    active.update(self.db.as_ref()).await?;
                    telegram_file_part::ActiveModel {
                        file_id: ActiveValue::Set(new_row.id.clone()),
                        part_index: ActiveValue::Set(link.part_index),
                        part_id: ActiveValue::Set(link.part_id),
                        offset: ActiveValue::Set(link.offset),
                        size: ActiveValue::Set(link.size),
                    }
                    .insert(self.db.as_ref())
                    .await?;
                }
            }
            if suffix.is_empty() {
                copied = Some(new_row);
            }
        }
        copied
            .map(|model| Self::info(&model))
            .ok_or_else(|| VfsError::NotFound(src))
    }

    async fn canonicalize_path(&self, path: &str) -> VfsResult<String> {
        normalize_path(path)
    }

    async fn batch_remove(&self, paths: &[String]) -> VfsResult<VfsBatchResult> {
        let mut result = VfsBatchResult::default();
        for path in paths {
            match self.delete(path).await {
                Ok(info) => result.success.push(info.path),
                Err(err) => result.failed.push(VfsBatchError {
                    path: Arc::from(path.as_str()),
                    error: Arc::from(err.to_string().as_str()),
                }),
            }
        }
        Ok(result)
    }

    async fn batch_move(&self, src_paths: &[String], dst_dir: &str) -> VfsResult<VfsBatchResult> {
        let dst_dir = normalize_path(dst_dir)?;
        let mut result = VfsBatchResult::default();
        for src in src_paths {
            let name = parent_and_name(&normalize_path(src)?).1;
            let dst = if dst_dir == "/" {
                format!("/{name}")
            } else {
                format!("{dst_dir}/{name}")
            };
            match self.move_file(src, &dst).await {
                Ok(info) => result.success.push(info.path),
                Err(err) => result.failed.push(VfsBatchError {
                    path: Arc::from(src.as_str()),
                    error: Arc::from(err.to_string().as_str()),
                }),
            }
        }
        Ok(result)
    }

    async fn compress(
        &self,
        _source_path: &str,
        _target_path: &str,
        _user_id: &str,
        _password: Option<&str>,
        _encrypt_filenames: bool,
    ) -> VfsResult<VfsFileInfo> {
        Err(VfsError::Internal(
            "compression is not supported by the telegram storage backend".to_string(),
        ))
    }

    async fn decompress(
        &self,
        _archive_path: &str,
        _target_dir: &str,
        _user_id: &str,
        _overwrite: bool,
        _password: Option<&str>,
    ) -> VfsResult<VfsFileInfo> {
        Err(VfsError::Internal(
            "decompression is not supported by the telegram storage backend".to_string(),
        ))
    }

    async fn create_temp_file_for_upload(
        &self,
    ) -> VfsResult<(PathBuf, VfsTempFileGuard)> {
        tokio::fs::create_dir_all(&self.config.temp_dir).await?;
        let manager =
            crate::utils::temp_file::VfsTempFileManager::with_temp_dir(&self.config.temp_dir);
        manager
            .create_user_temp_file(&self.user_id, "upload")
            .await
            .map_err(|err| VfsError::Internal(err.to_string()))
    }

    fn get_backend_type(&self) -> String {
        "telegram".to_string()
    }

    fn get_recursive_size(
        &self,
        path: &str,
    ) -> futures::future::BoxFuture<'static, VfsResult<i64>> {
        let storage = self.clone();
        let path = path.to_string();
        Box::pin(async move {
            let path = normalize_path(&path)?;
            let rows = if path == "/" {
                telegram_file::Entity::find()
                    .filter(telegram_file::Column::StorageId.eq(storage.storage_id()))
                    .filter(telegram_file::Column::UserId.eq(&storage.user_id))
                    .filter(telegram_file::Column::State.eq(STATE_READY))
                    .filter(telegram_file::Column::TrashedAt.is_null())
                    .all(storage.db.as_ref())
                    .await?
            } else {
                storage.rows_under(&path, false).await?
            };
            Ok(rows
                .iter()
                .filter(|row| !row.is_dir)
                .map(|row| row.size)
                .sum())
        })
    }

    async fn set_favorite(&self, path: &str, color: i32) -> VfsResult<VfsFileInfo> {
        let path = normalize_path(path)?;
        let model = self.require_ready(&path).await?;
        let mut active = telegram_file::ActiveModel::from(model);
        active.favorite_color = ActiveValue::Set(color);
        active.updated_at = ActiveValue::Set(now());
        Ok(Self::info(&active.update(self.db.as_ref()).await?))
    }

    async fn list_favorites(&self, color_filter: Option<i32>) -> VfsResult<Vec<VfsFileInfo>> {
        let mut query = telegram_file::Entity::find()
            .filter(telegram_file::Column::StorageId.eq(self.storage_id()))
            .filter(telegram_file::Column::UserId.eq(&self.user_id))
            .filter(telegram_file::Column::State.eq(STATE_READY))
            .filter(telegram_file::Column::TrashedAt.is_null())
            .filter(telegram_file::Column::FavoriteColor.ne(0));
        if let Some(color) = color_filter {
            query = query.filter(telegram_file::Column::FavoriteColor.eq(color));
        }
        let rows = query
            .order_by_asc(telegram_file::Column::Path)
            .all(self.db.as_ref())
            .await?;
        Ok(rows.iter().map(Self::info).collect())
    }

    async fn move_to_trash(&self, path: &str) -> VfsResult<VfsFileInfo> {
        let path = normalize_path(path)?;
        if path == "/" {
            return Err(VfsError::Internal(
                "cannot move the root directory to trash".to_string(),
            ));
        }
        let rows = self.rows_under(&path, false).await?;
        let target = rows
            .iter()
            .find(|row| row.path == path)
            .cloned()
            .ok_or_else(|| VfsError::NotFound(path.clone()))?;
        let timestamp = now();
        for row in rows {
            let is_target = row.path == path;
            let mut active = telegram_file::ActiveModel::from(row);
            active.trashed_at = ActiveValue::Set(Some(timestamp));
            if is_target {
                active.original_path = ActiveValue::Set(Some(path.clone()));
            }
            active.updated_at = ActiveValue::Set(timestamp);
            active.update(self.db.as_ref()).await?;
        }
        let mut info = Self::info(&target);
        info.trashed_at = Some(timestamp.with_timezone(&chrono::Utc));
        info.original_path = Some(Arc::from(path.as_str()));
        Ok(info)
    }

    async fn restore_from_trash(&self, path: &str) -> VfsResult<VfsFileInfo> {
        let path = normalize_path(path)?;
        let rows = telegram_file::Entity::find()
            .filter(telegram_file::Column::StorageId.eq(self.storage_id()))
            .filter(telegram_file::Column::UserId.eq(&self.user_id))
            .filter(telegram_file::Column::State.eq(STATE_READY))
            .filter(telegram_file::Column::TrashedAt.is_not_null())
            .all(self.db.as_ref())
            .await?;
        let prefix = format!("{path}/");
        let selected: Vec<_> = rows
            .into_iter()
            .filter(|row| row.path == path || row.path.starts_with(&prefix))
            .collect();
        let target = selected
            .iter()
            .find(|row| row.path == path)
            .cloned()
            .ok_or_else(|| VfsError::NotFound(path.clone()))?;
        if self.find_ready(&path).await?.is_some() {
            return Err(VfsError::Internal(format!(
                "a live path already exists at the restore destination: {path}"
            )));
        }
        for row in selected {
            let mut active = telegram_file::ActiveModel::from(row);
            active.trashed_at = ActiveValue::Set(None);
            active.original_path = ActiveValue::Set(None);
            active.updated_at = ActiveValue::Set(now());
            active.update(self.db.as_ref()).await?;
        }
        Ok(Self::info(&target))
    }

    async fn list_trash(&self) -> VfsResult<Vec<VfsFileInfo>> {
        let rows = telegram_file::Entity::find()
            .filter(telegram_file::Column::StorageId.eq(self.storage_id()))
            .filter(telegram_file::Column::UserId.eq(&self.user_id))
            .filter(telegram_file::Column::State.eq(STATE_READY))
            .filter(telegram_file::Column::TrashedAt.is_not_null())
            .filter(telegram_file::Column::OriginalPath.is_not_null())
            .order_by_desc(telegram_file::Column::TrashedAt)
            .all(self.db.as_ref())
            .await?;
        Ok(rows.iter().map(Self::info).collect())
    }

    async fn sync_index(&self, path: &str) -> VfsResult<Vec<VfsFileInfo>> {
        self.rebuild_index().await?;
        self.list(path).await
    }

    async fn migrate_storage(&self, _path: &str, _target_storage_id: &str) -> VfsResult<VfsFileInfo> {
        Err(VfsError::Internal(
            "storage migration is not supported by the telegram storage backend".to_string(),
        ))
    }
}
