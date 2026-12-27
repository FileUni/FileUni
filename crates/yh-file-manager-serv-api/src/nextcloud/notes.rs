use super::common::{
    EnsureIndexedFileError, ensure_indexed_file_by_path as ensure_indexed_nextcloud_file_by_path,
};
use super::notes_shared::{
    NextcloudNotesSettings, allowed_note_suffixes, default_notes_settings, detect_note_suffix,
    join_logical_path, load_notes_settings_snapshot, logical_notes_root, note_category_dir,
    note_meta_from_path, sanitize_category_path, sanitize_file_suffix, sanitize_note_title,
    sanitize_notes_path, sanitize_notes_path_segment, store_notes_settings_snapshot,
};
use crate::FileManagerService;
use axum::body::{Body, Bytes, to_bytes};
use axum::extract::{Multipart, Path, Query};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json, Router, routing::get};
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::Path as StdPath;
use std::sync::Arc;
use url::form_urlencoded;
use uuid::Uuid;
use yh_filemanager_vfs_storage_hub::business::entities::file_index;
use yh_filemanager_vfs_storage_hub::business::services::FileIndexService;
use yh_filemanager_vfs_storage_hub::business::services::nextcloud::{
    derive_nextcloud_file_numeric_id, nextcloud_guess_content_type_with_charset,
};
use yh_filemanager_vfs_storage_hub::vfs::{VfsError, VfsStorage};
use yh_user_center::nextcloud::auth::authenticate_basic;

const NOTES_APP_VERSION: &str = "4.9.0";
const NOTES_API_VERSIONS: &str = "1.4";
const MAX_NOTES_BODY_BYTES: usize = 8 * 1024 * 1024;
const MAX_NOTES_ATTACHMENT_BYTES: usize = MAX_NOTES_BODY_BYTES;

type StoredNotesSettings = NextcloudNotesSettings;

