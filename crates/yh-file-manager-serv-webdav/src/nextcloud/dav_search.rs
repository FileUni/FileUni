use axum::Extension;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, HeaderValue, Method, Request, StatusCode, header};
use axum::response::{IntoResponse, Response};
use sea_orm::DatabaseConnection;
use std::sync::Arc;
use yh_filemanager_vfs_storage_hub::VfsStorage;
use yh_filemanager_vfs_storage_hub::business::entities::file_index;
use yh_filemanager_vfs_storage_hub::business::services::nextcloud::{
    derive_nextcloud_remote_id, nextcloud_guess_content_type, nextcloud_is_image,
    nextcloud_is_video,
};
use yh_filemanager_vfs_storage_hub::business::services::{
    IndexedSearchMediaKind, IndexedSearchQuery, IndexedSearchService,
};
use yh_filemanager_vfs_storage_hub::vfs::hub::get_vfs_storage_hub;
use yh_user_center::nextcloud::auth::authenticate_basic;

use super::xml_escape;

const DAV_ALLOW: &str =
    "OPTIONS, PROPFIND, PROPPATCH, GET, HEAD, PUT, DELETE, MKCOL, COPY, MOVE, LOCK, UNLOCK, SEARCH";

pub async fn handle_dav_probe(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    req: Request<Body>,
) -> Response {
    match *req.method() {
        Method::OPTIONS => dav_options_response(),
        _ if req.method().as_str() == "SEARCH" => handle_search(db, req).await,
        _ => dav_auth_required_response(),
    }
}

pub fn create_router() -> axum::Router {
    axum::Router::new()
        .route("/remote.php/dav", axum::routing::any(handle_dav_probe))
        .route("/remote.php/dav/", axum::routing::any(handle_dav_probe))
        .route(
            "/remote.php/dav/versions",
            axum::routing::any(versioning_not_supported),
        )
        .route(
            "/remote.php/dav/versions/",
            axum::routing::any(versioning_not_supported),
        )
        .route(
            "/remote.php/dav/versions/{*path}",
            axum::routing::any(versioning_not_supported),
        )
}

async fn versioning_not_supported() -> impl IntoResponse {
    (
        StatusCode::NOT_IMPLEMENTED,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        "Nextcloud versions API is disabled on this FileUni instance",
    )
}

