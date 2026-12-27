use super::common::{EnsureIndexedFileError, resolve_note_file_by_nextcloud_id};
use super::notes_shared::{
    NextcloudNotesSettings, allowed_note_suffixes, default_notes_settings, detect_note_suffix,
    join_logical_path, load_notes_settings_snapshot, logical_notes_root, note_dir_from_path,
    note_meta_from_path, note_meta_with_suffix, note_suffix_or_default, note_title_from_path,
    sanitize_notes_path_segment,
};
use crate::FileManagerService;
use axum::body::Body;
use axum::extract::{Multipart, Path, Query};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{
    Extension, Json, Router,
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path as StdPath;
use std::sync::Arc;
use uuid::Uuid;
use yh_filemanager_vfs_storage_hub::business::services::FileIndexService;
use yh_filemanager_vfs_storage_hub::business::services::nextcloud::nextcloud_guess_content_type_with_charset;
use yh_filemanager_vfs_storage_hub::vfs::{VfsError, VfsStorage};
use yh_user_center::nextcloud::auth::authenticate_basic;
use yh_user_center::nextcloud::build_public_url;
use yh_user_center::nextcloud::session_store::{KvSessionStore, NextcloudSessionNamespace};

const DIRECT_EDITING_ETAG: &str = "fileuni-direct-editing-v1";
const DIRECT_EDITING_SESSION_TTL_SECS: u64 = 24 * 60 * 60;
const MAX_DIRECT_EDITING_BODY_BYTES: usize = 8 * 1024 * 1024;
const MAX_DIRECT_EDITING_ATTACHMENT_BYTES: usize = MAX_DIRECT_EDITING_BODY_BYTES;
#[derive(Debug, Deserialize)]
pub struct DirectEditingFormatQuery {
    pub format: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DirectEditingOpenRequest {
    pub path: String,
    #[serde(rename = "editorId")]
    pub editor_id: Option<String>,
    #[serde(rename = "fileId")]
    pub file_id: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct DirectEditingCreateRequest {
    pub path: String,
    #[serde(rename = "editorId")]
    pub editor_id: Option<String>,
    #[serde(rename = "creatorId")]
    pub creator_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DirectEditingSaveRequest {
    pub content: String,
    pub title: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DirectEditingAssetQuery {
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DirectEditSession {
    user_id: String,
    role_id: String,
    note_id: u64,
    note_path: String,
    notes_root: String,
}

#[derive(Debug, Clone)]
struct NoteHandle {
    note_id: u64,
    note_path: String,
    note_dir: String,
    note_title: String,
    note_suffix: String,
    notes_root: String,
    notes_path: String,
}

struct DirectEditingRuntime {
    note: NoteHandle,
    storage: Arc<dyn VfsStorage>,
}

struct DirectEditingNotesScope {
    settings: NextcloudNotesSettings,
    notes_root: String,
    allowed_suffixes: BTreeSet<String>,
}

#[derive(Debug, Serialize)]
struct DirectEditingPageState {
    id: u64,
    #[serde(rename = "note_id")]
    legacy_note_id: u64,
    title: String,
    content: String,
    path: String,
    #[serde(rename = "note_path")]
    legacy_note_path: String,
    notes_path: String,
    can_share: bool,
    upload_enabled: bool,
}

#[derive(Debug, Serialize)]
struct DirectEditingSaveResponse {
    ok: bool,
    id: u64,
    title: String,
    path: String,
    note_path: String,
    #[serde(rename = "notePath")]
    legacy_note_path: String,
}

#[derive(Debug, Serialize)]
struct DirectEditingAttachmentResponse {
    ok: bool,
    filename: String,
    path: String,
    kind: &'static str,
    markdown: String,
}

pub fn create_files_direct_editing_router() -> Router {
    Router::new()
        .route("/directEditing/{token}", get(render_direct_editing_page))
        .route(
            "/directEditing/{token}/state",
            get(get_direct_editing_state),
        )
        .route(
            "/directEditing/{token}/content",
            put(save_direct_editing_content),
        )
        .route(
            "/directEditing/{token}/asset",
            get(get_direct_editing_asset),
        )
        .route(
            "/directEditing/{token}/attachment",
            post(upload_direct_editing_attachment),
        )
        .layer(axum::extract::DefaultBodyLimit::max(
            MAX_DIRECT_EDITING_BODY_BYTES,
        ))
}

fn direct_editing_session_store() -> KvSessionStore<DirectEditSession> {
    KvSessionStore::new(
        NextcloudSessionNamespace::DirectEditing,
        DIRECT_EDITING_SESSION_TTL_SECS,
    )
}

pub fn direct_editing_capability(headers: &HeaderMap) -> Value {
    json!({
        "url": build_public_url(headers, "/ocs/v2.php/apps/files/api/v1/directEditing"),
        "etag": DIRECT_EDITING_ETAG,
        "supportsFileId": false,
    })
}

pub async fn get_direct_editing_info(
    Extension(service): Extension<Arc<FileManagerService>>,
    headers: HeaderMap,
    Query(_query): Query<DirectEditingFormatQuery>,
) -> Response {
    if let Err(response) = authenticate_basic(service.db.as_ref(), &headers).await {
        return response;
    }
    let mut response = ocs_success_response(json!({
        "editors": {
            "text": {
                "id": "text",
                "name": "FileUni Rich Notes",
                "mimetypes": ["text/plain", "text/markdown"],
                "optionalMimetypes": ["text/x-markdown"],
                "secure": true
            }
        },
        "creators": {
            "note": {
                "id": "note",
                "editor": "text",
                "name": "Rich note",
                "extension": "txt",
                "mimetype": "text/plain",
                "templates": false
            }
        }
    }));
    set_string_header(
        response.headers_mut(),
        header::ETAG.as_str(),
        DIRECT_EDITING_ETAG,
    );
    response
}

pub async fn open_direct_editing(
    Extension(service): Extension<Arc<FileManagerService>>,
    headers: HeaderMap,
    Query(_query): Query<DirectEditingFormatQuery>,
    Json(request): Json<DirectEditingOpenRequest>,
) -> Response {
    let auth = match authenticate_basic(service.db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    if request.editor_id.as_deref().unwrap_or("text") != "text" {
        return ocs_failure_response(StatusCode::BAD_REQUEST, 400, "Unsupported editorId");
    }
    let user_id = auth.user.id.to_string();
    let role_id = auth.user.role_id.to_string();
    let note = match resolve_direct_editing_target(
        service.as_ref(),
        user_id.as_str(),
        role_id.as_str(),
        request.file_id,
        request.path.as_str(),
    )
    .await
    {
        Ok(Some(note)) => note,
        Ok(None) => return ocs_failure_response(StatusCode::NOT_FOUND, 404, "Text file not found"),
        Err(response) => return response,
    };

    let token = match create_session(direct_edit_session_from_note(
        &note,
        user_id.as_str(),
        role_id.as_str(),
    ))
    .await
    {
        Ok(token) => token,
        Err(_) => {
            return ocs_failure_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                500,
                "Failed to create direct editing session",
            );
        }
    };
    let url = build_public_url(
        &headers,
        format!("/index.php/apps/files/directEditing/{}", token).as_str(),
    );
    ocs_success_response(json!({ "url": url }))
}

#[allow(clippy::result_large_err)]
async fn resolve_direct_editing_target(
    service: &FileManagerService,
    user_id: &str,
    role_id: &str,
    file_id: Option<u64>,
    requested_path: &str,
) -> Result<Option<NoteHandle>, Response> {
    if let Some(file_id) = file_id
        && let Some(note) =
            resolve_note_by_file_id(service, user_id, role_id, file_id, Some(requested_path))
                .await?
    {
        return Ok(Some(note));
    }

    resolve_text_file_by_path(service, user_id, role_id, requested_path).await
}

#[allow(clippy::result_large_err)]
async fn resolve_text_file_by_path(
    service: &FileManagerService,
    user_id: &str,
    role_id: &str,
    requested_path: &str,
) -> Result<Option<NoteHandle>, Response> {
    let path = normalize_direct_editing_path(requested_path)
        .ok_or_else(|| ocs_failure_response(StatusCode::BAD_REQUEST, 400, "path is required"))?;
    let scope = load_notes_scope(user_id).await?;
    let storage = get_storage_by_ids(service, user_id, role_id).await?;
    let info = match storage.stat(path.as_str()).await {
        Ok(info) => info,
        Err(VfsError::NotFound(_)) => return Ok(None),
        Err(err) => return Err(vfs_error_response(err)),
    };
    if info.is_dir || !is_supported_direct_editing_path(path.as_str(), &scope.allowed_suffixes) {
        return Ok(None);
    }
    let indexed = FileIndexService::new(Arc::clone(&service.db))
        .upsert_file(user_id, path.as_str(), &info)
        .await
        .map_err(|_| {
            ocs_failure_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                500,
                "Failed to index file",
            )
        })?;
    let note_dir = note_dir_from_path(indexed.path.as_str(), "/");
    let note_meta = note_meta_with_suffix(
        user_id,
        note_dir.as_str(),
        indexed.path.as_str(),
        note_suffix_or_default(indexed.path.as_str(), scope.settings.file_suffix.as_str()),
    );
    Ok(Some(note_handle_from_meta(
        indexed.path.as_str(),
        note_meta.note_id,
        note_dir.as_str(),
        note_dir.trim_start_matches('/'),
        note_meta,
    )))
}

fn normalize_direct_editing_path(path: &str) -> Option<String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let normalized = trimmed.replace('\\', "/");
    if normalized.starts_with('/') {
        Some(normalized)
    } else {
        Some(format!("/{}", normalized.trim_start_matches('/')))
    }
}

fn is_supported_direct_editing_path(path: &str, allowed_suffixes: &BTreeSet<String>) -> bool {
    detect_note_suffix(path, allowed_suffixes).is_some()
}

pub async fn create_direct_editing(
    Query(_query): Query<DirectEditingFormatQuery>,
    Json(request): Json<DirectEditingCreateRequest>,
) -> Response {
    let editor_id = request.editor_id.unwrap_or_else(|| "text".to_string());
    let creator_id = request.creator_id.unwrap_or_else(|| "note".to_string());
    let message = format!(
        "Direct editing create is not required for Notes in FileUni (path='{}', editor='{}', creator='{}')",
        request.path, editor_id, creator_id
    );
    ocs_failure_response(StatusCode::NOT_IMPLEMENTED, 501, message.as_str())
}

pub async fn render_direct_editing_page(Path(token): Path<String>) -> Response {
    if let Err(response) = require_asset_session(token.as_str()).await {
        return response;
    }
    let html = render_direct_editing_html(&token);
    let mut response = (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        Body::from(html),
    )
        .into_response();
    set_string_header(
        response.headers_mut(),
        header::CACHE_CONTROL.as_str(),
        "no-store, no-cache, must-revalidate",
    );
    response
}

pub async fn get_direct_editing_state(
    Extension(service): Extension<Arc<FileManagerService>>,
    Path(token): Path<String>,
) -> Response {
    let runtime = match load_json_runtime(service.as_ref(), token.as_str()).await {
        Ok(runtime) => runtime,
        Err(response) => return response,
    };
    let content =
        match read_text_file(runtime.storage.as_ref(), runtime.note.note_path.as_str()).await {
            Ok(content) => content,
            Err(response) => return response,
        };
    Json(build_direct_editing_page_state(&runtime.note, content)).into_response()
}

pub async fn save_direct_editing_content(
    Extension(service): Extension<Arc<FileManagerService>>,
    Path(token): Path<String>,
    Json(request): Json<DirectEditingSaveRequest>,
) -> Response {
    if request.content.len() > MAX_DIRECT_EDITING_BODY_BYTES {
        return json_error_response(StatusCode::PAYLOAD_TOO_LARGE, "Content too large");
    }
    let runtime = match load_json_runtime(service.as_ref(), token.as_str()).await {
        Ok(runtime) => runtime,
        Err(response) => return response,
    };
    let note_path = runtime.note.note_path.clone();
    if let Err(err) = runtime
        .storage
        .write(
            note_path.as_str(),
            axum::body::Bytes::from(request.content.into_bytes()),
        )
        .await
    {
        return vfs_error_response(err);
    }

    let note_title = note_title_from_path(note_path.as_str(), runtime.note.note_suffix.as_str());
    Json(build_direct_editing_save_response(
        &runtime.note,
        note_path.as_str(),
        note_title,
    ))
    .into_response()
}

pub async fn get_direct_editing_asset(
    Extension(service): Extension<Arc<FileManagerService>>,
    Path(token): Path<String>,
    Query(query): Query<DirectEditingAssetQuery>,
) -> Response {
    let runtime = match load_asset_runtime(service.as_ref(), token.as_str()).await {
        Ok(runtime) => runtime,
        Err(response) => return response,
    };
    let Some(target_path) = resolve_asset_target(&runtime.note, query.path.as_str()) else {
        return json_error_response(StatusCode::BAD_REQUEST, "Invalid asset path");
    };
    let metadata = match runtime.storage.stat(target_path.as_str()).await {
        Ok(info) => info,
        Err(err) => return vfs_error_response(err),
    };
    if metadata.size as usize > MAX_DIRECT_EDITING_BODY_BYTES {
        return json_error_response(StatusCode::PAYLOAD_TOO_LARGE, "Asset too large");
    }
    let bytes = if metadata.size == 0 {
        Vec::new()
    } else {
        match runtime
            .storage
            .read_range(target_path.as_str(), 0, metadata.size)
            .await
        {
            Ok((bytes, _)) => bytes.to_vec(),
            Err(err) => return vfs_error_response(err),
        }
    };
    let content_type = nextcloud_guess_content_type_with_charset(target_path.as_str());
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, content_type)],
        Body::from(bytes),
    )
        .into_response()
}

pub async fn upload_direct_editing_attachment(
    Extension(service): Extension<Arc<FileManagerService>>,
    Path(token): Path<String>,
    mut multipart: Multipart,
) -> Response {
    let runtime = match load_json_runtime(service.as_ref(), token.as_str()).await {
        Ok(runtime) => runtime,
        Err(response) => return response,
    };

    let mut inserted = None;
    while let Ok(Some(field)) = multipart.next_field().await {
        if field.name() != Some("file") {
            continue;
        }
        let file_name = field.file_name().unwrap_or("attachment.bin").to_string();
        let extension = sanitized_attachment_extension(file_name.as_str());
        let filename = format!("{}{}", Uuid::new_v4().simple(), extension);
        let bytes = match field.bytes().await {
            Ok(bytes) => bytes,
            Err(_) => return json_error_response(StatusCode::BAD_REQUEST, "Failed to read upload"),
        };
        if bytes.len() > MAX_DIRECT_EDITING_ATTACHMENT_BYTES {
            return json_error_response(StatusCode::PAYLOAD_TOO_LARGE, "Attachment too large");
        }
        let logical_path = attachment_storage_path(&runtime.note, filename.as_str());
        if let Err(err) = runtime.storage.write(logical_path.as_str(), bytes).await {
            return vfs_error_response(err);
        }
        inserted = Some(build_attachment_response(
            &runtime.note,
            file_name.as_str(),
            filename,
            extension.as_str(),
        ));
        break;
    }

    let Some(payload) = inserted else {
        return json_error_response(StatusCode::BAD_REQUEST, "No file provided");
    };
    Json(payload).into_response()
}

#[allow(clippy::result_large_err)]
async fn resolve_note_by_file_id(
    service: &FileManagerService,
    user_id: &str,
    role_id: &str,
    file_id: u64,
    _requested_path: Option<&str>,
) -> Result<Option<NoteHandle>, Response> {
    let storage = get_storage_by_ids(service, user_id, role_id).await?;
    let scope = load_notes_scope(user_id).await?;
    let note_id_literal = file_id.to_string();
    let file = match resolve_note_file_by_nextcloud_id(
        &service.db,
        storage.as_ref(),
        user_id,
        scope.notes_root.as_str(),
        note_id_literal.as_str(),
        &scope.allowed_suffixes,
    )
    .await
    {
        Ok(file) => file,
        Err(EnsureIndexedFileError::Lookup | EnsureIndexedFileError::Upsert) => {
            return Err(json_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to list notes",
            ));
        }
        Err(EnsureIndexedFileError::Storage(err)) => return Err(vfs_error_response(err)),
    };
    let Some(file) = file else {
        return Ok(None);
    };
    let Some(note_meta) = note_meta_from_path(
        user_id,
        scope.notes_root.as_str(),
        file.path.as_str(),
        &scope.allowed_suffixes,
    ) else {
        return Ok(None);
    };
    Ok(Some(note_handle_from_meta(
        file.path.as_str(),
        file_id,
        scope.notes_root.as_str(),
        scope.settings.notes_path.as_str(),
        note_meta,
    )))
}

