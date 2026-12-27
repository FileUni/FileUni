use futures::{StreamExt, TryStreamExt};
use hyper::header;
use hyper::http::HeaderMap;
use s3s::dto::*;
use s3s::{S3, S3Error, S3Result};
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QuerySelect};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;
use yh_filemanager_vfs_storage_hub::VfsStorageHub;
use yh_filemanager_vfs_storage_hub::business::services::UserSettingsService;
use yh_filemanager_vfs_storage_hub::vfs::{LOGICAL_TEMP_PREFIX, VfsError, VfsStorage};

#[derive(Clone, Serialize, Deserialize)]
struct MultipartUploadState {
    upload_id: String,
    user_id: String,
    key: String,
    bucket: String,
    parts: HashMap<i32, MultipartPartInfo>,
    created_at: SystemTime,
}
impl MultipartUploadState {
    fn new(upload_id: &str, user_id: &str, key: &str, bucket: &str) -> Self {
        Self {
            upload_id: upload_id.to_string(),
            user_id: user_id.to_string(),
            key: key.to_string(),
            bucket: bucket.to_string(),
            parts: HashMap::new(),
            created_at: SystemTime::now(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct MultipartPartInfo {
    size: u64,
    md5_raw: Vec<u8>,
    last_modified: SystemTime,
}

#[derive(Clone, Serialize, Deserialize, Default)]
struct ObjectMetadataSidecar {
    content_type: Option<String>,
    cache_control: Option<String>,
    user_metadata: HashMap<String, String>,
}

struct ListedObjectsPage {
    contents: Vec<Object>,
    common_prefixes: Vec<CommonPrefix>,
    is_truncated: bool,
    next_marker: Option<String>,
    next_continuation_token: Option<String>,
}

#[derive(Clone)]
pub struct VfsS3Service {
    db: Arc<DatabaseConnection>,
    hub: Arc<VfsStorageHub>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
}
impl VfsS3Service {
    #[inline]
    fn configured_bucket_name() -> String {
        crate::config::get_s3_config_manager()
            .and_then(|manager| {
                manager
                    .get_config_arc()
                    .try_read()
                    .ok()
                    .map(|config| config.file_manager_s3.get_bucket_name().to_string())
            })
            .unwrap_or_else(|| crate::VIRTUAL_BUCKET_NAME.to_string())
    }

    #[inline]
    fn list_objects_page_size() -> usize {
        match yh_config_infra::utils::current_hardware_profile() {
            "low_memory" => 256,
            "throughput" => 2000,
            _ => 1000,
        }
    }

    #[inline]
    fn multipart_state_key(upload_id: &str) -> String {
        format!("s3:multipart:{}", upload_id)
    }

    #[inline]
    fn multipart_index_prefix(user_id: &str, bucket: &str) -> String {
        format!("s3:multipart_idx:{}:{}:", user_id, bucket)
    }

    #[inline]
    fn multipart_index_key(user_id: &str, bucket: &str, upload_id: &str) -> String {
        format!(
            "{}{}",
            Self::multipart_index_prefix(user_id, bucket),
            upload_id
        )
    }

    #[inline]
    fn ensure_bucket_exists(bucket: &str) -> S3Result<()> {
        if bucket == Self::configured_bucket_name() {
            Ok(())
        } else {
            Err(S3Error::new(s3s::S3ErrorCode::NoSuchBucket))
        }
    }

    #[inline]
    fn object_metadata_key(user_id: &str, bucket: &str, key: &str) -> String {
        format!(
            "s3:meta:{}:{}:{}",
            user_id,
            bucket,
            urlencoding::encode(key)
        )
    }

    async fn get_object_metadata(
        &self,
        user_id: &str,
        bucket: &str,
        key: &str,
    ) -> S3Result<ObjectMetadataSidecar> {
        let meta_key = Self::object_metadata_key(user_id, bucket, key);
        yh_fast_kv_storage_hub::api::helpers::get_json::<ObjectMetadataSidecar>(&meta_key)
            .await
            .map_err(|e| S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string()))
            .map(|v| v.unwrap_or_default())
    }

    async fn set_object_metadata(
        &self,
        user_id: &str,
        bucket: &str,
        key: &str,
        metadata: &ObjectMetadataSidecar,
    ) -> S3Result<()> {
        let meta_key = Self::object_metadata_key(user_id, bucket, key);
        yh_fast_kv_storage_hub::api::helpers::set_json(&meta_key, metadata, Some(30 * 24 * 3600))
            .await
            .map_err(|e| S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string()))
    }

    async fn delete_object_metadata(&self, user_id: &str, bucket: &str, key: &str) {
        let meta_key = Self::object_metadata_key(user_id, bucket, key);
        let _ = yh_fast_kv_storage_hub::api::helpers::del(&meta_key).await;
    }

    #[inline]
    fn parse_content_type(value: Option<String>) -> Option<ContentType> {
        value.and_then(|v| v.parse().ok())
    }

    pub fn new(
        db: Arc<DatabaseConnection>,
        hub: Arc<VfsStorageHub>,
        journal_logger: Arc<yh_journal_log::JournalLogger>,
        sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
    ) -> Self {
        Self {
            db,
            hub,
            journal_logger,
            sentinel,
        }
    }
    async fn get_multipart_state(
        &self,
        upload_id: &str,
        current_user_id: &str,
    ) -> S3Result<MultipartUploadState> {
        let key = Self::multipart_state_key(upload_id);
        let state: Option<MultipartUploadState> =
            yh_fast_kv_storage_hub::api::helpers::get_json(&key)
                .await
                .map_err(|e| {
                    S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string())
                })?;
        let state = state.ok_or_else(|| S3Error::new(s3s::S3ErrorCode::NoSuchUpload))?;
        if state.user_id != current_user_id {
            return Err(S3Error::new(s3s::S3ErrorCode::AccessDenied));
        }
        Ok(state)
    }
    async fn save_multipart_state(&self, state: &MultipartUploadState) -> S3Result<()> {
        let key = Self::multipart_state_key(&state.upload_id);
        let index_key = Self::multipart_index_key(&state.user_id, &state.bucket, &state.upload_id);

        let s3_mgr = crate::config::get_s3_config_manager();
        let ttl = if let Some(mgr) = s3_mgr {
            let cfg = mgr.get_current_config().await;
            cfg.file_manager_s3.get_multipart_state_ttl_secs()
        } else {
            return Err(S3Error::with_message(
                s3s::S3ErrorCode::InternalError,
                "S3 config manager not initialized: multipart_state_ttl_secs is required"
                    .to_string(),
            ));
        };
        yh_fast_kv_storage_hub::api::helpers::set_json(&key, state, Some(ttl))
            .await
            .map_err(|e| S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string()))?;
        yh_fast_kv_storage_hub::api::helpers::set_json(&index_key, state, Some(ttl))
            .await
            .map_err(|e| S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string()))
    }
    async fn delete_multipart_state(&self, upload_id: &str) -> S3Result<()> {
        let key = Self::multipart_state_key(upload_id);
        if let Ok(Some(state)) =
            yh_fast_kv_storage_hub::api::helpers::get_json::<MultipartUploadState>(&key).await
        {
            let index_key = Self::multipart_index_key(&state.user_id, &state.bucket, upload_id);
            let _ = yh_fast_kv_storage_hub::api::helpers::del(&index_key).await;
        }
        let _ = yh_fast_kv_storage_hub::api::helpers::del(&key).await;
        Ok(())
    }

    fn md5_etag(bytes: &[u8]) -> String {
        format!("{:x}", md5::compute(bytes))
    }

    fn etag_cache_key(
        path: &str,
        size: u64,
        modified: Option<chrono::DateTime<chrono::Utc>>,
    ) -> String {
        let modified_ts = modified.map(|v| v.timestamp()).unwrap_or_default();
        format!("s3:etag:{}:{}:{}", path, size, modified_ts)
    }

    fn etag_matches_header(header_value: &str, actual_etag: &str) -> bool {
        header_value.split(',').map(str::trim).any(|candidate| {
            if candidate == "*" {
                return true;
            }
            candidate.trim_matches('"') == actual_etag
        })
    }

    fn check_get_preconditions(
        if_match: Option<&str>,
        if_none_match: Option<&str>,
        actual_etag: &str,
    ) -> S3Result<()> {
        if let Some(expected) = if_match
            && !Self::etag_matches_header(expected, actual_etag)
        {
            return Err(S3Error::new(s3s::S3ErrorCode::PreconditionFailed));
        }

        if let Some(expected) = if_none_match
            && Self::etag_matches_header(expected, actual_etag)
        {
            return Err(S3Error::new(s3s::S3ErrorCode::NotModified));
        }

        Ok(())
    }

    fn header_value(headers: &HeaderMap, name: header::HeaderName) -> Option<&str> {
        headers.get(name).and_then(|value| value.to_str().ok())
    }

    fn parse_request_range(
        headers: &HeaderMap,
        parsed_range: Option<s3s::dto::Range>,
    ) -> S3Result<Option<s3s::dto::Range>> {
        if parsed_range.is_some() {
            return Ok(parsed_range);
        }

        let Some(raw_range) = Self::header_value(headers, header::RANGE) else {
            return Ok(None);
        };

        s3s::dto::Range::parse(raw_range)
            .map(Some)
            .map_err(|_| S3Error::new(s3s::S3ErrorCode::InvalidRange))
    }

    fn normalize_s3_prefix(prefix: Option<&str>) -> String {
        let normalized = prefix.unwrap_or_default().trim_start_matches('/');
        if normalized.is_empty() {
            "/".to_string()
        } else {
            format!("/{}", normalized)
        }
    }

    fn marker_to_entry_path(marker: &str) -> String {
        format!("/{}", marker.trim_start_matches('/'))
    }

    fn build_listed_objects_page(
        entries: &[yh_filemanager_vfs_storage_hub::vfs::VfsFileInfo],
        max_keys: usize,
        start_after_path: Option<&str>,
        include_common_prefixes: bool,
    ) -> ListedObjectsPage {
        let mut start_idx = 0;
        if let Some(marker) = start_after_path {
            start_idx = match entries.binary_search_by(|entry| entry.path.as_ref().cmp(marker)) {
                Ok(pos) => pos + 1,
                Err(pos) => pos,
            };
        }

        let end_idx = std::cmp::min(start_idx + max_keys, entries.len());
        let page_entries = entries
            .iter()
            .skip(start_idx)
            .take(end_idx.saturating_sub(start_idx));
        let is_truncated = end_idx < entries.len();
        let next_entry_path = if is_truncated {
            entries
                .get(end_idx.saturating_sub(1))
                .map(|entry| entry.path.as_ref())
        } else {
            None
        };

        let mut contents = Vec::new();
        let mut common_prefixes = Vec::new();

        for entry in page_entries {
            if entry.is_dir {
                if include_common_prefixes {
                    common_prefixes.push(CommonPrefix {
                        prefix: Some(format!("{}/", entry.path.trim_start_matches('/'))),
                    });
                }
                continue;
            }

            contents.push(Object {
                key: Some(entry.path.trim_start_matches('/').to_string()),
                last_modified: entry.modified.map(|m| Timestamp::from(SystemTime::from(m))),
                size: Some(entry.size as i64),
                ..Default::default()
            });
        }

        ListedObjectsPage {
            contents,
            common_prefixes,
            is_truncated,
            next_marker: next_entry_path.map(|path| path.trim_start_matches('/').to_string()),
            next_continuation_token: next_entry_path
                .map(|path| urlencoding::encode(path).to_string()),
        }
    }

    async fn load_object_etag(&self, engine: &Arc<dyn VfsStorage>, path: &str) -> S3Result<String> {
        let info = engine
            .stat(path)
            .await
            .map_err(|_| S3Error::new(s3s::S3ErrorCode::NoSuchKey))?;
        let cache_key = Self::etag_cache_key(path, info.size, info.modified);
        if let Ok(Some(etag)) =
            yh_fast_kv_storage_hub::api::helpers::get_json::<String>(&cache_key).await
        {
            return Ok(etag);
        }
        let (data, _) = engine
            .read(path)
            .await
            .map_err(|_| S3Error::new(s3s::S3ErrorCode::NoSuchKey))?;
        let etag = Self::md5_etag(data.as_ref());
        let _ = yh_fast_kv_storage_hub::api::helpers::set_json(&cache_key, &etag, Some(300)).await;
        Ok(etag)
    }

    pub async fn cleanup_expired_multipart_uploads(&self, _seconds: u64) -> usize {

        0
    }
    async fn get_engine(
        &self,
        auth: Option<&s3s::auth::Credentials>,
    ) -> S3Result<(Arc<dyn VfsStorage>, String)> {
        let creds = auth.ok_or_else(|| S3Error::new(s3s::S3ErrorCode::AccessDenied))?;

        let assessment = self
            .sentinel
            .pre_auth_check("unknown", &creds.access_key, "S3_AUTH")
            .await;
        if assessment.recommendation != yh_safeaccess_guard::AuthRecommendation::Allow {
            return Err(S3Error::new(s3s::S3ErrorCode::AccessDenied));
        }
        let credential_lookup = match UserSettingsService::find_s3_credentials_by_access_key(
            &self.db,
            &creds.access_key,
        )
        .await
        {
            Ok(Some(record)) => record,
            _ => {
                self.sentinel
                    .report_auth_result("unknown", &creds.access_key, "S3_AUTH", false)
                    .await;
                return Err(S3Error::new(s3s::S3ErrorCode::AccessDenied));
            }
        };
        let user_id = credential_lookup.user_id;
        let db_secret_key_opt = credential_lookup.secret_key;


        let db_secret_key = match db_secret_key_opt {
            Some(key) => key,
            None => {
                self.sentinel
                    .report_auth_result("unknown", &creds.access_key, "S3_AUTH", false)
                    .await;
                return Err(S3Error::new(s3s::S3ErrorCode::AccessDenied));
            }
        };
        let request_secret_key = creds.secret_key.expose();
        let secret_match =
            subtle::ConstantTimeEq::ct_eq(request_secret_key.as_bytes(), db_secret_key.as_bytes());
        if !bool::from(secret_match) {
            self.sentinel
                .report_auth_result("unknown", &creds.access_key, "S3_AUTH", false)
                .await;
            return Err(S3Error::new(s3s::S3ErrorCode::AccessDenied));
        }
        self.sentinel
            .report_auth_result("unknown", &creds.access_key, "S3_AUTH", true)
            .await;

        let parsed_user_id = yh_user_center::utils::parse_user_id(&user_id)
            .map_err(|e| S3Error::with_message(s3s::S3ErrorCode::InternalError, e))?;
        let role_id = yh_user_center::models::users::Entity::find_by_id(parsed_user_id)
            .select_only()
            .column(yh_user_center::models::users::Column::RoleId)
            .into_tuple::<(i16,)>()
            .one(&*self.db)
            .await
            .map_err(|e| S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string()))?
            .ok_or_else(|| S3Error::new(s3s::S3ErrorCode::AccessDenied))?
            .0;
        let role_id_str = role_id.to_string();
        let journal_logger = Arc::clone(&self.journal_logger);
        let journal_recorder: Arc<dyn yh_filemanager_vfs_storage_hub::vfs::VfsJournalRecorder> =
            journal_logger;
        let engine = self
            .hub
            .create_user_storage(
                Arc::clone(&self.db),
                &user_id,
                &role_id_str,
                Some(journal_recorder),
            )
            .await
            .map_err(|e| S3Error::with_message(s3s::S3ErrorCode::AccessDenied, e.to_string()))?;
        Ok((engine, user_id))
    }
}
#[async_trait::async_trait]
impl S3 for VfsS3Service {
    async fn list_buckets(
        &self,
        _req: s3s::S3Request<ListBucketsInput>,
    ) -> S3Result<s3s::S3Response<ListBucketsOutput>> {
        let bucket = Bucket {
            creation_date: Some(Timestamp::from(SystemTime::now())),
            name: Some(Self::configured_bucket_name()),
            bucket_region: Some("us-east-1".to_string()),
        };
        Ok(s3s::S3Response::new(ListBucketsOutput {
            buckets: Some(vec![bucket]),
            owner: None,
            continuation_token: None,
            prefix: None,
        }))
    }
    async fn head_bucket(
        &self,
        req: s3s::S3Request<HeadBucketInput>,
    ) -> S3Result<s3s::S3Response<HeadBucketOutput>> {
        Self::ensure_bucket_exists(&req.input.bucket)?;
        Ok(s3s::S3Response::new(HeadBucketOutput::default()))
    }
    async fn create_bucket(
        &self,
        _req: s3s::S3Request<CreateBucketInput>,
    ) -> S3Result<s3s::S3Response<CreateBucketOutput>> {
        Err(S3Error::new(s3s::S3ErrorCode::BucketAlreadyExists))
    }
    async fn delete_bucket(
        &self,
        _req: s3s::S3Request<DeleteBucketInput>,
    ) -> S3Result<s3s::S3Response<DeleteBucketOutput>> {
        Err(S3Error::new(s3s::S3ErrorCode::BucketNotEmpty))
    }
    async fn get_bucket_location(
        &self,
        req: s3s::S3Request<GetBucketLocationInput>,
    ) -> S3Result<s3s::S3Response<GetBucketLocationOutput>> {
        Self::ensure_bucket_exists(&req.input.bucket)?;
        Ok(s3s::S3Response::new(GetBucketLocationOutput {
            location_constraint: Some(BucketLocationConstraint::from("us-east-1".to_string())),
        }))
    }
    async fn list_objects(
        &self,
        req: s3s::S3Request<ListObjectsInput>,
    ) -> S3Result<s3s::S3Response<ListObjectsOutput>> {
        let input = req.input;
        Self::ensure_bucket_exists(&input.bucket)?;
        let (engine, _) = self.get_engine(req.credentials.as_ref()).await?;
        let prefix_str = Self::normalize_s3_prefix(input.prefix.as_deref());
        let use_recursive = input.delimiter.is_none();

        let mut entries = if use_recursive {
            engine.list_recursive(&prefix_str).await.map_err(|e| {
                S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string())
            })?
        } else {
            engine.list(&prefix_str).await.map_err(|e| {
                S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string())
            })?
        };
        entries.sort_unstable_by(|a, b| a.path.cmp(&b.path));

        let max_keys = match input.max_keys {
            Some(v) => (v as usize).min(Self::list_objects_page_size()),
            None => Self::list_objects_page_size(),
        };
        let marker_path = input.marker.as_deref().map(Self::marker_to_entry_path);
        let page = Self::build_listed_objects_page(
            &entries,
            max_keys,
            marker_path.as_deref(),
            !use_recursive,
        );

        Ok(s3s::S3Response::new(ListObjectsOutput {
            contents: if page.contents.is_empty() {
                None
            } else {
                Some(page.contents)
            },
            common_prefixes: if page.common_prefixes.is_empty() {
                None
            } else {
                Some(page.common_prefixes)
            },
            delimiter: input.delimiter,
            encoding_type: input.encoding_type,
            is_truncated: Some(page.is_truncated),
            marker: input.marker,
            max_keys: Some(max_keys as i32),
            name: Some(input.bucket),
            next_marker: if page.is_truncated {
                page.next_marker
            } else {
                None
            },
            prefix: input.prefix,
            ..Default::default()
        }))
    }
    async fn list_objects_v2(
        &self,
        req: s3s::S3Request<ListObjectsV2Input>,
    ) -> S3Result<s3s::S3Response<ListObjectsV2Output>> {
        let input = req.input;
        Self::ensure_bucket_exists(&input.bucket)?;
        let (engine, _) = self.get_engine(req.credentials.as_ref()).await?;
        let prefix_str = Self::normalize_s3_prefix(input.prefix.as_deref());
        let use_recursive = input.delimiter.is_none();

        let mut entries = if use_recursive {
            engine.list_recursive(&prefix_str).await.map_err(|e| {
                S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string())
            })?
        } else {
            engine.list(&prefix_str).await.map_err(|e| {
                S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string())
            })?
        };

        entries.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        let max_keys = match input.max_keys {
            Some(v) => (v as usize).min(Self::list_objects_page_size()),
            None => Self::list_objects_page_size(),
        };
        let continuation_path = input.continuation_token.as_deref().and_then(|token| {
            urlencoding::decode(token)
                .ok()
                .map(|decoded| decoded.into_owned())
        });
        let page = Self::build_listed_objects_page(
            &entries,
            max_keys,
            continuation_path.as_deref(),
            !use_recursive,
        );
        let key_count = (page.contents.len() + page.common_prefixes.len()) as i32;
        Ok(s3s::S3Response::new(ListObjectsV2Output {
            contents: if page.contents.is_empty() {
                None
            } else {
                Some(page.contents)
            },
            common_prefixes: if page.common_prefixes.is_empty() {
                None
            } else {
                Some(page.common_prefixes)
            },
            key_count: Some(key_count),
            max_keys: Some(max_keys as i32),
            name: Some(input.bucket),
            prefix: input.prefix,
            delimiter: input.delimiter,
            encoding_type: input.encoding_type,
            is_truncated: Some(page.is_truncated),
            continuation_token: input.continuation_token,
            next_continuation_token: page.next_continuation_token,
            ..Default::default()
        }))
    }
    async fn get_object(
        &self,
        req: s3s::S3Request<GetObjectInput>,
    ) -> S3Result<s3s::S3Response<GetObjectOutput>> {
        let raw_if_match = Self::header_value(&req.headers, header::IF_MATCH).map(str::to_string);
        let raw_if_none_match =
            Self::header_value(&req.headers, header::IF_NONE_MATCH).map(str::to_string);
        let input = req.input;
        Self::ensure_bucket_exists(&input.bucket)?;
        let if_match = raw_if_match.or(input.if_match.clone());
        let if_none_match = raw_if_none_match.or(input.if_none_match.clone());
        let request_range = Self::parse_request_range(&req.headers, input.range)?;
        let (engine, user_id) = self.get_engine(req.credentials.as_ref()).await?;
        let sidecar = self
            .get_object_metadata(&user_id, &input.bucket, &input.key)
            .await?;
        let path = format!("/{}", input.key);
        let meta = engine
            .stat(&path)
            .await
            .map_err(|_| S3Error::new(s3s::S3ErrorCode::NoSuchKey))?;
        let etag = self.load_object_etag(&engine, &path).await?;
        Self::check_get_preconditions(if_match.as_deref(), if_none_match.as_deref(), &etag)?;
        let (stream, content_length, content_range) = if let Some(range) = request_range {
            let checked_range = range.check(meta.size)?;
            let range_len = checked_range.end.saturating_sub(checked_range.start);
            let content_range = format!(
                "bytes {}-{}/{}",
                checked_range.start,
                checked_range.end.saturating_sub(1),
                meta.size
            );
            let (stream, _) = engine
                .read_stream_range(&path, checked_range.clone())
                .await
                .map_err(|_| S3Error::new(s3s::S3ErrorCode::NoSuchKey))?;
            (stream, range_len as i64, Some(content_range))
        } else {
            let (stream, _) = engine
                .read_stream(&path)
                .await
                .map_err(|_| S3Error::new(s3s::S3ErrorCode::NoSuchKey))?;
            (stream, meta.size as i64, None)
        };
        let http_body = http_body_util::StreamBody::new(stream.map(|res| {
            res.map(http_body::Frame::data)
                .map_err(|e| Box::new(e) as s3s::StdError)
        }));
        Ok(s3s::S3Response::new(GetObjectOutput {
            accept_ranges: Some("bytes".to_string()),
            body: Some(StreamingBlob::from(s3s::Body::http_body_unsync(http_body))),
            cache_control: sidecar.cache_control,
            content_length: Some(content_length),
            content_range,
            content_type: Self::parse_content_type(sidecar.content_type),
            last_modified: meta.modified.map(|m| Timestamp::from(SystemTime::from(m))),
            metadata: if sidecar.user_metadata.is_empty() {
                None
            } else {
                Some(sidecar.user_metadata)
            },
            e_tag: Some(etag),
            ..Default::default()
        }))
    }
    async fn put_object(
        &self,
        req: s3s::S3Request<PutObjectInput>,
    ) -> S3Result<s3s::S3Response<PutObjectOutput>> {
        let input = req.input;
        Self::ensure_bucket_exists(&input.bucket)?;
        let (engine, user_id) = self.get_engine(req.credentials.as_ref()).await?;
        let sidecar = ObjectMetadataSidecar {
            content_type: input.content_type.clone().map(|v| v.to_string()),
            cache_control: input.cache_control.clone(),
            user_metadata: input.metadata.clone().unwrap_or_default(),
        };
        let path = format!("/{}", input.key);
        let body = input
            .body
            .ok_or_else(|| S3Error::new(s3s::S3ErrorCode::IncompleteBody))?;
        let md5_ctx = Arc::new(std::sync::Mutex::new(md5::Context::new()));
        let md5_ctx_for_stream = Arc::clone(&md5_ctx);
        let vfs_stream = body.map(move |res| {
            let bytes = res.map_err(|e| VfsError::Internal(e.to_string()))?;
            let mut md5_guard = match md5_ctx_for_stream.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            md5_guard.consume(bytes.as_ref());
            Ok(bytes)
        });
        let _info = engine
            .write_stream(&path, Box::pin(vfs_stream))
            .await
            .map_err(|e| S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string()))?;
        self.set_object_metadata(&user_id, &input.bucket, &input.key, &sidecar)
            .await?;
        let etag = {
            let mut md5_guard = match md5_ctx.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            let finalized_ctx = std::mem::replace(&mut *md5_guard, md5::Context::new());
            format!("{:x}", finalized_ctx.finalize())
        };
        Ok(s3s::S3Response::new(PutObjectOutput {
            e_tag: Some(etag),
            ..Default::default()
        }))
    }
    async fn delete_object(
        &self,
        req: s3s::S3Request<DeleteObjectInput>,
    ) -> S3Result<s3s::S3Response<DeleteObjectOutput>> {
        let input = req.input;
        Self::ensure_bucket_exists(&input.bucket)?;
        let (engine, user_id) = self.get_engine(req.credentials.as_ref()).await?;
        let path = format!("/{}", input.key);
        if let Err(err) = engine.delete(&path).await {
            let still_exists = engine.exists(&path).await.map_err(|exists_err| {
                S3Error::with_message(s3s::S3ErrorCode::InternalError, exists_err.to_string())
            })?;
            if still_exists {
                return Err(S3Error::with_message(
                    s3s::S3ErrorCode::InternalError,
                    err.to_string(),
                ));
            }
            yh_console_log::yhlog(
                "info",
                &format!(
                    "S3 delete treated as success after backend error because object is already absent: path={} err={}",
                    path, err
                ),
            );
        }
        self.delete_object_metadata(&user_id, &input.bucket, &input.key)
            .await;
        Ok(s3s::S3Response::new(DeleteObjectOutput::default()))
    }
    async fn delete_objects(
        &self,
        req: s3s::S3Request<DeleteObjectsInput>,
    ) -> S3Result<s3s::S3Response<DeleteObjectsOutput>> {
        let input = req.input;
        Self::ensure_bucket_exists(&input.bucket)?;
        let (engine, user_id) = self.get_engine(req.credentials.as_ref()).await?;
        let objects = input.delete.objects;
        let paths: Vec<String> = objects.iter().map(|obj| format!("/{}", obj.key)).collect();
        let object_keys: Vec<String> = objects.into_iter().map(|obj| obj.key).collect();
        let batch = engine
            .batch_remove(&paths)
            .await
            .map_err(|e| S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string()))?;
        let mut deleted = Vec::new();
        let mut errors = Vec::new();
        for key in object_keys {
            if batch
                .success
                .iter()
                .any(|path| path.trim_start_matches('/') == key)
            {
                self.delete_object_metadata(&user_id, &input.bucket, &key)
                    .await;
                deleted.push(DeletedObject {
                    key: Some(key),
                    ..Default::default()
                });
                continue;
            }
            let err = batch
                .failed
                .iter()
                .find(|item| item.path.trim_start_matches('/') == key)
                .map(|item| item.error.to_string())
                .unwrap_or_else(|| "Unknown delete failure".to_string());
            errors.push(Error {
                key: Some(key),
                code: Some("InternalError".into()),
                message: Some(err),
                ..Default::default()
            });
        }
        Ok(s3s::S3Response::new(DeleteObjectsOutput {
            deleted: Some(deleted),
            errors: Some(errors),
            ..Default::default()
        }))
    }
    async fn head_object(
        &self,
        req: s3s::S3Request<HeadObjectInput>,
    ) -> S3Result<s3s::S3Response<HeadObjectOutput>> {
        let raw_if_match = Self::header_value(&req.headers, header::IF_MATCH).map(str::to_string);
        let raw_if_none_match =
            Self::header_value(&req.headers, header::IF_NONE_MATCH).map(str::to_string);
        let input = req.input;
        Self::ensure_bucket_exists(&input.bucket)?;
        let if_match = raw_if_match.or(input.if_match.clone());
        let if_none_match = raw_if_none_match.or(input.if_none_match.clone());
        let (engine, user_id) = self.get_engine(req.credentials.as_ref()).await?;
        let sidecar = self
            .get_object_metadata(&user_id, &input.bucket, &input.key)
            .await?;
        let path = format!("/{}", input.key);
        let info = engine
            .stat(&path)
            .await
            .map_err(|_| S3Error::new(s3s::S3ErrorCode::NoSuchKey))?;
        let etag = self.load_object_etag(&engine, &path).await?;
        Self::check_get_preconditions(if_match.as_deref(), if_none_match.as_deref(), &etag)?;
        Ok(s3s::S3Response::new(HeadObjectOutput {
            cache_control: sidecar.cache_control,
            content_length: Some(info.size as i64),
            content_type: Self::parse_content_type(sidecar.content_type),
            last_modified: info.modified.map(|m| Timestamp::from(SystemTime::from(m))),
            metadata: if sidecar.user_metadata.is_empty() {
                None
            } else {
                Some(sidecar.user_metadata)
            },
            e_tag: Some(etag),
            ..Default::default()
        }))
    }
    async fn copy_object(
        &self,
        req: s3s::S3Request<CopyObjectInput>,
    ) -> S3Result<s3s::S3Response<CopyObjectOutput>> {
        let input = req.input;
        Self::ensure_bucket_exists(&input.bucket)?;
        let (engine, user_id) = self.get_engine(req.credentials.as_ref()).await?;
        let source_key = match &input.copy_source {
            s3s::dto::CopySource::Bucket { bucket, key, .. } => {
                Self::ensure_bucket_exists(bucket.as_ref())?;
                key.to_string()
            }
            _ => return Err(S3Error::new(s3s::S3ErrorCode::NotImplemented)),
        };
        let info = engine
            .copy_file(&format!("/{}", source_key), &format!("/{}", input.key))
            .await
            .map_err(|e| S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string()))?;
        let src_meta = self
            .get_object_metadata(&user_id, &input.bucket, &source_key)
            .await?;
        self.set_object_metadata(&user_id, &input.bucket, &input.key, &src_meta)
            .await?;
        let copied_path = format!("/{}", input.key);
        let etag = self.load_object_etag(&engine, &copied_path).await?;
        Ok(s3s::S3Response::new(CopyObjectOutput {
            copy_object_result: Some(CopyObjectResult {
                e_tag: Some(etag),
                last_modified: info
                    .modified
                    .map(|m| Timestamp::from(SystemTime::from(m)))
                    .or_else(|| Some(Timestamp::from(SystemTime::now()))),
                ..Default::default()
            }),
            ..Default::default()
        }))
    }
    async fn create_multipart_upload(
        &self,
        req: s3s::S3Request<CreateMultipartUploadInput>,
    ) -> S3Result<s3s::S3Response<CreateMultipartUploadOutput>> {
        let CreateMultipartUploadInput { bucket, key, .. } = req.input;
        Self::ensure_bucket_exists(&bucket)?;
        let (_, user_id) = self.get_engine(req.credentials.as_ref()).await?;
        let upload_id = uuid::Uuid::now_v7().to_string();
        let state = MultipartUploadState::new(&upload_id, &user_id, &key, &bucket);
        self.save_multipart_state(&state).await?;
        self.journal_logger
            .log_event_simple(
                &*state.upload_id,
                "S3:MULTIPART_START",
                &*state.key,
                None::<Arc<str>>,
                true,
                None::<Arc<str>>,
            )
            .await;
        Ok(s3s::S3Response::new(CreateMultipartUploadOutput {
            upload_id: Some(state.upload_id),
            ..Default::default()
        }))
    }
    async fn upload_part(
        &self,
        req: s3s::S3Request<UploadPartInput>,
    ) -> S3Result<s3s::S3Response<UploadPartOutput>> {
        let input = req.input;
        Self::ensure_bucket_exists(&input.bucket)?;
        if input.part_number <= 0 || input.part_number > 10_000 {
            return Err(S3Error::new(s3s::S3ErrorCode::InvalidArgument));
        }
        let (engine, user_id) = self.get_engine(req.credentials.as_ref()).await?;
        let mut state = self.get_multipart_state(&input.upload_id, &user_id).await?;
        let body = input
            .body
            .ok_or_else(|| S3Error::new(s3s::S3ErrorCode::IncompleteBody))?;
        let temp_path = format!(
            "{}/.multipart/{}/{}",
            LOGICAL_TEMP_PREFIX, input.upload_id, input.part_number
        );


        let md5_ctx = Arc::new(std::sync::Mutex::new(md5::Context::new()));
        let md5_ctx_for_stream = Arc::clone(&md5_ctx);
        let received_data = Arc::new(AtomicBool::new(false));
        let received_data_for_stream = Arc::clone(&received_data);
        let hashed_stream = body.map(move |res| {
            let bytes = res.map_err(|e| VfsError::Internal(e.to_string()))?;
            let mut md5_guard = match md5_ctx_for_stream.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            md5_guard.consume(bytes.as_ref());
            received_data_for_stream.store(true, Ordering::Relaxed);
            Ok(bytes)
        });

        let info = engine
            .write_stream(&temp_path, Box::pin(hashed_stream))
            .await
            .map_err(|e| S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string()))?;
        if !received_data.load(Ordering::Relaxed) {
            return Err(S3Error::with_message(
                s3s::S3ErrorCode::InternalError,
                "No data received for MD5 calculation".to_string(),
            ));
        }
        let final_md5: Vec<u8> = {
            let mut md5_guard = match md5_ctx.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            let finalized_ctx = std::mem::replace(&mut *md5_guard, md5::Context::new());
            finalized_ctx.finalize().to_vec()
        };
        let etag = hex::encode(&final_md5);
        state.parts.insert(
            input.part_number,
            MultipartPartInfo {
                size: info.size,
                md5_raw: final_md5,
                last_modified: SystemTime::now(),
            },
        );
        self.save_multipart_state(&state).await?;
        Ok(s3s::S3Response::new(UploadPartOutput {
            e_tag: Some(etag),
            ..Default::default()
        }))
    }
    async fn complete_multipart_upload(
        &self,
        req: s3s::S3Request<CompleteMultipartUploadInput>,
    ) -> S3Result<s3s::S3Response<CompleteMultipartUploadOutput>> {
        let input = req.input;
        Self::ensure_bucket_exists(&input.bucket)?;
        let (engine, user_id) = self.get_engine(req.credentials.as_ref()).await?;
        let state = self.get_multipart_state(&input.upload_id, &user_id).await?;
        let completed_parts = input
            .multipart_upload
            .as_ref()
            .and_then(|v| v.parts.as_ref())
            .ok_or_else(|| S3Error::new(s3s::S3ErrorCode::InvalidArgument))?;
        if completed_parts.is_empty() {
            return Err(S3Error::new(s3s::S3ErrorCode::InvalidArgument));
        }

        let mut part_numbers = Vec::with_capacity(completed_parts.len());
        let mut last_part_number = 0;
        for part in completed_parts {
            let part_number = part
                .part_number
                .ok_or_else(|| S3Error::new(s3s::S3ErrorCode::InvalidArgument))?;
            if part_number <= last_part_number {
                return Err(S3Error::new(s3s::S3ErrorCode::InvalidPartOrder));
            }
            let part_info = state
                .parts
                .get(&part_number)
                .ok_or_else(|| S3Error::new(s3s::S3ErrorCode::InvalidPart))?;
            if let Some(expected_etag) = part.e_tag.as_deref() {
                let normalized = expected_etag.trim_matches('"');
                let actual = hex::encode(&part_info.md5_raw);
                if normalized != actual {
                    return Err(S3Error::new(s3s::S3ErrorCode::InvalidPart));
                }
            }
            part_numbers.push(part_number);
            last_part_number = part_number;
        }

        let mut etag_context = md5::Context::new();
        for part_num in &part_numbers {
            let p_info = state.parts.get(part_num).ok_or_else(|| {
                S3Error::with_message(
                    s3s::S3ErrorCode::InternalError,
                    format!("Multipart part {} missing state", part_num),
                )
            })?;
            etag_context.consume(&p_info.md5_raw);
        }
        let final_etag = format!("{:x}-{}", etag_context.finalize(), part_numbers.len());
        let engine_for_stream = Arc::clone(&engine);
        let upload_id: Arc<str> = Arc::from(input.upload_id.as_str());

        let vfs_stream = futures::stream::iter(part_numbers)
            .map(move |part_num| {
                let engine = Arc::clone(&engine_for_stream);
                let upload_id = Arc::clone(&upload_id);
                async move {
                    let (stream, _) = engine
                        .read_stream(&format!(
                            "{}/.multipart/{}/{}",
                            LOGICAL_TEMP_PREFIX, upload_id, part_num
                        ))
                        .await?;
                    Ok::<_, VfsError>(stream)
                }
            })
            .then(|f| f)
            .try_flatten();

        engine
            .write_stream(&format!("/{}", state.key), Box::pin(vfs_stream))
            .await
            .map_err(|e| S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string()))?;

        for part_num in state.parts.keys() {
            let _ = engine
                .delete(&format!(
                    "{}/.multipart/{}/{}",
                    LOGICAL_TEMP_PREFIX, input.upload_id, part_num
                ))
                .await;
        }
        let _ = engine
            .delete(&format!(
                "{}/.multipart/{}",
                LOGICAL_TEMP_PREFIX, input.upload_id
            ))
            .await;

        self.delete_multipart_state(&input.upload_id).await?;
        self.journal_logger
            .log_event_simple(
                &*input.upload_id,
                "S3:MULTIPART_COMPLETE",
                &*state.key,
                None::<Arc<str>>,
                true,
                None::<Arc<str>>,
            )
            .await;
        Ok(s3s::S3Response::new(CompleteMultipartUploadOutput {
            bucket: Some(state.bucket),
            key: Some(state.key),
            e_tag: Some(final_etag),
            ..Default::default()
        }))
    }
    async fn abort_multipart_upload(
        &self,
        req: s3s::S3Request<AbortMultipartUploadInput>,
    ) -> S3Result<s3s::S3Response<AbortMultipartUploadOutput>> {
        Self::ensure_bucket_exists(&req.input.bucket)?;
        let (engine, user_id) = self.get_engine(req.credentials.as_ref()).await?;
        if let Ok(state) = self
            .get_multipart_state(&req.input.upload_id, &user_id)
            .await
        {
            for part_num in state.parts.keys() {
                let _ = engine
                    .delete(&format!(
                        "{}/.multipart/{}/{}",
                        LOGICAL_TEMP_PREFIX, req.input.upload_id, part_num
                    ))
                    .await;
            }
            let _ = engine
                .delete(&format!(
                    "{}/.multipart/{}",
                    LOGICAL_TEMP_PREFIX, req.input.upload_id
                ))
                .await;
            self.delete_multipart_state(&req.input.upload_id).await?;
            self.journal_logger
                .log_event_simple(
                    &*req.input.upload_id,
                    "S3:MULTIPART_ABORT",
                    &*state.key,
                    None::<Arc<str>>,
                    true,
                    None::<Arc<str>>,
                )
                .await;
        }
        Ok(s3s::S3Response::new(AbortMultipartUploadOutput::default()))
    }
    async fn list_multipart_uploads(
        &self,
        req: s3s::S3Request<ListMultipartUploadsInput>,
    ) -> S3Result<s3s::S3Response<ListMultipartUploadsOutput>> {
        Self::ensure_bucket_exists(&req.input.bucket)?;
        let (_, user_id) = self.get_engine(req.credentials.as_ref()).await?;
        let keys = yh_fast_kv_storage_hub::api::helpers::scan_keys(&Self::multipart_index_prefix(
            &user_id,
            &req.input.bucket,
        ))
        .await
        .map_err(|e| S3Error::with_message(s3s::S3ErrorCode::InternalError, e.to_string()))?;
        let mut uploads = Vec::new();
        for key in keys {
            if let Ok(Some(state)) =
                yh_fast_kv_storage_hub::api::helpers::get_json::<MultipartUploadState>(&key).await
            {
                uploads.push(MultipartUpload {
                    upload_id: Some(state.upload_id),
                    key: Some(state.key),
                    initiated: Some(Timestamp::from(state.created_at)),
                    storage_class: Some(StorageClass::from("STANDARD".to_string())),
                    ..Default::default()
                });
            }
        }
        Ok(s3s::S3Response::new(ListMultipartUploadsOutput {
            bucket: Some(req.input.bucket),
            uploads: Some(uploads),
            ..Default::default()
        }))
    }
    async fn list_parts(
        &self,
        req: s3s::S3Request<ListPartsInput>,
    ) -> S3Result<s3s::S3Response<ListPartsOutput>> {
        Self::ensure_bucket_exists(&req.input.bucket)?;
        let (_, user_id) = self.get_engine(req.credentials.as_ref()).await?;
        let state = self
            .get_multipart_state(&req.input.upload_id, &user_id)
            .await?;
        let mut parts = Vec::new();
        for (part_num, part_info) in &state.parts {
            parts.push(Part {
                part_number: Some(*part_num),
                e_tag: Some(hex::encode(&part_info.md5_raw)),
                size: Some(part_info.size as i64),
                last_modified: Some(Timestamp::from(part_info.last_modified)),
                ..Default::default()
            });
        }
        Ok(s3s::S3Response::new(ListPartsOutput {
            bucket: Some(req.input.bucket),
            key: Some(req.input.key),
            upload_id: Some(req.input.upload_id),
            parts: Some(parts),
            ..Default::default()
        }))
    }
}