async fn handle_search(db: Arc<DatabaseConnection>, req: Request<Body>) -> Response {
    let auth = match authenticate_basic(db.as_ref(), req.headers()).await {
        Ok(auth) => auth,
        Err(response) => return response,
    };
    let body = match to_bytes(req.into_body(), 1024 * 1024).await {
        Ok(body) => String::from_utf8_lossy(&body).into_owned(),
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };
    let storage = match get_storage_for_user(&db, &auth).await {
        Ok(storage) => storage,
        Err(response) => return response,
    };
    let search_service = IndexedSearchService::new(Arc::clone(&db));
    let user_id = auth.user.id.to_string();
    let mut items = if is_favorite_search(body.as_str()) {
        match search_service
            .search_with_storage(
                storage.as_ref(),
                &user_id,
                IndexedSearchQuery {
                    root_path: "/",
                    keyword: None,
                    include_path_keyword: false,
                    include_original_path_keyword: false,
                    favorites_only: true,
                    trashed_only: false,
                    favorite_color: None,
                    nextcloud_file_numeric_id: None,
                    media_kind: None,
                    modified_between: None,
                    sort_by: Some("name"),
                    order: Some("asc"),
                    page: 1,
                    page_size: i64::MAX,
                    heal_if_empty: false,
                },
            )
            .await
        {
            Ok((items, _)) => items,
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        }
    } else if is_gallery_search(body.as_str()) {
        let media_kind = if body.contains("image/%") && !body.contains("video/%") {
            Some(IndexedSearchMediaKind::Image)
        } else if body.contains("video/%") && !body.contains("image/%") {
            Some(IndexedSearchMediaKind::Video)
        } else {
            Some(IndexedSearchMediaKind::Media)
        };
        match search_service
            .search_with_storage(
                storage.as_ref(),
                &user_id,
                IndexedSearchQuery {
                    root_path: "/",
                    keyword: None,
                    include_path_keyword: false,
                    include_original_path_keyword: false,
                    favorites_only: false,
                    trashed_only: false,
                    favorite_color: None,
                    nextcloud_file_numeric_id: None,
                    media_kind,
                    modified_between: extract_timestamp_bounds(body.as_str()),
                    sort_by: Some("modified"),
                    order: Some("desc"),
                    page: 1,
                    page_size: i64::MAX,
                    heal_if_empty: true,
                },
            )
            .await
        {
            Ok((items, _)) => items,
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        }
    } else if is_file_id_search(body.as_str()) {
        let Some(file_id_literal) = extract_literal(body.as_str()) else {
            return StatusCode::BAD_REQUEST.into_response();
        };
        let Ok(target_id) = file_id_literal.parse::<u64>() else {
            return StatusCode::BAD_REQUEST.into_response();
        };
        match search_service
            .search_with_storage(
                storage.as_ref(),
                &user_id,
                IndexedSearchQuery {
                    root_path: "/",
                    keyword: None,
                    include_path_keyword: false,
                    include_original_path_keyword: false,
                    favorites_only: false,
                    trashed_only: false,
                    favorite_color: None,
                    nextcloud_file_numeric_id: Some(target_id),
                    media_kind: None,
                    modified_between: None,
                    sort_by: Some("path"),
                    order: Some("asc"),
                    page: 1,
                    page_size: i64::MAX,
                    heal_if_empty: true,
                },
            )
            .await
        {
            Ok((items, _)) => items,
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        }
    } else if body.contains("d:displayname") {
        let query = extract_best_effort_search_query(body.as_str());
        match search_service
            .search_with_storage(
                storage.as_ref(),
                &user_id,
                IndexedSearchQuery {
                    root_path: "/",
                    keyword: Some(query.as_str()),
                    include_path_keyword: false,
                    include_original_path_keyword: false,
                    favorites_only: false,
                    trashed_only: false,
                    favorite_color: None,
                    nextcloud_file_numeric_id: None,
                    media_kind: None,
                    modified_between: None,
                    sort_by: Some("name"),
                    order: Some("asc"),
                    page: 1,
                    page_size: i64::MAX,
                    heal_if_empty: true,
                },
            )
            .await
        {
            Ok((items, _)) => items,
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        }
    } else {
        let query = extract_best_effort_search_query(body.as_str());
        if query.is_empty() {
            Vec::new()
        } else {
            match search_service
                .search_with_storage(
                    storage.as_ref(),
                    &user_id,
                    IndexedSearchQuery {
                        root_path: "/",
                        keyword: Some(query.as_str()),
                        include_path_keyword: true,
                        include_original_path_keyword: false,
                        favorites_only: false,
                        trashed_only: false,
                        favorite_color: None,
                        nextcloud_file_numeric_id: None,
                        media_kind: None,
                        modified_between: None,
                        sort_by: Some("path"),
                        order: Some("asc"),
                        page: 1,
                        page_size: i64::MAX,
                        heal_if_empty: true,
                    },
                )
                .await
            {
                Ok((items, _)) => items,
                Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
            }
        }
    };
    items = filter_index_consistent_items(&items);
    if is_gallery_search(body.as_str()) {
        items = dedupe_gallery_items(items);
    }
    let multistatus = render_search_multistatus(&auth.user.username, &items);
    (
        StatusCode::MULTI_STATUS,
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        multistatus,
    )
        .into_response()
}