#[allow(clippy::result_large_err)]
async fn load_note_for_session(session: &DirectEditSession) -> Result<NoteHandle, Response> {
    let scope = load_notes_scope(session.user_id.as_str()).await?;
    let note_meta = note_meta_from_path(
        session.user_id.as_str(),
        session.notes_root.as_str(),
        session.note_path.as_str(),
        &scope.allowed_suffixes,
    )
    .ok_or_else(|| json_error_response(StatusCode::NOT_FOUND, "Note not available"))?;
    Ok(note_handle_from_meta(
        session.note_path.as_str(),
        session.note_id,
        session.notes_root.as_str(),
        scope.settings.notes_path.as_str(),
        note_meta,
    ))
}

fn note_handle_from_meta(
    note_path: &str,
    note_id: u64,
    notes_root: &str,
    notes_path: &str,
    note_meta: super::notes_shared::NextcloudNoteMeta,
) -> NoteHandle {
    NoteHandle {
        note_id,
        note_path: note_path.to_string(),
        note_dir: note_meta.note_dir,
        note_title: note_meta.note_title,
        note_suffix: note_meta.note_suffix,
        notes_root: notes_root.to_string(),
        notes_path: notes_path.to_string(),
    }
}

fn direct_edit_session_from_note(
    note: &NoteHandle,
    user_id: &str,
    role_id: &str,
) -> DirectEditSession {
    DirectEditSession {
        user_id: user_id.to_string(),
        role_id: role_id.to_string(),
        note_id: note.note_id,
        note_path: note.note_path.clone(),
        notes_root: note.notes_root.clone(),
    }
}