#[derive(Debug, Deserialize)]
pub struct NotesListQuery {
    pub category: Option<String>,
    pub exclude: Option<String>,
    #[serde(rename = "pruneBefore")]
    pub prune_before: Option<i64>,
    #[serde(rename = "chunkSize")]
    pub chunk_size: Option<usize>,
    #[serde(rename = "chunkCursor")]
    pub chunk_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct NotesGetQuery {
    pub exclude: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AttachmentQuery {
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct PublicNotesSettings {
    #[serde(rename = "notesPath")]
    notes_path: String,
    #[serde(rename = "fileSuffix")]
    file_suffix: String,
}

#[derive(Debug, Clone)]
struct NoteRecord {
    file: file_index::Model,
    id: u64,
    title: String,
    category: String,
    suffix: String,
    etag: String,
    modified: i64,
    last_update: i64,
    favorite: bool,
    readonly: bool,
}

#[derive(Debug, Serialize)]
struct NoteJsonPayload {
    id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    etag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    readonly: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    modified: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    favorite: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<String>,
}

#[derive(Clone)]
struct NotesContext {
    user_id: String,
    settings: StoredNotesSettings,
    notes_root: String,
    allowed_suffixes: BTreeSet<String>,
    storage: Arc<dyn VfsStorage>,
}

#[derive(Debug, Clone)]
struct ChunkCursor {
    time_start: i64,
    note_last_update: i64,
    note_id: u64,
}

pub fn create_notes_router() -> Router {
    Router::new()
        .route("/notes", get(list_notes).post(create_note))
        .route(
            "/notes/{id}",
            get(get_note).put(update_note).delete(delete_note),
        )
        .route("/settings", get(get_settings).put(set_settings))
        .route(
            "/attachment/{noteid}",
            get(get_attachment).post(upload_attachment),
        )
        .layer(axum::extract::DefaultBodyLimit::max(MAX_NOTES_BODY_BYTES))
}

pub async fn current_notes_path_for_headers(
    db: &DatabaseConnection,
    headers: &HeaderMap,
) -> Option<String> {
    let auth = authenticate_basic(db, headers).await.ok()?;
    load_notes_settings(&auth.user.id.to_string())
        .await
        .ok()
        .map(|settings| settings.notes_path)
}

pub fn notes_capability() -> Value {
    json!({
        "api_version": [NOTES_API_VERSIONS],
        "version": NOTES_APP_VERSION,
    })
}

pub async fn list_notes(
    Extension(service): Extension<Arc<FileManagerService>>,
    headers: HeaderMap,
    Query(query): Query<NotesListQuery>,
) -> Response {
    let auth = match authenticate_basic(service.db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let request_started_at = chrono::Utc::now().timestamp();
    let ctx = match resolve_notes_context(service.as_ref(), &auth).await {
        Ok(ctx) => ctx,
        Err(response) => return response,
    };
    let mut notes = match load_notes_records(&service.db, &ctx).await {
        Ok(notes) => notes,
        Err(response) => return response,
    };
    if let Some(category) = query.category.as_deref() {
        notes.retain(|note| note.category == category);
    }
    notes.sort_by(|left, right| {
        left.last_update
            .cmp(&right.last_update)
            .then_with(|| left.id.cmp(&right.id))
    });

    let excluded = parse_excluded_fields(query.exclude.as_deref());
    let prune_before = query.prune_before.unwrap_or_default();
    let cursor = query
        .chunk_cursor
        .as_deref()
        .and_then(parse_chunk_cursor)
        .filter(|cursor| cursor.time_start > 0);
    let time_start = cursor
        .as_ref()
        .map_or(request_started_at, |cursor| cursor.time_start);

    let mut pending_notes: Vec<&NoteRecord> = notes
        .iter()
        .filter(|note| {
            if prune_before > 0 && note.last_update < prune_before {
                return false;
            }
            if let Some(cursor) = &cursor {
                return note.last_update > cursor.note_last_update
                    || (note.last_update == cursor.note_last_update && note.id > cursor.note_id);
            }
            true
        })
        .collect();
    let pruned_ids: Vec<u64> = notes
        .iter()
        .filter(|note| prune_before > 0 && note.last_update < prune_before)
        .map(|note| note.id)
        .collect();

    let chunk_size = query.chunk_size.unwrap_or_default();
    let emit_chunk = chunk_size > 0 && pending_notes.len() > chunk_size;
    let pending_count = pending_notes.len().saturating_sub(chunk_size.max(1));
    if emit_chunk {
        pending_notes.truncate(chunk_size);
    }

    let mut body_notes = Vec::new();
    for note in &pending_notes {
        body_notes.push(
            match build_note_json(ctx.storage.as_ref(), note, &excluded, false).await {
                Ok(value) => value,
                Err(response) => return response,
            },
        );
    }
    if !emit_chunk {
        for id in pruned_ids {
            body_notes.push(json!({ "id": id }));
        }
    }

    let list_etag = stable_hash_hex(
        serde_json::to_vec(&body_notes)
            .as_deref()
            .unwrap_or_default(),
    );
    if if_none_match_matches(&headers, list_etag.as_str()) {
        return notes_not_modified_response(Some(list_etag.as_str()));
    }

    let chunk_cursor = if emit_chunk {
        pending_notes
            .last()
            .map(|note| ChunkCursor {
                time_start,
                note_last_update: note.last_update,
                note_id: note.id,
            })
            .map(|cursor| cursor.to_string())
    } else {
        None
    };
    notes_json_response(StatusCode::OK, Json(body_notes), |resp| {
        set_etag_header(resp.headers_mut(), list_etag.as_str());
        set_last_modified_header(resp.headers_mut(), time_start);
        if let Some(cursor) = chunk_cursor {
            set_string_header(resp.headers_mut(), "X-Notes-Chunk-Cursor", cursor.as_str());
            set_string_header(
                resp.headers_mut(),
                "X-Notes-Chunk-Pending",
                pending_count.to_string().as_str(),
            );
        }
    })
}

pub async fn get_note(
    Extension(service): Extension<Arc<FileManagerService>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<NotesGetQuery>,
) -> Response {
    let auth = match authenticate_basic(service.db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let note_id = match parse_note_id(id.as_str()) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    let ctx = match resolve_notes_context(service.as_ref(), &auth).await {
        Ok(ctx) => ctx,
        Err(response) => return response,
    };
    let note = match load_note_record_by_id(&service.db, &ctx, note_id).await {
        Ok(Some(note)) => note,
        Ok(None) => return notes_error_response(StatusCode::NOT_FOUND, "NoteDoesNotExist"),
        Err(response) => return response,
    };
    if if_none_match_matches(&headers, note.etag.as_str()) {
        return notes_not_modified_response(Some(note.etag.as_str()));
    }
    let excluded = parse_excluded_fields(query.exclude.as_deref());
    let body = match build_note_json(ctx.storage.as_ref(), &note, &excluded, false).await {
        Ok(value) => value,
        Err(response) => return response,
    };
    notes_json_response(StatusCode::OK, Json(body), |resp| {
        set_etag_header(resp.headers_mut(), note.etag.as_str());
    })
}

pub async fn create_note(
    Extension(service): Extension<Arc<FileManagerService>>,
    req: axum::http::Request<Body>,
) -> Response {
    let (headers, params) = match parse_request_params(req).await {
        Ok(value) => value,
        Err(response) => return response,
    };
    let auth = match authenticate_basic(service.db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let ctx = match resolve_notes_context(service.as_ref(), &auth).await {
        Ok(ctx) => ctx,
        Err(response) => return response,
    };

    let title = sanitize_note_title(string_param(&params, "title").as_deref());
    let category = sanitize_category_path(string_param(&params, "category").as_deref());
    let content = string_param(&params, "content").unwrap_or_default();
    let modified = int_param(&params, "modified");
    let favorite = bool_param(&params, "favorite").unwrap_or(false);
    let target_path = match unique_note_path(
        ctx.storage.as_ref(),
        ctx.notes_root.as_str(),
        category.as_str(),
        title.as_str(),
        ctx.settings.file_suffix.as_str(),
        None,
    )
    .await
    {
        Ok(path) => path,
        Err(response) => return response,
    };
    if let Err(response) = ensure_parent_dir(ctx.storage.as_ref(), target_path.as_str()).await {
        return response;
    }
    if let Err(response) =
        write_note_content(ctx.storage.as_ref(), target_path.as_str(), content.as_str()).await
    {
        return response;
    }
    if favorite
        && let Err(response) =
            set_note_favorite(ctx.storage.as_ref(), target_path.as_str(), true).await
    {
        return response;
    }
    if let Some(modified) = modified
        && let Err(response) =
            update_note_modified(&service.db, &ctx.user_id, target_path.as_str(), modified).await
    {
        return response;
    }
    let note_id = derive_nextcloud_file_numeric_id(&ctx.user_id, target_path.as_str());
    match load_note_record_by_id(&service.db, &ctx, note_id).await {
        Ok(Some(note)) => {
            let body =
                match build_note_json(ctx.storage.as_ref(), &note, &BTreeSet::new(), false).await {
                    Ok(value) => value,
                    Err(response) => return response,
                };
            notes_json_response(StatusCode::OK, Json(body), |resp| {
                set_etag_header(resp.headers_mut(), note.etag.as_str());
            })
        }
        Ok(None) => notes_error_response(StatusCode::INTERNAL_SERVER_ERROR, "NoteCreateFailed"),
        Err(response) => response,
    }
}

pub async fn update_note(
    Extension(service): Extension<Arc<FileManagerService>>,
    Path(id): Path<String>,
    req: axum::http::Request<Body>,
) -> Response {
    let note_id = match parse_note_id(id.as_str()) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    let (headers, params) = match parse_request_params(req).await {
        Ok(value) => value,
        Err(response) => return response,
    };
    let auth = match authenticate_basic(service.db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let ctx = match resolve_notes_context(service.as_ref(), &auth).await {
        Ok(ctx) => ctx,
        Err(response) => return response,
    };
    let current_note = match load_note_record_by_id(&service.db, &ctx, note_id).await {
        Ok(Some(note)) => note,
        Ok(None) => return notes_error_response(StatusCode::NOT_FOUND, "NoteDoesNotExist"),
        Err(response) => return response,
    };
    if if_match_failed(&headers, current_note.etag.as_str()) {
        let body =
            match build_note_json(ctx.storage.as_ref(), &current_note, &BTreeSet::new(), false)
                .await
            {
                Ok(value) => value,
                Err(response) => return response,
            };
        return notes_json_response(StatusCode::PRECONDITION_FAILED, Json(body), |resp| {
            set_etag_header(resp.headers_mut(), current_note.etag.as_str());
        });
    }
    if current_note.readonly {
        return notes_error_response(StatusCode::FORBIDDEN, "NoteNotWritable");
    }

    let title = string_param(&params, "title")
        .map(|value| sanitize_note_title(Some(value.as_str())))
        .unwrap_or_else(|| current_note.title.clone());
    let category = string_param(&params, "category")
        .map(|value| sanitize_category_path(Some(value.as_str())))
        .unwrap_or_else(|| current_note.category.clone());
    let modified = int_param(&params, "modified");
    let favorite = bool_param(&params, "favorite");
    let content = string_param(&params, "content");

    let mut current_path = current_note.file.path.clone();
    if title != current_note.title || category != current_note.category {
        let destination = match unique_note_path(
            ctx.storage.as_ref(),
            ctx.notes_root.as_str(),
            category.as_str(),
            title.as_str(),
            current_note.suffix.as_str(),
            Some(current_note.file.path.as_str()),
        )
        .await
        {
            Ok(path) => path,
            Err(response) => return response,
        };
        if destination != current_note.file.path {
            if let Err(response) =
                ensure_parent_dir(ctx.storage.as_ref(), destination.as_str()).await
            {
                return response;
            }
            if let Err(response) = move_note(
                ctx.storage.as_ref(),
                current_note.file.path.as_str(),
                destination.as_str(),
            )
            .await
            {
                return response;
            }
            current_path = destination;
        }
    }
    if let Some(content) = content
        && let Err(response) = write_note_content(
            ctx.storage.as_ref(),
            current_path.as_str(),
            content.as_str(),
        )
        .await
    {
        return response;
    }
    if let Some(favorite) = favorite
        && favorite != current_note.favorite
        && let Err(response) =
            set_note_favorite(ctx.storage.as_ref(), current_path.as_str(), favorite).await
    {
        return response;
    }
    if let Some(modified) = modified
        && let Err(response) =
            update_note_modified(&service.db, &ctx.user_id, current_path.as_str(), modified).await
    {
        return response;
    }
    match load_note_record_by_id(
        &service.db,
        &ctx,
        derive_nextcloud_file_numeric_id(&ctx.user_id, current_path.as_str()),
    )
    .await
    {
        Ok(Some(note)) => {
            let body =
                match build_note_json(ctx.storage.as_ref(), &note, &BTreeSet::new(), false).await {
                    Ok(value) => value,
                    Err(response) => return response,
                };
            notes_json_response(StatusCode::OK, Json(body), |resp| {
                set_etag_header(resp.headers_mut(), note.etag.as_str());
            })
        }
        Ok(None) => notes_error_response(StatusCode::INTERNAL_SERVER_ERROR, "NoteUpdateFailed"),
        Err(response) => response,
    }
}

pub async fn delete_note(
    Extension(service): Extension<Arc<FileManagerService>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let auth = match authenticate_basic(service.db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let note_id = match parse_note_id(id.as_str()) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    let ctx = match resolve_notes_context(service.as_ref(), &auth).await {
        Ok(ctx) => ctx,
        Err(response) => return response,
    };
    let note = match load_note_record_by_id(&service.db, &ctx, note_id).await {
        Ok(Some(note)) => note,
        Ok(None) => return notes_error_response(StatusCode::NOT_FOUND, "NoteDoesNotExist"),
        Err(response) => return response,
    };
    if note.readonly {
        return notes_error_response(StatusCode::FORBIDDEN, "NoteNotWritable");
    }
    match ctx.storage.move_to_trash(note.file.path.as_str()).await {
        Ok(_) => notes_json_response(StatusCode::OK, Json(json!([])), |_| {}),
        Err(err) => notes_error_from_vfs(err),
    }
}

pub async fn get_settings(
    Extension(service): Extension<Arc<FileManagerService>>,
    headers: HeaderMap,
) -> Response {
    let auth = match authenticate_basic(service.db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let settings = match load_notes_settings(&auth.user.id.to_string()).await {
        Ok(settings) => settings,
        Err(_) => {
            return notes_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "NotesSettingsLoadFailed",
            );
        }
    };
    notes_json_response(StatusCode::OK, Json(public_settings(&settings)), |_| {})
}

pub async fn set_settings(
    Extension(service): Extension<Arc<FileManagerService>>,
    req: axum::http::Request<Body>,
) -> Response {
    let (headers, params) = match parse_request_params(req).await {
        Ok(value) => value,
        Err(response) => return response,
    };
    let auth = match authenticate_basic(service.db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let mut settings = match load_notes_settings(&auth.user.id.to_string()).await {
        Ok(settings) => settings,
        Err(_) => {
            return notes_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "NotesSettingsLoadFailed",
            );
        }
    };
    if let Some(notes_path) = string_param(&params, "notesPath") {
        settings.notes_path = sanitize_notes_path(Some(notes_path.as_str()));
    }
    if let Some(file_suffix) = string_param(&params, "fileSuffix") {
        settings.file_suffix = sanitize_file_suffix(Some(file_suffix.as_str()));
    }
    if store_notes_settings(&auth.user.id.to_string(), &settings)
        .await
        .is_err()
    {
        return notes_error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "NotesSettingsStoreFailed",
        );
    }
    let ctx = match resolve_notes_context(service.as_ref(), &auth).await {
        Ok(ctx) => ctx,
        Err(response) => return response,
    };
    if let Err(response) = ensure_notes_root(ctx.storage.as_ref(), ctx.notes_root.as_str()).await {
        return response;
    }
    notes_json_response(StatusCode::OK, Json(public_settings(&settings)), |_| {})
}

pub async fn get_attachment(
    Extension(service): Extension<Arc<FileManagerService>>,
    headers: HeaderMap,
    Path(noteid): Path<String>,
    Query(query): Query<AttachmentQuery>,
) -> Response {
    let auth = match authenticate_basic(service.db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let note_id = match parse_note_id(noteid.as_str()) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    let attachment_path = sanitize_attachment_path(query.path.as_deref());
    let Some(attachment_path) = attachment_path else {
        return notes_error_response(StatusCode::BAD_REQUEST, "AttachmentPathMissing");
    };
    let ctx = match resolve_notes_context(service.as_ref(), &auth).await {
        Ok(ctx) => ctx,
        Err(response) => return response,
    };
    let note = match load_note_record_by_id(&service.db, &ctx, note_id).await {
        Ok(Some(note)) => note,
        Ok(None) => return notes_error_response(StatusCode::NOT_FOUND, "NoteDoesNotExist"),
        Err(response) => return response,
    };
    let logical_path = attachment_logical_path(&ctx, &note, attachment_path.as_str());
    let file = match ensure_indexed_file_by_path(&service.db, &ctx, logical_path.as_str()).await {
        Ok(Some(file)) => file,
        Ok(None) => return notes_error_response(StatusCode::NOT_FOUND, "AttachmentNotFound"),
        Err(_) => {
            return notes_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "AttachmentLookupFailed",
            );
        }
    };
    let bytes = match read_file_bytes(ctx.storage.as_ref(), &file).await {
        Ok(bytes) => bytes,
        Err(response) => return response,
    };
    let content_type = nextcloud_guess_content_type_with_charset(file.path.as_str());
    let mut response = (
        StatusCode::OK,
        [(header::CONTENT_TYPE, content_type)],
        Body::from(bytes),
    )
        .into_response();
    if let Some(content_disposition) =
        crate::utils::build_content_disposition_value("attachment", file.name.as_str(), "note")
    {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, content_disposition);
    }
    set_string_header(
        response.headers_mut(),
        header::VARY.as_str(),
        "Authorization, Cookie",
    );
    add_notes_api_version_header(response.headers_mut());
    response
}

pub async fn upload_attachment(
    Extension(service): Extension<Arc<FileManagerService>>,
    headers: HeaderMap,
    Path(noteid): Path<String>,
    mut multipart: Multipart,
) -> Response {
    let auth = match authenticate_basic(service.db.as_ref(), &headers).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let note_id = match parse_note_id(noteid.as_str()) {
        Ok(id) => id,
        Err(response) => return *response,
    };
    let ctx = match resolve_notes_context(service.as_ref(), &auth).await {
        Ok(ctx) => ctx,
        Err(response) => return response,
    };
    let note = match load_note_record_by_id(&service.db, &ctx, note_id).await {
        Ok(Some(note)) => note,
        Ok(None) => return notes_error_response(StatusCode::NOT_FOUND, "NoteDoesNotExist"),
        Err(response) => return response,
    };
    let mut uploaded = None;
    while let Ok(Some(field)) = multipart.next_field().await {
        if field.name() != Some("file") {
            continue;
        }
        let original_name = field.file_name().unwrap_or("attachment.bin");
        let extension = sanitized_attachment_extension(original_name);
        let filename = format!("{}{}", Uuid::new_v4().simple(), extension);
        let bytes = match field.bytes().await {
            Ok(bytes) => bytes,
            Err(_) => return notes_error_response(StatusCode::BAD_REQUEST, "AttachmentReadFailed"),
        };
        if bytes.len() > MAX_NOTES_ATTACHMENT_BYTES {
            return notes_error_response(StatusCode::PAYLOAD_TOO_LARGE, "AttachmentTooLarge");
        }
        let path = attachment_logical_path(&ctx, &note, filename.as_str());
        if let Err(response) = write_note_bytes(ctx.storage.as_ref(), path.as_str(), bytes).await {
            return response;
        }
        let written_entry = match ctx.storage.stat(path.as_str()).await {
            Ok(entry) => entry,
            Err(err) => return notes_error_from_vfs(err),
        };
        if FileIndexService::new(Arc::clone(&service.db))
            .upsert_file(&ctx.user_id, path.as_str(), &written_entry)
            .await
            .is_err()
        {
            return notes_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "AttachmentIndexUpdateFailed",
            );
        }
        uploaded = Some(filename);
        break;
    }
    let Some(filename) = uploaded else {
        return notes_error_response(StatusCode::BAD_REQUEST, "AttachmentMissing");
    };
    notes_json_response(
        StatusCode::OK,
        Json(json!({ "filename": filename })),
        |_| {},
    )
}

#[allow(clippy::result_large_err)]
async fn resolve_notes_context(
    service: &FileManagerService,
    auth: &yh_user_center::nextcloud::auth::AuthenticatedUser,
) -> Result<NotesContext, Response> {
    let user_id = auth.user.id.to_string();
    let role_id = auth.user.role_id.to_string();
    let storage = service
        .get_storage_by_id(&user_id, &role_id)
        .await
        .map_err(|_| {
            notes_error_response(StatusCode::INTERNAL_SERVER_ERROR, "StorageUnavailable")
        })?;
    let settings = load_notes_settings(&user_id).await.map_err(|_| {
        notes_error_response(StatusCode::INTERNAL_SERVER_ERROR, "NotesSettingsLoadFailed")
    })?;
    let notes_root = logical_notes_root(settings.notes_path.as_str());
    let allowed_suffixes = allowed_note_suffixes(settings.file_suffix.as_str());
    ensure_notes_root(storage.as_ref(), notes_root.as_str()).await?;
    Ok(NotesContext {
        user_id,
        settings,
        notes_root,
        allowed_suffixes,
        storage,
    })
}

#[allow(clippy::result_large_err)]
async fn ensure_notes_root(storage: &dyn VfsStorage, notes_root: &str) -> Result<(), Response> {
    match storage.exists(notes_root).await {
        Ok(true) => Ok(()),
        Ok(false) => storage
            .create_dir_all(notes_root)
            .await
            .map(|_| ())
            .map_err(notes_error_from_vfs),
        Err(err) => Err(notes_error_from_vfs(err)),
    }
}

#[allow(clippy::result_large_err)]
async fn ensure_parent_dir(storage: &dyn VfsStorage, path: &str) -> Result<(), Response> {
    let parent = StdPath::new(path)
        .parent()
        .and_then(|value| value.to_str())
        .filter(|value| !value.is_empty())
        .unwrap_or("/");
    ensure_notes_root(storage, parent).await
}

#[allow(clippy::result_large_err)]
async fn load_notes_records(
    db: &Arc<DatabaseConnection>,
    ctx: &NotesContext,
) -> Result<Vec<NoteRecord>, Response> {
    let index_service = FileIndexService::new(Arc::clone(db));
    let files = index_service
        .list_files_recursive(&ctx.user_id, &ctx.notes_root)
        .await
        .map_err(|_| {
            notes_error_response(StatusCode::INTERNAL_SERVER_ERROR, "NotesIndexLoadFailed")
        })?;
    let mut notes: Vec<NoteRecord> = files
        .into_iter()
        .filter_map(|file| {
            note_record_from_file(&ctx.user_id, &ctx.notes_root, &ctx.allowed_suffixes, file)
        })
        .collect();
    if !notes.is_empty() {
        return Ok(notes);
    }

    let entries = ctx
        .storage
        .list_recursive(&ctx.notes_root)
        .await
        .map_err(|_| {
            notes_error_response(StatusCode::INTERNAL_SERVER_ERROR, "NotesIndexLoadFailed")
        })?;
    for entry in entries.into_iter().filter(|entry| !entry.is_dir) {
        let Some(suffix) = detect_note_suffix(entry.path.as_ref(), &ctx.allowed_suffixes) else {
            continue;
        };
        let indexed = index_service
            .upsert_file(&ctx.user_id, entry.path.as_ref(), &entry)
            .await
            .map_err(|_| {
                notes_error_response(StatusCode::INTERNAL_SERVER_ERROR, "NotesIndexLoadFailed")
            })?;
        if let Some(note) = note_record_from_file(
            &ctx.user_id,
            &ctx.notes_root,
            &ctx.allowed_suffixes,
            indexed,
        ) && note.suffix == suffix
        {
            notes.push(note);
        }
    }
    Ok(notes)
}

#[allow(clippy::result_large_err)]
async fn load_note_record_by_id(
    db: &Arc<DatabaseConnection>,
    ctx: &NotesContext,
    note_id: u64,
) -> Result<Option<NoteRecord>, Response> {
    let note_id_literal = note_id.to_string();
    let Some(file) = super::common::resolve_note_file_by_nextcloud_id(
        db,
        ctx.storage.as_ref(),
        &ctx.user_id,
        &ctx.notes_root,
        note_id_literal.as_str(),
        &ctx.allowed_suffixes,
    )
    .await
    .map_err(|err| match err {
        EnsureIndexedFileError::Lookup | EnsureIndexedFileError::Upsert => {
            notes_error_response(StatusCode::INTERNAL_SERVER_ERROR, "NotesIndexLoadFailed")
        }
        EnsureIndexedFileError::Storage(vfs_err) => notes_error_from_vfs(vfs_err),
    })?
    else {
        return Ok(None);
    };
    Ok(note_record_from_file(
        &ctx.user_id,
        &ctx.notes_root,
        &ctx.allowed_suffixes,
        file,
    ))
}

async fn load_file_by_path(
    db: &Arc<DatabaseConnection>,
    user_id: &str,
    path: &str,
) -> Result<Option<file_index::Model>, sea_orm::DbErr> {
    file_index::Entity::find()
        .filter(file_index::Column::UserId.eq(user_id))
        .filter(file_index::Column::Path.eq(path))
        .filter(file_index::Column::RowDeletedAt.is_null())
        .filter(file_index::Column::FileTrashedAt.is_null())
        .one(db.as_ref())
        .await
}

#[allow(clippy::result_large_err)]
async fn ensure_indexed_file_by_path(
    db: &Arc<DatabaseConnection>,
    ctx: &NotesContext,
    path: &str,
) -> Result<Option<file_index::Model>, Response> {
    match ensure_indexed_nextcloud_file_by_path(db, ctx.storage.as_ref(), &ctx.user_id, path).await
    {
        Ok(file) => Ok(file),
        Err(EnsureIndexedFileError::Lookup) => Err(notes_error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "AttachmentLookupFailed",
        )),
        Err(EnsureIndexedFileError::Storage(err)) => Err(notes_error_from_vfs(err)),
        Err(EnsureIndexedFileError::Upsert) => Err(notes_error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "AttachmentIndexUpdateFailed",
        )),
    }
}

#[allow(clippy::result_large_err)]
async fn build_note_json(
    storage: &dyn VfsStorage,
    note: &NoteRecord,
    excluded: &BTreeSet<String>,
    skip_content: bool,
) -> Result<Value, Response> {
    let payload = NoteJsonPayload {
        id: note.id,
        etag: (!excluded.contains("etag")).then(|| note.etag.clone()),
        readonly: (!excluded.contains("readonly")).then_some(note.readonly),
        modified: (!excluded.contains("modified")).then_some(note.modified),
        title: (!excluded.contains("title")).then(|| note.title.clone()),
        category: (!excluded.contains("category")).then(|| note.category.clone()),
        favorite: (!excluded.contains("favorite")).then_some(note.favorite),
        content: if skip_content || excluded.contains("content") {
            None
        } else {
            Some(read_note_content(storage, &note.file).await?)
        },
    };
    serde_json::to_value(payload).map_err(|_| {
        notes_error_response(StatusCode::INTERNAL_SERVER_ERROR, "NoteSerializationFailed")
    })
}

#[allow(clippy::result_large_err)]
async fn read_note_content(
    storage: &dyn VfsStorage,
    file: &file_index::Model,
) -> Result<String, Response> {
    let bytes = read_file_bytes(storage, file).await?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[allow(clippy::result_large_err)]
async fn read_file_bytes(
    storage: &dyn VfsStorage,
    file: &file_index::Model,
) -> Result<Vec<u8>, Response> {
    if file.size <= 0 {
        return Ok(Vec::new());
    }
    if file.size as usize > MAX_NOTES_BODY_BYTES {
        return Err(notes_error_response(
            StatusCode::PAYLOAD_TOO_LARGE,
            "NoteContentTooLarge",
        ));
    }
    let end = file.size as u64;
    storage
        .read_range(file.path.as_str(), 0, end)
        .await
        .map(|(bytes, _)| bytes.to_vec())
        .map_err(notes_error_from_vfs)
}

#[allow(clippy::result_large_err)]
async fn write_note_content(
    storage: &dyn VfsStorage,
    path: &str,
    content: &str,
) -> Result<(), Response> {
    write_note_bytes(storage, path, Bytes::from(content.as_bytes().to_vec())).await
}

#[allow(clippy::result_large_err)]
async fn write_note_bytes(
    storage: &dyn VfsStorage,
    path: &str,
    bytes: Bytes,
) -> Result<(), Response> {
    storage
        .write(path, bytes)
        .await
        .map(|_| ())
        .map_err(notes_error_from_vfs)
}

#[allow(clippy::result_large_err)]
async fn move_note(storage: &dyn VfsStorage, src: &str, dst: &str) -> Result<(), Response> {
    storage
        .move_file(src, dst)
        .await
        .map(|_| ())
        .map_err(notes_error_from_vfs)
}

#[allow(clippy::result_large_err)]
async fn set_note_favorite(
    storage: &dyn VfsStorage,
    path: &str,
    favorite: bool,
) -> Result<(), Response> {
    storage
        .set_favorite(path, if favorite { 1 } else { 0 })
        .await
        .map(|_| ())
        .map_err(notes_error_from_vfs)
}

#[allow(clippy::result_large_err)]
async fn update_note_modified(
    db: &Arc<DatabaseConnection>,
    user_id: &str,
    path: &str,
    modified: i64,
) -> Result<(), Response> {
    let Some(existing) = load_file_by_path(db, user_id, path)
        .await
        .map_err(|_| notes_error_response(StatusCode::INTERNAL_SERVER_ERROR, "NoteLookupFailed"))?
    else {
        return Err(notes_error_response(
            StatusCode::NOT_FOUND,
            "NoteDoesNotExist",
        ));
    };
    let Some(modified_dt) = chrono::DateTime::from_timestamp(modified, 0) else {
        return Err(notes_error_response(
            StatusCode::BAD_REQUEST,
            "InvalidModifiedTimestamp",
        ));
    };
    let mut active: file_index::ActiveModel = existing.into();
    active.file_updated_at = Set(Some(modified_dt.into()));
    active.row_updated_at = Set(chrono::Utc::now().into());
    active.update(db.as_ref()).await.map(|_| ()).map_err(|_| {
        notes_error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "NoteModifiedUpdateFailed",
        )
    })
}

#[allow(clippy::result_large_err)]
async fn unique_note_path(
    storage: &dyn VfsStorage,
    notes_root: &str,
    category: &str,
    title: &str,
    suffix: &str,
    current_path: Option<&str>,
) -> Result<String, Response> {
    let base_dir = note_category_dir(notes_root, category);
    let base_name = format!("{}{}", title, suffix);
    let mut candidate = join_logical_path(base_dir.as_str(), base_name.as_str());
    if current_path.is_some_and(|current| current == candidate) {
        return Ok(candidate);
    }
    let mut counter = 2_u32;
    loop {
        match storage.exists(candidate.as_str()).await {
            Ok(false) => return Ok(candidate),
            Ok(true) => {
                let next_name = format!("{} ({}){}", title, counter, suffix);
                candidate = join_logical_path(base_dir.as_str(), next_name.as_str());
                if current_path.is_some_and(|current| current == candidate) {
                    return Ok(candidate);
                }
                counter = counter.saturating_add(1);
            }
            Err(err) => return Err(notes_error_from_vfs(err)),
        }
    }
}

fn note_record_from_file(
    user_id: &str,
    notes_root: &str,
    allowed_suffixes: &BTreeSet<String>,
    file: file_index::Model,
) -> Option<NoteRecord> {
    if file.is_dir {
        return None;
    }
    let meta = note_meta_from_path(user_id, notes_root, file.path.as_str(), allowed_suffixes)?;
    let modified = file
        .file_updated_at
        .as_ref()
        .map(|value| value.timestamp())
        .unwrap_or_else(|| file.row_updated_at.timestamp());
    let last_update = file.row_updated_at.timestamp();
    Some(NoteRecord {
        etag: note_etag_for(&file),
        favorite: file.favorite_color > 0,
        readonly: false,
        file,
        id: meta.note_id,
        title: meta.note_title,
        category: meta.note_category,
        suffix: meta.note_suffix,
        modified,
        last_update,
    })
}

fn note_etag_for(file: &file_index::Model) -> String {
    file.etag
        .as_deref()
        .map(|value| value.trim_matches('"').to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| {
            stable_hash_hex(
                format!(
                    "{}:{}:{}:{}",
                    file.user_id,
                    file.path,
                    file.row_updated_at.timestamp_micros(),
                    file.size
                )
                .as_bytes(),
            )
        })
}

fn parse_excluded_fields(value: Option<&str>) -> BTreeSet<String> {
    value
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn parse_note_id(value: &str) -> Result<u64, Box<Response>> {
    value.parse::<u64>().map_err(|_| {
        Box::new(notes_error_response(
            StatusCode::BAD_REQUEST,
            "InvalidNoteId",
        ))
    })
}

fn parse_chunk_cursor(value: &str) -> Option<ChunkCursor> {
    let mut parts = value.split('-');
    let time_start = parts.next()?.parse().ok()?;
    let note_last_update = parts.next()?.parse().ok()?;
    let note_id = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(ChunkCursor {
        time_start,
        note_last_update,
        note_id,
    })
}

fn parse_request_map_from_query(query: Option<&str>) -> Map<String, Value> {
    let mut out = Map::new();
    for (key, value) in form_urlencoded::parse(query.unwrap_or_default().as_bytes()) {
        out.insert(key.into_owned(), Value::String(value.into_owned()));
    }
    out
}

#[allow(clippy::result_large_err)]
async fn parse_request_params(
    req: axum::http::Request<Body>,
) -> Result<(HeaderMap, Map<String, Value>), Response> {
    let (parts, body) = req.into_parts();
    let mut params = parse_request_map_from_query(parts.uri.query());
    let headers = parts.headers;
    let body_bytes = to_bytes(body, MAX_NOTES_BODY_BYTES)
        .await
        .map_err(|_| notes_error_response(StatusCode::BAD_REQUEST, "RequestBodyTooLarge"))?;
    if body_bytes.is_empty() {
        return Ok((headers, params));
    }
    let trimmed = trim_ascii_start(body_bytes.as_ref());
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let body_map = if content_type.contains("application/json") || trimmed.starts_with(b"{") {
        let Value::Object(map) = serde_json::from_slice::<Value>(&body_bytes)
            .map_err(|_| notes_error_response(StatusCode::BAD_REQUEST, "InvalidJsonBody"))?
        else {
            return Err(notes_error_response(
                StatusCode::BAD_REQUEST,
                "InvalidJsonBody",
            ));
        };
        map
    } else {
        parse_request_map_from_query(std::str::from_utf8(body_bytes.as_ref()).ok())
    };
    for (key, value) in body_map {
        params.insert(key, value);
    }
    Ok((headers, params))
}

fn string_param(params: &Map<String, Value>, key: &str) -> Option<String> {
    params.get(key).and_then(|value| match value {
        Value::String(value) => Some(value.clone()),
        Value::Number(value) => Some(value.to_string()),
        Value::Bool(value) => Some(value.to_string()),
        Value::Null => None,
        _ => None,
    })
}

fn int_param(params: &Map<String, Value>, key: &str) -> Option<i64> {
    params.get(key).and_then(|value| match value {
        Value::Number(value) => value.as_i64(),
        Value::String(value) => value.trim().parse().ok(),
        _ => None,
    })
}

fn bool_param(params: &Map<String, Value>, key: &str) -> Option<bool> {
    params.get(key).and_then(|value| match value {
        Value::Bool(value) => Some(*value),
        Value::String(value) => match value.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" => Some(true),
            "0" | "false" | "no" => Some(false),
            _ => None,
        },
        Value::Number(value) => value.as_i64().map(|value| value != 0),
        _ => None,
    })
}

fn if_none_match_matches(headers: &HeaderMap, etag: &str) -> bool {
    headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| etag_header_contains(value, etag))
}

fn if_match_failed(headers: &HeaderMap, etag: &str) -> bool {
    headers
        .get(header::IF_MATCH)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| !etag_header_contains(value, etag))
}

fn etag_header_contains(header_value: &str, expected: &str) -> bool {
    header_value.split(',').map(str::trim).any(|candidate| {
        let candidate = candidate.trim_start_matches("W/").trim_matches('"');
        candidate == expected || candidate == "*"
    })
}

fn public_settings(settings: &StoredNotesSettings) -> PublicNotesSettings {
    PublicNotesSettings {
        notes_path: settings.notes_path.clone(),
        file_suffix: settings.file_suffix.clone(),
    }
}

async fn load_notes_settings(
    user_id: &str,
) -> Result<StoredNotesSettings, yh_fast_kv_storage_hub::error::CacheError> {
    if let Some(settings) = load_notes_settings_snapshot(user_id).await? {
        return Ok(settings);
    }
    let settings = default_notes_settings();
    let _ = store_notes_settings(user_id, &settings).await;
    Ok(settings)
}

async fn store_notes_settings(
    user_id: &str,
    settings: &StoredNotesSettings,
) -> Result<(), yh_fast_kv_storage_hub::error::CacheError> {
    store_notes_settings_snapshot(user_id, settings).await
}

fn sanitize_attachment_path(value: Option<&str>) -> Option<String> {
    let value = value?.trim();
    if value.is_empty() {
        return None;
    }
    let value = value.replace('\\', "/");
    let mut parts = Vec::new();
    for part in value.split('/') {
        let part = part.trim();
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            let _ = parts.pop();
            continue;
        }
        let sanitized = sanitize_notes_path_segment(part);
        if !sanitized.is_empty() {
            parts.push(sanitized);
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn attachment_logical_path(ctx: &NotesContext, note: &NoteRecord, relative_path: &str) -> String {
    let category_dir = note_category_dir(ctx.notes_root.as_str(), note.category.as_str());
    join_logical_path(category_dir.as_str(), relative_path)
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

fn trim_ascii_start(bytes: &[u8]) -> &[u8] {
    let idx = bytes
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    &bytes[idx..]
}

fn notes_json_response<T, F>(status: StatusCode, body: Json<T>, mutate: F) -> Response
where
    T: serde::Serialize,
    F: FnOnce(&mut Response),
{
    let mut response = (status, body).into_response();
    add_notes_api_version_header(response.headers_mut());
    mutate(&mut response);
    response
}

fn notes_not_modified_response(etag: Option<&str>) -> Response {
    let mut response = StatusCode::NOT_MODIFIED.into_response();
    add_notes_api_version_header(response.headers_mut());
    if let Some(etag) = etag {
        set_etag_header(response.headers_mut(), etag);
    }
    response
}

fn notes_error_response(status: StatusCode, error_type: &str) -> Response {
    notes_json_response(status, Json(json!({ "errorType": error_type })), |_| {})
}

fn notes_error_from_vfs(err: VfsError) -> Response {
    match err {
        VfsError::NotFound(_) => notes_error_response(StatusCode::NOT_FOUND, "NoteDoesNotExist"),
        VfsError::PermissionDenied(_) => {
            notes_error_response(StatusCode::FORBIDDEN, "NoteNotWritable")
        }
        VfsError::QuotaExceeded => {
            notes_error_response(StatusCode::INSUFFICIENT_STORAGE, "InsufficientStorage")
        }
        _ => notes_error_response(StatusCode::INTERNAL_SERVER_ERROR, "NotesInternalError"),
    }
}

fn add_notes_api_version_header(headers: &mut HeaderMap) {
    headers.insert(
        "X-Notes-API-Versions",
        axum::http::HeaderValue::from_static(NOTES_API_VERSIONS),
    );
}

fn set_etag_header(headers: &mut HeaderMap, etag: &str) {
    set_string_header(
        headers,
        header::ETAG.as_str(),
        format!("\"{}\"", etag).as_str(),
    );
}

fn set_last_modified_header(headers: &mut HeaderMap, timestamp: i64) {
    let Some(value) = chrono::DateTime::from_timestamp(timestamp, 0) else {
        return;
    };
    set_string_header(
        headers,
        header::LAST_MODIFIED.as_str(),
        value
            .format("%a, %d %b %Y %H:%M:%S GMT")
            .to_string()
            .as_str(),
    );
}

fn set_string_header(headers: &mut HeaderMap, key: &str, value: &str) {
    let Ok(header_name) = key.parse::<header::HeaderName>() else {
        return;
    };
    let Ok(header_value) = axum::http::HeaderValue::from_str(value) else {
        return;
    };
    headers.insert(header_name, header_value);
}

fn stable_hash_hex(bytes: &[u8]) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    format!("{:016x}", hash)
}

impl std::fmt::Display for ChunkCursor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}-{}-{}",
            self.time_start, self.note_last_update, self.note_id
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_notes_path_prevents_traversal() {
        assert_eq!(sanitize_notes_path(Some("../Notes//Work")), "Notes/Work");
        assert_eq!(sanitize_notes_path(Some("")), "Notes");
    }

    #[test]
    fn sanitize_category_compacts_segments() {
        assert_eq!(
            sanitize_category_path(Some("recipes/../work//today")),
            "work/today"
        );
    }

    #[test]
    fn sanitize_suffix_keeps_custom_extension() {
        assert_eq!(sanitize_file_suffix(Some("md")), ".md");
        assert_eq!(sanitize_file_suffix(Some("...unsafe!!!")), ".unsafe");
    }

    #[test]
    fn parse_chunk_cursor_roundtrip() {
        let cursor = ChunkCursor {
            time_start: 100,
            note_last_update: 200,
            note_id: 300,
        };
        let encoded = cursor.to_string();
        let parsed = parse_chunk_cursor(encoded.as_str()).expect("chunk cursor should parse");
        assert_eq!(parsed.time_start, 100);
        assert_eq!(parsed.note_last_update, 200);
        assert_eq!(parsed.note_id, 300);
    }

    #[test]
    fn note_title_is_derived_from_suffix() {
        assert_eq!(
            crate::nextcloud::notes_shared::note_title_from_path("/Notes/demo.md", ".md"),
            "demo"
        );
    }
}