#[allow(clippy::result_large_err)]
async fn get_storage_for_user(
    db: &Arc<DatabaseConnection>,
    auth: &yh_user_center::nextcloud::auth::AuthenticatedUser,
) -> Result<Arc<dyn VfsStorage>, Response> {
    let Some(hub) = get_vfs_storage_hub().cloned() else {
        return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
    };
    let user_id = auth.user.id.to_string();
    let role_id = auth.user.role_id.to_string();
    hub.create_user_storage(Arc::clone(db), &user_id, &role_id, None)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn filter_index_consistent_items(items: &[file_index::Model]) -> Vec<file_index::Model> {
    use std::collections::HashSet;

    let all_paths: HashSet<&str> = items.iter().map(|item| item.path.as_str()).collect();
    let dir_paths: HashSet<&str> = items
        .iter()
        .filter(|item| item.is_dir)
        .map(|item| item.path.as_str())
        .collect();
    items
        .iter()
        .filter(|item| {
            if item.path == "/" {
                return true;
            }
            let mut parent = std::path::Path::new(item.path.as_str())
                .parent()
                .map(|value| value.to_string_lossy().to_string())
                .unwrap_or_else(|| "/".to_string());
            while parent != "/" {
                if dir_paths.contains(parent.as_str()) {
                    return true;
                }
                if !all_paths.contains(parent.as_str()) {
                    return true;
                }
                parent = std::path::Path::new(parent.as_str())
                    .parent()
                    .map(|value| value.to_string_lossy().to_string())
                    .unwrap_or_else(|| "/".to_string());
            }
            true
        })
        .cloned()
        .collect()
}

fn dedupe_gallery_items(items: Vec<file_index::Model>) -> Vec<file_index::Model> {
    use std::collections::HashSet;

    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let key = format!("{}|{}", item.name, item.size.max(0));
        if seen.insert(key) {
            out.push(item);
        }
    }
    out
}

fn is_favorite_search(xml: &str) -> bool {
    xml.contains("<oc:favorite>")
        && (xml.contains("<d:eq>") || xml.contains("<d:literal>yes</d:literal>"))
}

fn is_gallery_search(xml: &str) -> bool {
    xml.contains("image/%") || xml.contains("video/%")
}

fn is_file_id_search(xml: &str) -> bool {
    xml.contains("<oc:fileid") && xml.contains("<d:eq>")
}

fn extract_timestamp_bounds(xml: &str) -> Option<(i64, i64)> {
    let mut values = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<d:literal>") {
        let after_start = &rest[start + "<d:literal>".len()..];
        let Some(end) = after_start.find("</d:literal>") else {
            break;
        };
        let value = &after_start[..end];
        if let Ok(timestamp) = value.parse::<i64>() {
            values.push(timestamp);
        }
        rest = &after_start[end + "</d:literal>".len()..];
    }
    if values.len() >= 2 {
        let first = values[0];
        let second = values[1];
        Some((first.min(second), first.max(second)))
    } else {
        None
    }
}

fn is_image_item(path: &str) -> bool {
    nextcloud_is_image(path)
}

fn is_video_item(path: &str) -> bool {
    nextcloud_is_video(path)
}

fn dav_options_response() -> Response {
    let mut headers = HeaderMap::new();
    headers.insert("DAV", HeaderValue::from_static("1, 2"));
    headers.insert("MS-Author-Via", HeaderValue::from_static("DAV"));
    headers.insert("Allow", HeaderValue::from_static(DAV_ALLOW));
    (StatusCode::NO_CONTENT, headers).into_response()
}

fn dav_auth_required_response() -> Response {
    let mut headers = HeaderMap::new();
    headers.insert("DAV", HeaderValue::from_static("1, 2"));
    headers.insert("MS-Author-Via", HeaderValue::from_static("DAV"));
    headers.insert("Allow", HeaderValue::from_static(DAV_ALLOW));
    headers.insert(
        header::WWW_AUTHENTICATE,
        HeaderValue::from_static("Basic realm=\"Nextcloud Compatibility\""),
    );
    (
        StatusCode::UNAUTHORIZED,
        headers,
        "Nextcloud WebDAV authentication required",
    )
        .into_response()
}

fn extract_literal(xml: &str) -> Option<String> {
    let start = xml.find("<d:literal>")? + "<d:literal>".len();
    let end = xml[start..].find("</d:literal>")? + start;
    Some(xml[start..end].to_string())
}