fn build_direct_editing_page_state(
    note: &NoteHandle,
    content: impl Into<String>,
) -> DirectEditingPageState {
    let path = note.note_path.clone();
    DirectEditingPageState {
        id: note.note_id,
        legacy_note_id: note.note_id,
        title: note.note_title.clone(),
        content: content.into(),
        path: path.clone(),
        legacy_note_path: path,
        notes_path: note.notes_path.clone(),
        can_share: true,
        upload_enabled: true,
    }
}

fn build_direct_editing_save_response(
    note: &NoteHandle,
    path: &str,
    title: impl Into<String>,
) -> DirectEditingSaveResponse {
    let path = path.to_string();
    DirectEditingSaveResponse {
        ok: true,
        id: note.note_id,
        title: title.into(),
        path: path.clone(),
        note_path: path.clone(),
        legacy_note_path: path,
    }
}

#[allow(clippy::result_large_err)]
async fn load_notes_scope(user_id: &str) -> Result<DirectEditingNotesScope, Response> {
    let settings = load_notes_settings(user_id).await.map_err(|_| {
        json_error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to load notes settings",
        )
    })?;
    let notes_root = logical_notes_root(settings.notes_path.as_str());
    let allowed_suffixes = allowed_note_suffixes(settings.file_suffix.as_str());
    Ok(DirectEditingNotesScope {
        settings,
        notes_root,
        allowed_suffixes,
    })
}

