use super::common::{ArchiveExtractQuery, ArchiveListQuery};
use crate::services::FileManagerService;
use crate::utils::build_content_disposition_value;
use axum::{
    Extension,
    extract::Query,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use std::sync::Arc;
use yh_api_middlewares::request_context::RequestContext;
use yh_filemanager_vfs_storage_hub::utils::compression::{
    extract_archive_file, list_archive_contents,
};
use yh_response::{AppError, Resp, error::ErrorCode};

#[utoipa::path(
    get,
    path = "/api/v1/file/archive/list",
    params(ArchiveListQuery),
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn list_archive(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Query(query): Query<ArchiveListQuery>,
) -> Result<Response, AppError> {
    let storage = match service.get_storage_for_user(&context).await {
        Ok(s) => s,
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::FileOperationFailed,
                e.to_string(),
                context.request_id,
                context.client_ip,
            ));
        }
    };
    let path = crate::utils::normalize_logical_path(&query.path);
    match list_archive_contents(&*storage, &path, query.password.as_deref()).await {
        Ok(entries) => {
            let data = serde_json::to_value(entries).unwrap_or(serde_json::Value::Null);
            Ok((Resp::ok(context.request_id, context.client_ip, data)).into_response())
        }
        Err(e) => {
            let msg = e.to_string();
            let code = if msg.contains("Archive browsing is disabled") {
                ErrorCode::ArchiveBrowsingDisabled
            } else {
                ErrorCode::FileOperationFailed
            };
            Err(AppError::new(
                code,
                msg,
                context.request_id,
                context.client_ip,
            ))
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/file/extract-archive-file",
    params(ArchiveExtractQuery),
    responses(
        (status = 200, description = "File stream")
    ),
    tag = "FileManager: Archive"
)]
pub async fn download_archive_item(
    Query(query): Query<ArchiveExtractQuery>,
    Extension(service): Extension<Arc<FileManagerService>>,
    req: axum::http::Request<axum::body::Body>,
) -> Result<Response, AppError> {
    yh_console_log::yhlog(
        "info",
        &format!("Extracting file from archive: {}", query.archive_path),
    );
    let context_opt = req.extensions().get::<RequestContext>();
    let (req_id, client_ip) = match context_opt {
        Some(ctx) => (ctx.request_id.to_owned(), ctx.client_ip.to_owned()),
        None => ("".into(), "".into()),
    };

    let storage = if let Some(token) = &query.file_download_token {
        let key = service.get_binary_download_token_key().await.map_err(|e| {
            AppError::new(
                ErrorCode::ConfigValidationFailed,
                e.to_string(),
                req_id.to_owned(),
                client_ip.to_owned(),
            )
        })?;
        let token_data =
            match crate::file_download_token_service::verify_file_download_token(token, &key).await
            {
                Ok(d) => d,
                Err(e) => {
                    yh_console_log::yhlog(
                        "error",
                        &format!("Archive extract token verification failed: {}", e),
                    );
                    return Err(AppError::new(
                        ErrorCode::InvalidToken,
                        format!("Invalid token: {}", e),
                        req_id,
                        client_ip,
                    ));
                }
            };

        let req_path = crate::utils::normalize_logical_path(&query.archive_path);
        let token_path = if token_data.file_path.starts_with('/') {
            token_data.file_path.to_owned()
        } else {
            format!("/{}", token_data.file_path)
        };
        if req_path != token_path {
            yh_console_log::yhlog(
                "error",
                &format!(
                    "Archive extract path mismatch: req={} token={}",
                    req_path, token_path
                ),
            );
            return Err(AppError::new(
                ErrorCode::TokenMismatch,
                "Token mismatch for archive path",
                req_id,
                client_ip,
            ));
        }
        match service.get_storage_by_user_id(&token_data.user_id).await {
            Ok(s) => s,
            Err(e) => {
                yh_console_log::yhlog(
                    "error",
                    &format!(
                        "Failed to get storage for user {}: {}",
                        token_data.user_id, e
                    ),
                );
                return Err(AppError::new(
                    ErrorCode::FileOperationFailed,
                    e.to_string(),
                    req_id,
                    client_ip,
                ));
            }
        }
    } else {
        match context_opt {
            Some(context) => match service.get_storage_for_user(context).await {
                Ok(s) => s,
                Err(e) => {
                    return Err(AppError::new(
                        ErrorCode::FileOperationFailed,
                        e.to_string(),
                        req_id,
                        client_ip,
                    ));
                }
            },
            None => {
                yh_console_log::yhlog(
                    "error",
                    "Archive extract failed: No token and no authenticated context",
                );
                return Err(AppError::new(
                    ErrorCode::Unauthorized,
                    "Authentication required",
                    req_id,
                    client_ip,
                ));
            }
        }
    };
    let arc_path = crate::utils::normalize_logical_path(&query.archive_path);
    match extract_archive_file(
        &*storage,
        &arc_path,
        &query.file_path,
        query.password.as_deref(),
    )
    .await
    {
        Ok(reader) => {
            let mut headers = HeaderMap::new();
            let filename = query
                .file_path
                .split('/')
                .next_back()
                .map_or("extracted", |v| v);
            if let Ok(hv) = "application/octet-stream".parse() {
                headers.insert(header::CONTENT_TYPE, hv);
            }
            if let Some(hv) = build_content_disposition_value("attachment", filename, "extracted") {
                headers.insert(header::CONTENT_DISPOSITION, hv);
            }
            use tokio_util::io::ReaderStream;
            let stream = ReaderStream::new(reader);
            let body = axum::body::Body::from_stream(stream);
            Ok((StatusCode::OK, headers, body).into_response())
        }
        Err(e) => Err(AppError::new(
            ErrorCode::FileOperationFailed,
            e.to_string(),
            req_id,
            client_ip,
        )),
    }
}
