use super::common::{
    PaginatedResponse, PaginationInfo, PublicShareWriteQuery, ShareListQuery, ShareRequest,
    ShareVerifyQuery, UpdateShareRequest, app_error_from_file_operation,
    map_public_share_error_code,
};
use crate::services::FileManagerService;
use crate::services::share::{CreateFileShareOptions, ShareListParams, UpdateFileShareOptions};
use crate::utils::build_content_disposition_value;
use axum::{
    Extension, Json,
    body::Body,
    extract::{Path as AxumPath, Query},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use axum_extra::{
    TypedHeader,
    headers::authorization::{Authorization, Basic},
};
use futures::StreamExt;
use std::sync::Arc;
use yh_api_middlewares::request_context::RequestContext;
use yh_filemanager_vfs_storage_hub::business::services::shares::{
    SharePermissions, UpdateSharePermissions,
};
use yh_response::{AppError, Resp, error::ErrorCode};
#[utoipa::path(
    post,
    path = "/api/v1/file/shares/create",
    request_body = ShareRequest,
    responses((status = 200, description = "Share created successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn create_share(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<ShareRequest>,
) -> Result<Response, AppError> {
    match service
        .create_file_share(
            &context,
            &req.path,
            CreateFileShareOptions {
                password: req.password,
                expire_days: req.expire_days,
                max_downloads: req.max_downloads,
                permissions: SharePermissions {
                    enable_direct: req.enable_direct.is_some_and(|v| v),
                    can_upload: req.can_upload.is_some_and(|v| v),
                    can_update_no_create: req.can_update_no_create.is_some_and(|v| v),
                    can_delete: req.can_delete.is_some_and(|v| v),
                },
            },
        )
        .await
    {
        Ok(data) => Ok((Resp::ok(context.request_id, context.client_ip, data)).into_response()),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}
#[utoipa::path(
    patch,
    path = "/api/v1/file/shares/{id}",
    params(("id" = String, Path, description = "Share ID")),
    request_body = UpdateShareRequest,
    responses((status = 200, description = "Share updated successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn update_share(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<UpdateShareRequest>,
) -> Result<Response, AppError> {
    yh_console_log::yhlog(
        "debug",
        &format!(
            "Updating share {}: password={:?}, expire={:?}, downloads={:?}, direct={:?}",
            id, req.password, req.expire_days, req.max_downloads, req.enable_direct
        ),
    );
    match service
        .update_file_share(
            &context,
            &id,
            UpdateFileShareOptions {
                password: req.password,
                expire_days: req.expire_days,
                max_downloads: req.max_downloads,
                permissions: UpdateSharePermissions {
                    enable_direct: req.enable_direct,
                    can_upload: req.can_upload,
                    can_update_no_create: req.can_update_no_create,
                    can_delete: req.can_delete,
                },
            },
        )
        .await
    {
        Ok(data) => Ok((Resp::ok(context.request_id, context.client_ip, data)).into_response()),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}

fn map_public_share_write_error_code(raw_code: &str) -> ErrorCode {
    match raw_code {
        "PASSWORD_REQUIRED" => ErrorCode::PasswordRequired,
        "EXPIRED" => ErrorCode::ShareExpired,
        "NOT_FOUND" | "FILE_GONE" => ErrorCode::ShareNotFound,
        "NOT_A_DIRECTORY" | "DIRECTORY_OPERATION_NOT_ALLOWED" => {
            ErrorCode::DirectoryOperationNotAllowed
        }
        "ALREADY_EXISTS" => ErrorCode::FileAlreadyExists,
        "UPLOAD_FORBIDDEN" | "UPDATE_FORBIDDEN" | "DELETE_FORBIDDEN" => ErrorCode::Forbidden,
        "INVALID_PATH" => ErrorCode::InvalidPath,
        _ => ErrorCode::InternalError,
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/public/share/{id}/upload-raw",
    params(
        ("id" = String, Path, description = "Share ID"),
        PublicShareWriteQuery
    ),
    request_body(content = String, content_type = "application/octet-stream"),
    responses((status = 200, description = "File uploaded to shared directory", body = Resp))
)]
pub async fn upload_share_raw_stream(
    Extension(service): Extension<Arc<FileManagerService>>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<PublicShareWriteQuery>,
    body: Body,
) -> Result<Response, AppError> {
    let stream = body.into_data_stream();
    let io_stream = stream.map(|res| res.map_err(|e| std::io::Error::other(e.to_string())));
    match service
        .public_share_upload_stream(
            &id,
            &query.path,
            query.password.as_deref(),
            Box::pin(io_stream),
        )
        .await
    {
        Ok(data) => Ok(
            (Resp::ok_with_data(Arc::from("public"), Arc::from("0.0.0.0"), data)).into_response(),
        ),
        Err(e) => Err(AppError::new(
            map_public_share_write_error_code(&e),
            &e,
            Arc::from("public"),
            Arc::from("0.0.0.0"),
        )),
    }
}

#[utoipa::path(
    put,
    path = "/api/v1/file/public/share/{id}/content",
    params(
        ("id" = String, Path, description = "Share ID"),
        PublicShareWriteQuery
    ),
    request_body(content = String, content_type = "application/octet-stream"),
    responses((status = 200, description = "File updated in shared directory", body = Resp))
)]
pub async fn update_share_raw_stream(
    Extension(service): Extension<Arc<FileManagerService>>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<PublicShareWriteQuery>,
    body: Body,
) -> Result<Response, AppError> {
    let stream = body.into_data_stream();
    let io_stream = stream.map(|res| res.map_err(|e| std::io::Error::other(e.to_string())));
    match service
        .public_share_update_stream(
            &id,
            &query.path,
            query.password.as_deref(),
            Box::pin(io_stream),
        )
        .await
    {
        Ok(data) => Ok(
            (Resp::ok_with_data(Arc::from("public"), Arc::from("0.0.0.0"), data)).into_response(),
        ),
        Err(e) => Err(AppError::new(
            map_public_share_write_error_code(&e),
            &e,
            Arc::from("public"),
            Arc::from("0.0.0.0"),
        )),
    }
}

#[utoipa::path(
    delete,
    path = "/api/v1/file/public/share/{id}/entry",
    params(
        ("id" = String, Path, description = "Share ID"),
        PublicShareWriteQuery
    ),
    responses((status = 200, description = "File deleted from shared directory", body = Resp))
)]
pub async fn delete_share_entry(
    Extension(service): Extension<Arc<FileManagerService>>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<PublicShareWriteQuery>,
) -> Result<Response, AppError> {
    match service
        .public_share_delete_entry(&id, &query.path, query.password.as_deref())
        .await
    {
        Ok(data) => Ok(
            (Resp::ok_with_data(Arc::from("public"), Arc::from("0.0.0.0"), data)).into_response(),
        ),
        Err(e) => Err(AppError::new(
            map_public_share_write_error_code(&e),
            &e,
            Arc::from("public"),
            Arc::from("0.0.0.0"),
        )),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/file/shares/my",
    params(ShareListQuery),
    responses((status = 200, description = "My shares retrieved successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn list_my_shares(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Query(query): Query<ShareListQuery>,
) -> Result<Response, AppError> {
    let page = query
        .base
        .page
        .and_then(|s| s.parse().ok())
        .unwrap_or(1)
        .max(1);
    let page_size = query
        .base
        .page_size
        .and_then(|s| s.parse().ok())
        .unwrap_or(20);
    let page_size = page_size.clamp(1, 100);
    let sort_by = query.base.sort_by;
    let order = query.base.order;
    let keyword = query.base.keyword;
    let params = ShareListParams {
        page: page as u64,
        page_size: page_size as u64,
        sort_by,
        order,
        keyword,
        has_password: query.has_password,
        enable_direct: query.enable_direct,
    };
    match service.list_my_shares_paginated(&context, params).await {
        Ok((items, total)) => {
            let pagination = PaginationInfo {
                page,
                page_size,
                total: total as i64,
                total_pages: (total as i64 + page_size - 1) / page_size,
                has_next: page * page_size < total as i64,
                has_prev: page > 1,
            };
            let data = PaginatedResponse {
                data: items,
                pagination,
            };
            let payload = serde_json::to_value(data).map_err(|e| {
                app_error_from_file_operation(
                    e.to_string(),
                    context.request_id.to_owned(),
                    context.client_ip.to_owned(),
                )
            })?;
            Ok((Resp::ok(context.request_id, context.client_ip, payload)).into_response())
        }
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}
#[utoipa::path(
    delete,
    path = "/api/v1/file/shares/{id}",
    params(("id" = String, Path, description = "Share ID")),
    responses((status = 200, description = "Share deleted successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn delete_share(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumPath(id): AxumPath<String>,
) -> Result<Response, AppError> {
    match service.delete_share(&context, &id).await {
        Ok(_) => Ok((Resp::ok_empty(context.request_id, context.client_ip)).into_response()),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}
#[utoipa::path(
    post,
    path = "/api/v1/file/shares/clear-all",
    responses((status = 200, description = "All shares cancelled successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn clear_all_shares(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    match service.clear_all_user_shares(&context).await {
        Ok(_) => Ok((Resp::ok_empty(context.request_id, context.client_ip)).into_response()),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}
#[utoipa::path(
    get,
    path = "/api/v1/file/public/share/{id}",
    params(
        ("id" = String, Path, description = "Share ID"),
        ShareVerifyQuery
    ),
    responses((status = 200, description = "Share info retrieved successfully", body = Resp))
)]
pub async fn get_public_share(
    Extension(service): Extension<Arc<FileManagerService>>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<ShareVerifyQuery>,
) -> Result<Response, AppError> {
    match service
        .get_public_share(&id, query.password.as_deref())
        .await
    {
        Ok(data) => Ok(
            (Resp::ok_with_data(Arc::from("public"), Arc::from("0.0.0.0"), data)).into_response(),
        ),
        Err(e) => {
            let code = map_public_share_error_code(e.as_str());
            let msg = match e.as_str() {
                "EXPIRED" => "Share link has expired",
                "PASSWORD_REQUIRED" => "Password required",
                "NOT_FOUND" | "FILE_GONE" => "Share not found",
                _ => &e,
            };
            Err(AppError::new(
                code,
                msg,
                Arc::from("public"),
                Arc::from("0.0.0.0"),
            ))
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/file/public/share/{id}/content",
    params(
        ("id" = String, Path, description = "Share ID"),
        ShareVerifyQuery
    ),
    responses((status = 200, description = "Share content retrieved successfully"))
)]
pub async fn get_share_content(
    Extension(service): Extension<Arc<FileManagerService>>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<ShareVerifyQuery>,
) -> Result<Response, AppError> {
    yh_console_log::yhlog(
        "debug",
        &format!("Attempting to get share content for ID: {}", id),
    );
    match service
        .get_share_content_stream(&id, query.password.as_deref())
        .await
    {
        Ok((stream, mime_type, filename)) => {
            yh_console_log::yhlog(
                "debug",
                &format!(
                    "Successfully found share content for ID: {}, MIME: {}, Filename: {}",
                    id, mime_type, filename
                ),
            );
            let mut headers = axum::http::HeaderMap::new();
            if let Ok(hv) = mime_type.parse() {
                headers.insert(axum::http::header::CONTENT_TYPE, hv);
            }
            if let Some(hv) =
                build_content_disposition_value("attachment", filename.as_str(), "download")
            {
                headers.insert(axum::http::header::CONTENT_DISPOSITION, hv);
            }
            Ok((
                StatusCode::OK,
                headers,
                axum::body::Body::from_stream(stream),
            )
                .into_response())
        }
        Err(e) => {
            let code = map_public_share_error_code(e.as_str());
            let msg = match e.as_str() {
                "EXPIRED" => "Share link has expired",
                "PASSWORD_REQUIRED" => "Password required",
                "NOT_FOUND" | "FILE_GONE" => "Share not found",
                _ => &e,
            };
            Err(AppError::new(
                code,
                msg,
                Arc::from("public"),
                Arc::from("0.0.0.0"),
            ))
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/file/public/share/{id}/list",
    params(
        ("id" = String, Path, description = "Share ID"),
        ShareVerifyQuery
    ),
    responses((status = 200, description = "Share content list retrieved successfully", body = Resp))
)]
pub async fn list_share_contents(
    Extension(service): Extension<Arc<FileManagerService>>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<ShareVerifyQuery>,
) -> Result<Response, AppError> {
    let sub_path = query.path.as_deref().map_or("/", |v| v);
    match service
        .list_share_contents(&id, sub_path, query.password.as_deref())
        .await
    {
        Ok(entries) => {

            let list: Vec<serde_json::Value> = entries
                .into_iter()
                .map(|e| {
                    serde_json::json!({
                        "name": e.name,
                        "path": e.path,
                        "is_dir": e.is_dir,
                        "size": e.size,
                        "modified": e.modified,
                    })
                })
                .collect();
            Ok(
                (Resp::ok_with_data(Arc::from("public"), Arc::from("0.0.0.0"), list))
                    .into_response(),
            )
        }
        Err(e) => Err(AppError::new(
            map_public_share_error_code(e.as_str()),
            &e,
            Arc::from("public"),
            Arc::from("0.0.0.0"),
        )),
    }
}

fn extract_direct_share_password(
    auth: Option<TypedHeader<Authorization<Basic>>>,
) -> Result<Option<String>, AppError> {
    if let Some(TypedHeader(Authorization(basic))) = auth {
        if basic.username() != "fileuni" {
            return Err(AppError::new(
                ErrorCode::Unauthorized,
                "Invalid username",
                Arc::from("public"),
                Arc::from("0.0.0.0"),
            ));
        }
        return Ok(Some(basic.password().to_string()));
    }
    Ok(None)
}

async fn serve_direct_share_content(
    service: &FileManagerService,
    share_id: &str,
    path: &str,
    password: Option<&str>,
) -> Result<Response, AppError> {
    match service
        .get_share_direct_content(share_id, path, password)
        .await
    {
        Ok((stream, mime, filename)) => {
            let mut headers = HeaderMap::new();
            if let Ok(content_type) = mime.parse::<HeaderValue>() {
                headers.insert(header::CONTENT_TYPE, content_type);
            } else {
                headers.insert(
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("application/octet-stream"),
                );
            }
            if let Some(name) = filename
                && let Some(hv) =
                    build_content_disposition_value("inline", name.as_str(), "download")
            {
                headers.insert(header::CONTENT_DISPOSITION, hv);
            }
            Ok((StatusCode::OK, headers, Body::from_stream(stream)).into_response())
        }
        Err(e) => match e.as_str() {
            "UNAUTHORIZED" => {
                let mut headers = HeaderMap::new();
                headers.insert(
                    header::WWW_AUTHENTICATE,
                    HeaderValue::from_static("Basic realm=\"fileuni\""),
                );
                Ok((StatusCode::UNAUTHORIZED, headers, "Unauthorized").into_response())
            }
            "FORBIDDEN" => Err(AppError::new(
                ErrorCode::ShareAccessDisabled,
                "Direct share disabled for this user",
                Arc::from("public"),
                Arc::from("0.0.0.0"),
            )),
            "EXPIRED" => Err(AppError::new(
                ErrorCode::ShareExpired,
                "Share expired or limit reached",
                Arc::from("public"),
                Arc::from("0.0.0.0"),
            )),
            "NOT_FOUND" | "FILE_GONE" => Err(AppError::new(
                ErrorCode::ShareNotFound,
                "Share not found",
                Arc::from("public"),
                Arc::from("0.0.0.0"),
            )),
            "NOT_A_DIRECTORY" => Err(AppError::new(
                ErrorCode::DirectoryOperationNotAllowed,
                "Sub-path requested but base share is not a directory",
                Arc::from("public"),
                Arc::from("0.0.0.0"),
            )),
            _ => Err(AppError::new(
                ErrorCode::InternalError,
                e,
                Arc::from("public"),
                Arc::from("0.0.0.0"),
            )),
        },
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/file/public/direct/{id}",
    params(
        ("id" = String, Path, description = "Share ID")
    ),
    responses((status = 200, description = "Direct share content retrieved successfully"))
)]
pub async fn get_share_direct_root(
    Extension(service): Extension<Arc<FileManagerService>>,
    AxumPath(id): AxumPath<String>,
    auth: Option<TypedHeader<Authorization<Basic>>>,
) -> Result<Response, AppError> {
    if id.is_empty() {
        return Err(AppError::new(
            ErrorCode::BadRequest,
            "Missing share ID",
            Arc::from("public"),
            Arc::from("0.0.0.0"),
        ));
    }
    let password = extract_direct_share_password(auth)?;
    serve_direct_share_content(service.as_ref(), &id, "/", password.as_deref()).await
}

#[utoipa::path(
    get,
    path = "/api/v1/file/public/direct/{id}/{path}",
    params(
        ("id" = String, Path, description = "Share ID"),
        ("path" = String, Path, description = "Sub-path within the share")
    ),
    responses((status = 200, description = "Direct share content retrieved successfully"))
)]
pub async fn get_share_direct(
    Extension(service): Extension<Arc<FileManagerService>>,
    AxumPath(params): AxumPath<std::collections::HashMap<String, String>>,
    auth: Option<TypedHeader<Authorization<Basic>>>,
) -> Result<Response, AppError> {
    let id = params.get("id").ok_or_else(|| {
        AppError::new(
            ErrorCode::BadRequest,
            "Missing share ID",
            Arc::from("public"),
            Arc::from("0.0.0.0"),
        )
    })?;
    let path = params.get("path").map_or("/", String::as_str);
    yh_console_log::yhlog(
        "debug",
        &format!("Direct share access: id={}, sub_path={}", id, path),
    );
    if id.is_empty() {
        return Err(AppError::new(
            ErrorCode::BadRequest,
            "Missing share ID",
            Arc::from("public"),
            Arc::from("0.0.0.0"),
        ));
    }
    let password = extract_direct_share_password(auth)?;
    serve_direct_share_content(service.as_ref(), id, path, password.as_deref()).await
}