#[allow(clippy::result_large_err)]
async fn require_json_session(token: &str) -> Result<DirectEditSession, Response> {
    match get_session(token).await {
        Ok(Some(session)) => Ok(session),
        Ok(None) => Err(json_error_response(
            StatusCode::NOT_FOUND,
            "Direct editing session expired",
        )),
        Err(_) => Err(json_error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Direct editing session unavailable",
        )),
    }
}

#[allow(clippy::result_large_err)]
async fn require_asset_session(token: &str) -> Result<DirectEditSession, Response> {
    match get_session(token).await {
        Ok(Some(session)) => Ok(session),
        Ok(None) => Err(not_found_response("Direct editing session expired")),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR.into_response()),
    }
}

#[allow(clippy::result_large_err)]
async fn load_runtime_from_session(
    service: &FileManagerService,
    session: DirectEditSession,
) -> Result<DirectEditingRuntime, Response> {
    let note = load_note_for_session(&session).await?;
    let storage = get_storage(service, &session).await?;
    Ok(DirectEditingRuntime { note, storage })
}

#[allow(clippy::result_large_err)]
async fn load_json_runtime(
    service: &FileManagerService,
    token: &str,
) -> Result<DirectEditingRuntime, Response> {
    let session = require_json_session(token).await?;
    load_runtime_from_session(service, session).await
}

