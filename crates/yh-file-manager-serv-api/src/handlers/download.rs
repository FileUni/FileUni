use super::common::{
    FilePathQuery, StreamFileQuery, app_error_from_file_operation, get_user_info_from_parts,
    map_file_operation_error_code,
};
use crate::file_download_token_service::verify_file_download_token;
use crate::services::FileManagerService;
use crate::utils::build_content_disposition_value;
use axum::{
    Extension,
    extract::Query,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use futures::StreamExt;
use std::sync::Arc;
use yh_response::{AppError, Resp, error::ErrorCode};

#[utoipa::path(
    get,
    path = "/api/v1/file/compress-download",
    params(StreamFileQuery),
    responses(
        (status = 200, description = "Streaming compressed file"),
        (status = 401, description = "Unauthorized"),
        (status = 429, description = "System busy")
    )
)]
pub async fn compress_download(
    Extension(service): Extension<Arc<FileManagerService>>,
    Query(query): Query<StreamFileQuery>,
) -> Result<Response, AppError> {
    let file_download_token_key = service.get_binary_download_token_key().await.map_err(|e| {
        AppError::new(
            ErrorCode::ConfigValidationFailed,
            e.to_string(),
            "".into(),
            "".into(),
        )
    })?;
    let token_data = match verify_file_download_token(
        &query.file_download_token,
        &file_download_token_key,
    )
    .await
    {
        Ok(data) => data,
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::InvalidToken,
                format!("Invalid token: {}", e),
                "".into(),
                "".into(),
            ));
        }
    };
    let format = query.format.as_deref().map_or("zip", |v| v);
    match service
        .compress_and_download_stream(
            &token_data.user_id,
            &token_data.role_id,
            &token_data.file_path,
            format,
        )
        .await
    {
        Ok((stream, mime_type)) => {
            let mut headers = HeaderMap::new();
            if let Ok(hv) = mime_type.parse() {
                headers.insert(header::CONTENT_TYPE, hv);
            }

            let ext = if format == "7z" { "7z" } else { "zip" };
            let filename = format!(
                "{}.{}",
                token_data
                    .file_path
                    .split('/')
                    .next_back()
                    .map_or("download", |v| v),
                ext
            );
            if let Some(hv) =
                build_content_disposition_value("attachment", filename.as_str(), "download")
            {
                headers.insert(header::CONTENT_DISPOSITION, hv);
            }
            let body = axum::body::Body::from_stream(stream);
            Ok((StatusCode::OK, headers, body).into_response())
        }
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            "".into(),
            "".into(),
        )),
    }
}


#[utoipa::path(
    get,
    path = "/api/v1/file/get-content",
    params(StreamFileQuery),
    responses(
        (status = 200, description = "File content retrieved successfully"),
        (status = 401, description = "Unauthorized", body = String),
        (status = 404, description = "File not found", body = String)
    )
)]
pub async fn get_content(
    Extension(service): Extension<Arc<FileManagerService>>,
    method: axum::http::Method,
    headers: HeaderMap,
    Query(query): Query<StreamFileQuery>,
) -> Result<Response, AppError> {
    get_content_with_download_token(
        service,
        method,
        headers,
        query.file_download_token.as_str(),
        query.inline.is_some_and(|v| v),
    )
    .await
}