fn extract_all_literals(xml: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<d:literal>") {
        let after_start = &rest[start + "<d:literal>".len()..];
        let Some(end) = after_start.find("</d:literal>") else {
            break;
        };
        let value = after_start[..end].trim();
        if !value.is_empty() {
            values.push(value.to_string());
        }
        rest = &after_start[end + "</d:literal>".len()..];
    }
    values
}

fn extract_best_effort_search_query(xml: &str) -> String {
    extract_all_literals(xml)
        .into_iter()
        .find(|value| {
            !value.eq_ignore_ascii_case("true")
                && !value.eq_ignore_ascii_case("false")
                && value.parse::<i64>().is_err()
        })
        .map(|value| value.trim_matches('%').trim_matches('*').to_string())
        .unwrap_or_default()
}

fn render_search_multistatus(username: &str, items: &[file_index::Model]) -> String {
    let mut responses = String::new();
    for item in items {
        let href = render_href(username, item.path.as_str());
        let xml = format!(
            "<d:response><d:href>{}</d:href><d:propstat><d:prop><d:displayname>{}</d:displayname><d:creationdate>{}</d:creationdate><d:getcontenttype>{}</d:getcontenttype><d:resourcetype>{}</d:resourcetype><d:getcontentlength>{}</d:getcontentlength><d:getlastmodified>{}</d:getlastmodified><d:getetag>{}</d:getetag><oc:fileid>{}</oc:fileid><oc:id>{}</oc:id><oc:size>{}</oc:size><oc:favorite>{}</oc:favorite><oc:permissions>{}</oc:permissions><nc:has-preview>{}</nc:has-preview><nc:is-encrypted>0</nc:is-encrypted></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>",
            xml_escape(&href),
            xml_escape(&item.name),
            xml_escape(&item.row_created_at.to_rfc3339()),
            xml_escape(if item.is_dir {
                "httpd/unix-directory"
            } else {
                guess_content_type(&item.path)
            }),
            if item.is_dir { "<d:collection/>" } else { "" },
            if item.is_dir { 0 } else { item.size.max(0) },
            xml_escape(&http_date_value(
                item.file_updated_at
                    .as_ref()
                    .unwrap_or(&item.row_updated_at)
            )),
            xml_escape(&etag_for(item)),
            yh_filemanager_vfs_storage_hub::business::services::nextcloud::derive_nextcloud_file_numeric_id(&item.user_id, &item.path),
            xml_escape(&remote_id_for(item)),
            item.size.max(0),
            if item.favorite_color > 0 { 1 } else { 0 },
            permissions_for(item),
            if is_image_item(item.path.as_str()) || is_video_item(item.path.as_str()) { 1 } else { 0 },
        );
        responses.push_str(&xml);
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\" ?><d:multistatus xmlns:d=\"DAV:\" xmlns:oc=\"http://owncloud.org/ns\" xmlns:nc=\"http://nextcloud.org/ns\">{}</d:multistatus>",
        responses,
    )
}

fn render_href(username: &str, path: &str) -> String {
    if path == "/" {
        format!("/remote.php/dav/files/{}/", username)
    } else {
        format!("/remote.php/dav/files/{}{}", username, path)
    }
}

fn remote_id_for(item: &file_index::Model) -> String {
    derive_nextcloud_remote_id(&item.user_id, &item.path)
}

fn permissions_for(item: &file_index::Model) -> &'static str {
    if item.is_dir { "RGDNVCK" } else { "RGDNVW" }
}

fn etag_for(item: &file_index::Model) -> String {
    if let Some(etag) = &item.etag {
        etag.trim_matches('"').to_string()
    } else {
        format!("{}-{}", item.row_updated_at.timestamp(), item.size.max(0))
    }
}

fn guess_content_type(path: &str) -> &str {
    nextcloud_guess_content_type(path)
}

fn http_date_value(value: &sea_orm::prelude::DateTimeWithTimeZone) -> String {
    value.format("%a, %d %b %Y %H:%M:%S GMT").to_string()
}