#[allow(clippy::result_large_err)]
async fn load_asset_runtime(
    service: &FileManagerService,
    token: &str,
) -> Result<DirectEditingRuntime, Response> {
    let session = require_asset_session(token).await?;
    load_runtime_from_session(service, session).await
}

#[allow(clippy::result_large_err)]
async fn get_storage(
    service: &FileManagerService,
    session: &DirectEditSession,
) -> Result<Arc<dyn VfsStorage>, Response> {
    get_storage_by_ids(service, session.user_id.as_str(), session.role_id.as_str()).await
}

#[allow(clippy::result_large_err)]
async fn get_storage_by_ids(
    service: &FileManagerService,
    user_id: &str,
    role_id: &str,
) -> Result<Arc<dyn VfsStorage>, Response> {
    service
        .get_storage_by_id(user_id, role_id)
        .await
        .map_err(|_| json_error_response(StatusCode::INTERNAL_SERVER_ERROR, "Storage unavailable"))
}

#[allow(clippy::result_large_err)]
async fn read_text_file(storage: &dyn VfsStorage, path: &str) -> Result<String, Response> {
    let info = storage.stat(path).await.map_err(vfs_error_response)?;
    if info.size == 0 {
        return Ok(String::new());
    }
    if info.size as usize > MAX_DIRECT_EDITING_BODY_BYTES {
        return Err(json_error_response(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Text file too large",
        ));
    }
    storage
        .read_range(path, 0, info.size)
        .await
        .map(|(bytes, _)| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(vfs_error_response)
}

async fn create_session(
    session: DirectEditSession,
) -> Result<String, yh_fast_kv_storage_hub::error::CacheError> {
    let token = Uuid::new_v4().simple().to_string();
    direct_editing_session_store()
        .put(token.as_str(), &session)
        .await?;
    Ok(token)
}

async fn get_session(
    token: &str,
) -> Result<Option<DirectEditSession>, yh_fast_kv_storage_hub::error::CacheError> {
    direct_editing_session_store().get_and_touch(token).await
}

fn ocs_success_response(data: Value) -> Response {
    Json(json!({
        "ocs": {
            "meta": {
                "status": "ok",
                "statuscode": 100,
                "message": "OK"
            },
            "data": data
        }
    }))
    .into_response()
}

fn ocs_failure_response(status: StatusCode, status_code: u16, message: &str) -> Response {
    (
        status,
        Json(json!({
            "ocs": {
                "meta": {
                    "status": "failure",
                    "statuscode": status_code,
                    "message": message
                },
                "data": {}
            }
        })),
    )
        .into_response()
}

fn json_error_response(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "ok": false, "error": message }))).into_response()
}

