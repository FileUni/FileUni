use super::alias::dav_options_response;
use super::xml_escape;
use axum::body::{Body, to_bytes};
use axum::extract::Path;
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Router, routing::any};
use chrono::Utc;
use futures_util::StreamExt;
use sea_orm::DatabaseConnection;
use serde::{Deserialize, Serialize};
use std::path::{Path as StdPath, PathBuf};
use std::sync::Arc;
use tokio::fs;
use tokio::io::AsyncWriteExt;
use yh_console_log::yhlog;
use yh_filemanager_vfs_storage_hub::business::services::nextcloud::derive_nextcloud_remote_id;
use yh_filemanager_vfs_storage_hub::vfs::hub::get_vfs_storage_hub;
use yh_user_center::nextcloud::auth::{AuthenticatedUser, authenticate_basic};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct UploadSessionMeta {
    username: String,
    user_id: String,
    role_id: String,
    destination_path: String,
    created_at: i64,
}

#[derive(Debug, Clone)]
struct UploadSessionPaths {
    dir: PathBuf,
    meta: PathBuf,
}

impl UploadSessionPaths {
    fn new(user: &str, upload_id: &str) -> Self {
        let dir = upload_base_dir()
            .join(sanitize_segment(user))
            .join(sanitize_segment(upload_id));
        let meta = dir.join(".meta.json");
        Self { dir, meta }
    }

    fn chunk_path(&self, part: &str) -> PathBuf {
        self.dir.join(part)
    }
}

pub fn create_router() -> Router {
    Router::new()
        .route(
            "/remote.php/dav/uploads/{user}/{upload_id}",
            any(handle_upload_session_root),
        )
        .route(
            "/remote.php/dav/uploads/{user}/{upload_id}/",
            any(handle_upload_session_root),
        )
        .route(
            "/remote.php/dav/uploads/{user}/{upload_id}/{part}",
            any(handle_upload_session_part),
        )
}

async fn handle_upload_session_root(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Path((user, upload_id)): Path<(String, String)>,
    method: Method,
    headers: HeaderMap,
) -> Response {
    if method == Method::OPTIONS {
        return upload_options_response();
    }
    let auth = match require_upload_user(db.as_ref(), &headers, user.as_str()).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    match method.as_str() {
        "MKCOL" => {
            create_upload_session(
                &auth.user.username,
                &auth.user.id.to_string(),
                &auth.user.role_id.to_string(),
                &upload_id,
                &headers,
            )
            .await
        }
        "PROPFIND" => propfind_upload_session(&auth.user.username, &upload_id, &headers).await,
        "DELETE" => delete_upload_session(&auth.user.username, &upload_id).await,
        _ => StatusCode::METHOD_NOT_ALLOWED.into_response(),
    }
}

async fn handle_upload_session_part(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Path((user, upload_id, part)): Path<(String, String, String)>,
    method: Method,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if method == Method::OPTIONS {
        return upload_options_response();
    }
    let auth = match require_upload_user(db.as_ref(), &headers, user.as_str()).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    match method {
        Method::PUT => put_upload_chunk(&auth.user.username, &upload_id, &part, body).await,
        _ if method.as_str() == "MOVE" && part == ".file" => {
            complete_upload(
                &db,
                &auth.user.username,
                &auth.user.id.to_string(),
                &auth.user.role_id.to_string(),
                &upload_id,
                &headers,
            )
            .await
        }
        _ => StatusCode::METHOD_NOT_ALLOWED.into_response(),
    }
}

fn upload_base_dir() -> PathBuf {
    std::env::temp_dir().join("fileuni-nextcloud-dav-uploads")
}

fn sanitize_segment(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
        .collect::<String>()
}

fn parse_destination_path(headers: &HeaderMap, username: &str) -> Option<String> {
    let value = headers.get("Destination")?.to_str().ok()?;
    let path = if value.starts_with("http://") || value.starts_with("https://") {
        url::Url::parse(value).ok()?.path().to_string()
    } else {
        value.to_string()
    };
    let prefix = format!("/remote.php/dav/files/{}/", username);
    let suffix = path.strip_prefix(prefix.as_str())?;
    Some(format!("/{}", suffix.trim_start_matches('/')))
}

fn parse_chunk_number(part: &str) -> Option<u32> {
    if part.chars().all(|ch| ch.is_ascii_digit()) {
        let number = part.parse::<u32>().ok()?;
        if (1..=10000).contains(&number) {
            return Some(number);
        }
    }
    None
}