pub async fn get_content_with_download_token(
    service: Arc<FileManagerService>,
    method: axum::http::Method,
    headers: HeaderMap,
    token: &str,
    inline: bool,
) -> Result<Response, AppError> {

    let file_download_token_key = service.get_binary_download_token_key().await.map_err(|e| {
        AppError::new(
            ErrorCode::ConfigValidationFailed,
            e.to_string(),
            "".into(),
            "".into(),
        )
    })?;
    let token_data = match verify_file_download_token(token, &file_download_token_key).await {
        Ok(data) => data,
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::InvalidToken,
                format!("Invalid token: {}", e),
                "".into(),
                "".into(),
            ));
        }
    };

    let tail_start = match token.char_indices().nth_back(15) {
        Some((idx, _)) => idx,
        None => 0,
    };
    let token_tail = match token.get(tail_start..) {
        Some(v) => v,
        None => token,
    };
    let etag = format!("W/\"{}\"", token_tail);
    if let Some(if_none_match) = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        && if_none_match == etag
    {
        let mut resp_headers = HeaderMap::new();
        if let Ok(hv) = etag.parse::<axum::http::HeaderValue>() {
            resp_headers.insert(header::ETAG, hv);
        }
        return Ok((StatusCode::NOT_MODIFIED, resp_headers).into_response());
    }

    let storage = service
        .get_storage_by_id(&token_data.user_id, &token_data.role_id)
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::StorageEngineUnavailable,
                e.to_string(),
                "".into(),
                "".into(),
            )
        })?;
    let logical_path = crate::utils::normalize_logical_path(&token_data.file_path);
    let info = storage.stat(&logical_path).await.map_err(
        |e: yh_filemanager_vfs_storage_hub::VfsError| {
            let msg = e.to_string();
            AppError::new(
                map_file_operation_error_code(&msg),
                msg,
                "".into(),
                "".into(),
            )
        },
    )?;
    if info.is_dir {
        return Err(AppError::new(
            ErrorCode::DirectoryOperationNotAllowed,
            "Cannot get content of a directory",
            "".into(),
            "".into(),
        ));
    }

    let mut resp_headers = HeaderMap::new();
    let mime_type = service.guess_mime_type(std::path::Path::new(&logical_path));
    if let Ok(hv) = mime_type.parse::<axum::http::HeaderValue>() {
        resp_headers.insert(header::CONTENT_TYPE, hv);
    }
    resp_headers.insert(
        header::ACCEPT_RANGES,
        axum::http::HeaderValue::from_static("bytes"),
    );
    if let Ok(hv) = etag.parse::<axum::http::HeaderValue>() {
        resp_headers.insert(header::ETAG, hv);
    }
    resp_headers.insert(
        header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("public, max-age=3600"),
    );
    if let Some(mtime) = info.modified
        && let Ok(hv) = mtime.to_rfc2822().parse::<axum::http::HeaderValue>()
    {
        resp_headers.insert(header::LAST_MODIFIED, hv);
    }

    if method == axum::http::Method::HEAD {
        resp_headers.insert(header::CONTENT_LENGTH, info.size.into());
        return Ok((StatusCode::OK, resp_headers).into_response());
    }

    let range_header = headers.get(header::RANGE).and_then(|v| v.to_str().ok());
    if let Some(range_str) = range_header {

        let (start, end) = crate::utils::parse_range_header(range_str, info.size)
            .map_err(|e| {
                AppError::new(
                    ErrorCode::InvalidRangeHeader,
                    e.to_string(),
                    "".into(),
                    "".into(),
                )
            })?
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::InvalidRangeHeader,
                    "Invalid range",
                    "".into(),
                    "".into(),
                )
            })?;
        let content_len = (end + 1).saturating_sub(start);
        resp_headers.insert(header::CONTENT_LENGTH, content_len.into());
        if let Ok(hv) =
            format!("bytes {}-{}/{}", start, end, info.size).parse::<axum::http::HeaderValue>()
        {
            resp_headers.insert(header::CONTENT_RANGE, hv);
        }
        if inline {
            let filename = token_data
                .file_path
                .split('/')
                .next_back()
                .map_or("file.pdf", |v| v);
            if let Some(hv) = build_content_disposition_value("inline", filename, "file.pdf") {
                resp_headers.insert(header::CONTENT_DISPOSITION, hv);
            }
        }
        let (stream, _) = storage
            .read_stream_range(&logical_path, start..(end + 1))
            .await
            .map_err(|e: yh_filemanager_vfs_storage_hub::VfsError| {
                let msg = e.to_string();
                AppError::new(
                    map_file_operation_error_code(&msg),
                    msg,
                    "".into(),
                    "".into(),
                )
            })?;
        let body_stream = stream.map(
            |r: Result<bytes::Bytes, yh_filemanager_vfs_storage_hub::VfsError>| {
                r.map_err(|e| std::io::Error::other(e.to_string()))
            },
        );
        Ok((
            StatusCode::PARTIAL_CONTENT,
            resp_headers,
            axum::body::Body::from_stream(body_stream),
        )
            .into_response())
    } else {

        resp_headers.insert(header::CONTENT_LENGTH, info.size.into());
        if inline {
            let filename = token_data
                .file_path
                .split('/')
                .next_back()
                .map_or("file.pdf", |v| v);
            if let Some(hv) = build_content_disposition_value("inline", filename, "file.pdf") {
                resp_headers.insert(header::CONTENT_DISPOSITION, hv);
            }
        } else {
            let filename = token_data
                .file_path
                .split('/')
                .next_back()
                .map_or("download", |v| v);
            if let Some(hv) = build_content_disposition_value("attachment", filename, "download") {
                resp_headers.insert(header::CONTENT_DISPOSITION, hv);
            }
        }
        let (stream, _) = storage.read_stream(&logical_path).await.map_err(
            |e: yh_filemanager_vfs_storage_hub::VfsError| {
                let msg = e.to_string();
                AppError::new(
                    map_file_operation_error_code(&msg),
                    msg,
                    "".into(),
                    "".into(),
                )
            },
        )?;
        let body_stream = stream.map(
            |r: Result<bytes::Bytes, yh_filemanager_vfs_storage_hub::VfsError>| {
                r.map_err(|e| std::io::Error::other(e.to_string()))
            },
        );
        Ok((
            StatusCode::OK,
            resp_headers,
            axum::body::Body::from_stream(body_stream),
        )
            .into_response())
    }
}


#[utoipa::path(
    get,
    path = "/api/v1/file/get-file-download-token",
    params(FilePathQuery),
    responses(
        (status = 200, description = "Token generated successfully", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 500, description = "Internal server error", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
)]
pub async fn get_file_download_token(
    Extension(service): Extension<Arc<FileManagerService>>,
    parts: axum::http::request::Parts,
    Query(query): Query<FilePathQuery>,
) -> Result<Response, AppError> {

    let context = get_user_info_from_parts(&parts)?;

    let (user_id, role_id) = match &context.user_info {
        Some(ui) => (ui.user_id.to_owned(), ui.role_id.to_string()),
        None => {
            return Err(AppError::new(
                ErrorCode::UserContextMissing,
                "Authentication required",
                context.request_id,
                context.client_ip,
            ));
        }
    };
    let expire_minutes = service.get_file_download_token_expire_minutes().await;
    let token = match service
        .issue_download_token_for_path(&user_id, &role_id, &query.path, expire_minutes)
        .await
    {
        Ok(token) => token,
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::TokenGenerationFailed,
                format!("Failed to generate token: {}", e),
                context.request_id,
                context.client_ip,
            ));
        }
    };
    let response_data = serde_json::json!({
        "token": token
    });
    Ok(Resp::ok_with_data(context.request_id, context.client_ip, response_data).into_response())
}