fn not_found_response(message: &str) -> Response {
    (
        StatusCode::NOT_FOUND,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        message.to_string(),
    )
        .into_response()
}

async fn load_notes_settings(
    user_id: &str,
) -> Result<NextcloudNotesSettings, yh_fast_kv_storage_hub::error::CacheError> {
    if let Some(settings) = load_notes_settings_snapshot(user_id).await? {
        return Ok(settings);
    }
    Ok(default_notes_settings())
}

fn attachment_storage_path(note: &NoteHandle, filename: &str) -> String {
    join_logical_path(note.note_dir.as_str(), filename)
}

fn build_attachment_response(
    note: &NoteHandle,
    original_name: &str,
    filename: String,
    extension: &str,
) -> DirectEditingAttachmentResponse {
    let path = attachment_storage_path(note, filename.as_str());
    let kind = media_kind_for_extension(extension);
    let markdown = match kind {
        "image" => format!("![{}]({})", original_name, path),
        _ => format!("[{}]({})", original_name, path),
    };
    DirectEditingAttachmentResponse {
        ok: true,
        filename,
        path,
        kind,
        markdown,
    }
}

fn resolve_asset_target(note: &NoteHandle, raw_path: &str) -> Option<String> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('/') {
        let path = sanitize_absolute_path(trimmed)?;
        if path == note.notes_root || path.starts_with(format!("{}/", note.notes_root).as_str()) {
            return Some(path);
        }
        return None;
    }
    let relative = sanitize_relative_path(trimmed)?;
    Some(join_logical_path(note.note_dir.as_str(), relative.as_str()))
}