async fn create_upload_session(
    username: &str,
    user_id: &str,
    role_id: &str,
    upload_id: &str,
    headers: &HeaderMap,
) -> Response {
    let Some(destination_path) = parse_destination_path(headers, username) else {
        return (StatusCode::BAD_REQUEST, "Destination header is required").into_response();
    };
    let paths = UploadSessionPaths::new(username, upload_id);
    let meta = UploadSessionMeta {
        username: username.to_string(),
        user_id: user_id.to_string(),
        role_id: role_id.to_string(),
        destination_path,
        created_at: Utc::now().timestamp(),
    };
    if let Err(err) = create_upload_session_files(&paths, &meta).await {
        yhlog(
            "error",
            &format!(
                "Nextcloud upload failed to create session: username={} user_id={} role_id={} upload_id={} error={}",
                username, user_id, role_id, upload_id, err
            ),
        );
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    StatusCode::CREATED.into_response()
}

async fn propfind_upload_session(username: &str, upload_id: &str, headers: &HeaderMap) -> Response {
    let paths = UploadSessionPaths::new(username, upload_id);
    if !upload_session_exists(&paths).await {
        return StatusCode::NOT_FOUND.into_response();
    }
    let depth = headers
        .get("Depth")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("1");
    let mut entries = Vec::new();
    if depth != "0" {
        let mut read_dir = match fs::read_dir(&paths.dir).await {
            Ok(read_dir) => read_dir,
            Err(err) => {
                yhlog(
                    "error",
                    &format!(
                        "Nextcloud upload failed to read session directory: username={} upload_id={} dir={} error={}",
                        username,
                        upload_id,
                        paths.dir.display(),
                        err
                    ),
                );
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
        };
        while let Ok(Some(entry)) = read_dir.next_entry().await {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let Ok(meta) = entry.metadata().await else {
                continue;
            };
            entries.push((name, meta.len(), meta.modified().ok()));
        }
        entries.sort_by(|left, right| left.0.cmp(&right.0));
    }
    let base_href = format!("/remote.php/dav/uploads/{}/{}", username, upload_id);
    let root_last_modified = Utc::now().to_rfc2822();
    let mut responses = format!(
        "<d:response><d:href>{}</d:href><d:propstat><d:prop><d:displayname>{}</d:displayname><d:resourcetype><d:collection/></d:resourcetype><d:getlastmodified>{}</d:getlastmodified></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>",
        xml_escape(base_href.as_str()),
        xml_escape(upload_id),
        root_last_modified,
    );
    for (name, size, modified) in entries {
        let modified = modified
            .map(|value| chrono::DateTime::<Utc>::from(value).to_rfc2822())
            .unwrap_or_else(|| Utc::now().to_rfc2822());
        responses.push_str(&format!(
            "<d:response><d:href>{}/{}</d:href><d:propstat><d:prop><d:displayname>{}</d:displayname><d:resourcetype></d:resourcetype><d:getcontentlength>{}</d:getcontentlength><d:getlastmodified>{}</d:getlastmodified></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>",
            xml_escape(base_href.as_str()),
            xml_escape(name.as_str()),
            xml_escape(name.as_str()),
            size,
            modified,
        ));
    }
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><d:multistatus xmlns:d=\"DAV:\">{}</d:multistatus>",
        responses
    );
    (
        StatusCode::MULTI_STATUS,
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        body,
    )
        .into_response()
}

async fn delete_upload_session(username: &str, upload_id: &str) -> Response {
    match delete_upload_session_files(&UploadSessionPaths::new(username, upload_id)).await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            StatusCode::NOT_FOUND.into_response()
        }
        Err(err) => {
            yhlog(
                "error",
                &format!(
                    "Nextcloud upload failed to delete session: username={} upload_id={} error={}",
                    username, upload_id, err
                ),
            );
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn put_upload_chunk(username: &str, upload_id: &str, part: &str, body: Body) -> Response {
    if parse_chunk_number(part).is_none() {
        return (
            StatusCode::BAD_REQUEST,
            "Chunk name must be a number between 1 and 10000",
        )
            .into_response();
    }
    let paths = UploadSessionPaths::new(username, upload_id);
    if !upload_session_exists(&paths).await {
        return StatusCode::NOT_FOUND.into_response();
    }
    let bytes = match to_bytes(body, usize::MAX).await {
        Ok(bytes) => bytes,
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };
    if let Err(err) = fs::write(paths.chunk_path(part), bytes).await {
        yhlog(
            "error",
            &format!(
                "Nextcloud upload failed to persist chunk: username={} upload_id={} chunk={} error={}",
                username, upload_id, part, err
            ),
        );
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    StatusCode::CREATED.into_response()
}

async fn complete_upload(
    db: &Arc<DatabaseConnection>,
    username: &str,
    user_id: &str,
    role_id: &str,
    upload_id: &str,
    headers: &HeaderMap,
) -> Response {
    let paths = UploadSessionPaths::new(username, upload_id);
    let Some(meta) = read_upload_session_meta(&paths).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let destination_path =
        parse_destination_path(headers, username).unwrap_or(meta.destination_path.clone());
    let Some(hub) = get_vfs_storage_hub().cloned() else {
        yhlog(
            "error",
            &format!(
                "Nextcloud upload failed because VFS hub is unavailable: username={} user_id={} role_id={} upload_id={}",
                username, user_id, role_id, upload_id
            ),
        );
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let storage = match hub
        .create_user_storage(Arc::clone(db), user_id, role_id, None)
        .await
    {
        Ok(storage) => storage,
        Err(err) => {
            yhlog(
                "error",
                &format!(
                    "Nextcloud upload failed to create storage: username={} user_id={} role_id={} upload_id={} error={}",
                    username, user_id, role_id, upload_id, err
                ),
            );
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    let chunks = match list_upload_chunks(&paths).await {
        Ok(chunks) => chunks,
        Err(response) => return response,
    };
    if chunks.is_empty() {
        return (StatusCode::BAD_REQUEST, "No chunks uploaded").into_response();
    }

    if let Some(parent) = StdPath::new(&destination_path)
        .parent()
        .and_then(|value| value.to_str())
        && parent != "/"
        && let Err(err) = storage.create_dir_all(parent).await
    {
        yhlog(
            "error",
            &format!(
                "Nextcloud upload failed to create parent directory: username={} user_id={} upload_id={} destination_path={} parent={} error={}",
                username, user_id, upload_id, destination_path, parent, err
            ),
        );
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    if storage.exists(&destination_path).await.unwrap_or(false) {
        let _ = storage.delete(&destination_path).await;
    }

    let (temp_path, _temp_guard) = match storage.create_temp_file_for_upload().await {
        Ok(tuple) => tuple,
        Err(err) => {
            yhlog(
                "error",
                &format!(
                    "Nextcloud upload failed to create temp file: username={} user_id={} upload_id={} destination_path={} error={}",
                    username, user_id, upload_id, destination_path, err
                ),
            );
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    let mut staged = match fs::OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&temp_path)
        .await
    {
        Ok(file) => file,
        Err(err) => {
            yhlog(
                "error",
                &format!(
                    "Nextcloud upload failed to open temp file: username={} user_id={} upload_id={} temp_path={} error={}",
                    username,
                    user_id,
                    upload_id,
                    temp_path.display(),
                    err
                ),
            );
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    for (_number, chunk_path) in &chunks {
        let bytes = match fs::read(chunk_path).await {
            Ok(bytes) => bytes,
            Err(err) => {
                yhlog(
                    "error",
                    &format!(
                        "Nextcloud upload failed to read chunk: username={} user_id={} upload_id={} chunk_path={} error={}",
                        username,
                        user_id,
                        upload_id,
                        chunk_path.display(),
                        err
                    ),
                );
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
        };
        if let Err(err) = staged.write_all(&bytes).await {
            yhlog(
                "error",
                &format!(
                    "Nextcloud upload failed to append chunk to temp file: username={} user_id={} upload_id={} temp_path={} error={}",
                    username,
                    user_id,
                    upload_id,
                    temp_path.display(),
                    err
                ),
            );
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    }
    if let Err(err) = staged.flush().await {
        yhlog(
            "error",
            &format!(
                "Nextcloud upload failed to flush temp file: username={} user_id={} upload_id={} temp_path={} error={}",
                username,
                user_id,
                upload_id,
                temp_path.display(),
                err
            ),
        );
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    drop(staged);
    let staged_reader = match fs::File::open(&temp_path).await {
        Ok(file) => file,
        Err(err) => {
            yhlog(
                "error",
                &format!(
                    "Nextcloud upload failed to reopen temp file: username={} user_id={} upload_id={} temp_path={} error={}",
                    username,
                    user_id,
                    upload_id,
                    temp_path.display(),
                    err
                ),
            );
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    let upload_stream = tokio_util::io::ReaderStream::new(staged_reader)
        .map(|res| {
            res.map_err(|_| {
                yh_filemanager_vfs_storage_hub::VfsError::Internal(
                    "nextcloud staged upload read failed".to_string(),
                )
            })
        })
        .boxed();
    if let Err(err) = storage
        .write_stream(&destination_path, Box::pin(upload_stream))
        .await
    {
        yhlog(
            "error",
            &format!(
                "Nextcloud upload failed to write destination stream: username={} user_id={} upload_id={} destination_path={} error={}",
                username, user_id, upload_id, destination_path, err
            ),
        );
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    if let Some(value) = headers
        .get("X-OC-Mtime")
        .and_then(|value| value.to_str().ok())
        && let Ok(mtime) = value.parse::<u64>()
    {
        let _ = storage
            .set_times(&destination_path, None, Some(mtime))
            .await;
    }

    let info = match storage.stat(&destination_path).await {
        Ok(info) => info,
        Err(err) => {
            yhlog(
                "error",
                &format!(
                    "Nextcloud upload failed to stat destination: username={} user_id={} upload_id={} destination_path={} error={}",
                    username, user_id, upload_id, destination_path, err
                ),
            );
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    let _ = delete_upload_session_files(&paths).await;

    let mut response = StatusCode::CREATED.into_response();
    let headers_out = response.headers_mut();
    headers_out.insert(
        "OC-FileId",
        axum::http::HeaderValue::from_str(
            derive_nextcloud_remote_id(user_id, destination_path.as_str()).as_str(),
        )
        .unwrap_or_else(|_| axum::http::HeaderValue::from_static("")),
    );
    headers_out.insert(
        "X-NC-OwnerId",
        axum::http::HeaderValue::from_str(username)
            .unwrap_or_else(|_| axum::http::HeaderValue::from_static("")),
    );
    headers_out.insert(
        "X-NC-Permissions",
        axum::http::HeaderValue::from_static(if info.is_dir { "RGDNVCK" } else { "RGDNVW" }),
    );
    if headers.get("X-OC-Mtime").is_some() {
        headers_out.insert(
            "X-OC-MTime",
            axum::http::HeaderValue::from_static("accepted"),
        );
    }
    response
}

async fn create_upload_session_files(
    paths: &UploadSessionPaths,
    meta: &UploadSessionMeta,
) -> Result<(), std::io::Error> {
    fs::create_dir_all(&paths.dir).await?;
    let serialized = serde_json::to_vec(meta).map_err(std::io::Error::other)?;
    fs::write(&paths.meta, serialized).await
}

async fn read_upload_session_meta(paths: &UploadSessionPaths) -> Option<UploadSessionMeta> {
    let bytes = fs::read(&paths.meta).await.ok()?;
    serde_json::from_slice(&bytes).ok()
}

async fn upload_session_exists(paths: &UploadSessionPaths) -> bool {
    fs::try_exists(&paths.dir).await.unwrap_or(false)
}

async fn delete_upload_session_files(paths: &UploadSessionPaths) -> Result<(), std::io::Error> {
    fs::remove_dir_all(&paths.dir).await
}

#[allow(clippy::result_large_err)]
async fn list_upload_chunks(paths: &UploadSessionPaths) -> Result<Vec<(u32, PathBuf)>, Response> {
    let mut chunks = Vec::new();
    let mut read_dir = fs::read_dir(&paths.dir).await.map_err(|err| {
        yhlog(
            "error",
            &format!(
                "Nextcloud upload failed to list chunks: dir={} error={}",
                paths.dir.display(),
                err
            ),
        );
        StatusCode::INTERNAL_SERVER_ERROR.into_response()
    })?;
    while let Ok(Some(entry)) = read_dir.next_entry().await {
        let name = entry.file_name().to_string_lossy().to_string();
        if let Some(number) = parse_chunk_number(&name) {
            chunks.push((number, entry.path()));
        }
    }
    chunks.sort_by_key(|(number, _)| *number);
    Ok(chunks)
}

fn upload_options_response() -> Response {
    dav_options_response("1, 2", "OPTIONS, PROPFIND, PUT, DELETE, MKCOL, MOVE")
}

#[allow(clippy::result_large_err)]
async fn require_upload_user(
    db: &DatabaseConnection,
    headers: &HeaderMap,
    expected_username: &str,
) -> Result<AuthenticatedUser, Response> {
    let auth = authenticate_basic(db, headers).await?;
    if auth.user.username != expected_username {
        return Err(StatusCode::FORBIDDEN.into_response());
    }
    Ok(auth)
}