fn sanitize_absolute_path(value: &str) -> Option<String> {
    let mut parts = Vec::new();
    for part in value.replace('\\', "/").split('/') {
        let part = part.trim();
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            let _ = parts.pop();
            continue;
        }
        let sanitized = sanitize_notes_path_segment(part);
        if sanitized.is_empty() {
            continue;
        }
        parts.push(sanitized);
    }
    if parts.is_empty() {
        None
    } else {
        Some(format!("/{}", parts.join("/")))
    }
}

fn sanitize_relative_path(value: &str) -> Option<String> {
    let mut parts = Vec::new();
    for part in value.replace('\\', "/").split('/') {
        let part = part.trim();
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            let _ = parts.pop();
            continue;
        }
        let sanitized = sanitize_notes_path_segment(part);
        if sanitized.is_empty() {
            continue;
        }
        parts.push(sanitized);
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn sanitized_attachment_extension(original_name: &str) -> String {
    StdPath::new(original_name)
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| {
            value
                .chars()
                .filter(|ch| ch.is_ascii_alphanumeric())
                .collect::<String>()
        })
        .filter(|value| !value.is_empty())
        .map(|value| format!(".{}", value))
        .unwrap_or_default()
}

fn media_kind_for_extension(extension: &str) -> &'static str {
    match extension
        .trim_start_matches('.')
        .to_ascii_lowercase()
        .as_str()
    {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" => "image",
        "mp4" | "webm" | "mov" | "m4v" | "ogg" => "video",
        "mp3" | "wav" | "m4a" | "aac" | "flac" | "oga" => "audio",
        _ => "file",
    }
}

fn vfs_error_response(err: VfsError) -> Response {
    match err {
        VfsError::NotFound(_) => json_error_response(StatusCode::NOT_FOUND, "File not found"),
        VfsError::PermissionDenied(_) => {
            json_error_response(StatusCode::FORBIDDEN, "Permission denied")
        }
        VfsError::QuotaExceeded => {
            json_error_response(StatusCode::INSUFFICIENT_STORAGE, "Insufficient storage")
        }
        _ => json_error_response(StatusCode::INTERNAL_SERVER_ERROR, "Internal error"),
    }
}

fn set_string_header(headers: &mut HeaderMap, key: &str, value: &str) {
    let Ok(name) = key.parse::<header::HeaderName>() else {
        return;
    };
    let Ok(value) = axum::http::HeaderValue::from_str(value) else {
        return;
    };
    headers.insert(name, value);
}

fn render_direct_editing_html(token: &str) -> String {
    DIRECT_EDITING_TEMPLATE.replace("__TOKEN__", token)
}

const DIRECT_EDITING_TEMPLATE: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>FileUni Rich Notes</title>
  <meta http-equiv="Cache-Control" content="no-store, no-cache, must-revalidate" />
  <style>
    body {
      margin: 0;
      min-height: 100vh;
      display: flex;
      align-items: center;
      justify-content: center;
      background: radial-gradient(circle at top, rgba(204, 160, 102, 0.22), transparent 36%), linear-gradient(180deg, #f8f4ec 0%, #efe7db 100%);
      color: #3d2a18;
      font-family: Georgia, "Iowan Old Style", serif;
    }

    .panel {
      width: min(92vw, 560px);
      padding: 28px 30px;
      border-radius: 28px;
      background: rgba(255, 252, 246, 0.9);
      border: 1px solid rgba(115, 82, 48, 0.16);
      box-shadow: 0 24px 72px rgba(53, 33, 18, 0.16);
      backdrop-filter: blur(12px);
    }

    .eyebrow {
      font-size: 12px;
      letter-spacing: 0.22em;
      text-transform: uppercase;
      opacity: 0.56;
      margin-bottom: 10px;
    }

    h1 {
      margin: 0 0 10px;
      font-size: 30px;
      line-height: 1.1;
    }

    p {
      margin: 0;
      font-size: 15px;
      line-height: 1.7;
      opacity: 0.78;
    }
  </style>
</head>
<body>
  <div class="panel">
    <div class="eyebrow">FileUni Direct Editing</div>
    <h1>Opening rich editor...</h1>
    <p>If the editor does not appear automatically, please stay on this screen for a moment while FileUni loads the shared Markdown workspace.</p>
  </div>
  <script>
    if (window.DirectEditingMobileInterface && typeof window.DirectEditingMobileInterface.loaded === 'function') {
      window.DirectEditingMobileInterface.loaded();
    }
    window.location.replace('/#mod=public&page=nextcloud-direct-editing&token=__TOKEN__');
  </script>
</body>
</html>
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absolute_asset_path_stays_inside_notes_root() {
        let note = NoteHandle {
            note_id: 1,
            note_path: "/Notes/demo.txt".to_string(),
            note_dir: "/Notes".to_string(),
            note_title: "demo".to_string(),
            note_suffix: ".txt".to_string(),
            notes_root: "/Notes".to_string(),
            notes_path: "Notes".to_string(),
        };
        assert_eq!(
            resolve_asset_target(&note, "/Notes/image.png"),
            Some("/Notes/image.png".to_string())
        );
        assert_eq!(resolve_asset_target(&note, "/Other/image.png"), None);
    }

    #[test]
    fn relative_asset_path_resolves_against_note_directory() {
        let note = NoteHandle {
            note_id: 1,
            note_path: "/Notes/work/demo.txt".to_string(),
            note_dir: "/Notes/work".to_string(),
            note_title: "demo".to_string(),
            note_suffix: ".txt".to_string(),
            notes_root: "/Notes".to_string(),
            notes_path: "Notes".to_string(),
        };
        assert_eq!(
            resolve_asset_target(&note, "image.png"),
            Some("/Notes/work/image.png".to_string())
        );
    }

    #[test]
    fn note_title_uses_suffix() {
        assert_eq!(note_title_from_path("/Notes/demo.md", ".md"), "demo");
    }

    #[test]
    fn direct_editing_path_supports_custom_note_suffix() {
        let allowed = allowed_note_suffixes(".memo");
        assert!(is_supported_direct_editing_path(
            "/Notes/work/demo.memo",
            &allowed
        ));
        assert!(!is_supported_direct_editing_path(
            "/Notes/work/demo.bin",
            &allowed
        ));
    }

    #[test]
    fn attachment_response_uses_note_directory_path() {
        let note = NoteHandle {
            note_id: 1,
            note_path: "/Notes/work/demo.txt".to_string(),
            note_dir: "/Notes/work".to_string(),
            note_title: "demo".to_string(),
            note_suffix: ".txt".to_string(),
            notes_root: "/Notes".to_string(),
            notes_path: "Notes".to_string(),
        };
        let payload = build_attachment_response(&note, "photo.png", "uuid.png".to_string(), ".png");

        assert_eq!(payload.path, "/Notes/work/uuid.png");
        assert_eq!(payload.kind, "image");
        assert_eq!(payload.markdown, "![photo.png](/Notes/work/uuid.png)");
    }
}
