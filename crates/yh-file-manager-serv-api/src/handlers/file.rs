use super::common::{
    BatchDeleteRequest, CopyFileQuery, FavoriteActionRequest, FilePathQuery, FileQuery,
    MigrateStorageRequest, PaginatedResponse, PaginationInfo, RecycleBinQuery, RenameFileQuery,
    UploadFileRequest, app_error_from_file_operation,
};
use crate::services::utils::vfs_info_to_file_info;
use crate::services::{
    FileManagerService, RespStorageStats, StorageStatsResponse, types::RespFileInfoList,
};
use axum::{
    Extension, Json as AxumJson,
    extract::{Json, Query},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use utoipa::ToSchema;
use yh_api_middlewares::request_context::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};
use yh_task_registry::BackgroundTaskManager;

const FILE_HANDLER_TASK_TIMEOUT: Duration = Duration::from_secs(24 * 3600);

fn spawn_file_handler_task<F>(
    task_name: &'static str,
    task_manager: Arc<BackgroundTaskManager>,
    task_id: uuid::Uuid,
    timeout_message: &'static str,
    task: F,
) where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    tokio::spawn(async move {
        if tokio::time::timeout(FILE_HANDLER_TASK_TIMEOUT, task)
            .await
            .is_err()
        {
            yh_console_log::yhlog(
                "error",
                &format!("File handler task '{}' timed out after 24 hours", task_name),
            );
            let _ = task_manager.fail_task(task_id, timeout_message).await;
        }
    });
}

#[inline]
fn response_ids(context: &RequestContext) -> (Arc<str>, Arc<str>) {
    (context.request_id.to_owned(), context.client_ip.to_owned())
}
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UserFileSettingsUpdate {
    #[schema(example = "default")]
    pub pool_name: Option<String>,
    #[schema(example = 0)]
    pub storage_quota: Option<i64>,
    #[schema(example = false)]
    pub thumbnail_disable_text: Option<bool>,
    #[schema(example = false)]
    pub thumbnail_disable_markdown: Option<bool>,
    #[schema(example = false)]
    pub thumbnail_disable_pdf: Option<bool>,
    #[schema(example = false)]
    pub thumbnail_disable_image: Option<bool>,
    #[schema(example = false)]
    pub thumbnail_disable_video: Option<bool>,
    #[schema(example = false)]
    pub thumbnail_disable_audio: Option<bool>,
    #[schema(example = false)]
    pub thumbnail_disable_office: Option<bool>,
    #[schema(example = false)]
    pub thumbnail_disable_tex: Option<bool>,
    #[schema(example = "user_root")]
    pub thumbnail_directory_mode: Option<String>,
    #[schema(example = false)]
    pub show_thumbnail_directories: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProtectedStorageStatusResponse {
    pub enabled: bool,
    pub protected_root: Option<String>,
    pub protected_mode: Option<String>,
    pub protected_key_slot_id: Option<String>,
    pub protected_enabled_at: Option<String>,
    pub protected_updated_at: Option<String>,
    pub global_mode: String,
    pub subdir_trash_disabled: bool,
    pub subdir_thumbnail_disabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProtectedStorageEnableRequest {
    #[schema(example = "/private")]
    pub root: String,
}

#[utoipa::path(
    get,
    path = "/api/v1/file/storage-stats",
    operation_id = "get_my_storage_stats",
    responses(
        (status = 200, description = "Storage stats retrieved successfully", body = RespStorageStats),
        (status = 500, description = "Internal server error", body = Resp)
    ),
    security(("jwt" = []))
)]
pub async fn get_my_storage_stats(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    let user_id = context.user_id.as_deref().ok_or_else(|| {
        let (request_id, client_ip) = response_ids(&context);
        AppError::new(
            ErrorCode::Unauthorized,
            "User ID missing from context",
            request_id,
            client_ip,
        )
    })?;
    let (request_id, client_ip) = response_ids(&context);
    let user_info = context.user_info.as_ref().ok_or_else(|| {
        AppError::new(
            ErrorCode::Unauthorized,
            "User info missing",
            request_id.to_owned(),
            client_ip.to_owned(),
        )
    })?;
    let role_id_str = user_info.role_id.to_string();
    match service
        .storage_hub
        .ensure_user_settings(&service.db, user_id, &role_id_str)
        .await
    {
        Ok(info) => {
            let data = StorageStatsResponse {
                used: info.storage_used,
                quota: info.storage_quota,
            };
            let data_val = serde_json::to_value(data).map_err(|e| {
                AppError::new(
                    ErrorCode::SerializationFailed,
                    e.to_string(),
                    request_id.to_owned(),
                    client_ip.to_owned(),
                )
            })?;
            Ok((Resp::ok(request_id, client_ip, data_val)).into_response())
        }
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/file/list",
    operation_id = "list_files",
    params(FileQuery),
    responses(
        (status = 200, description = "File list retrieved successfully", body = Resp),
        (status = 404, description = "Path not found", body = Resp)
    ),
    security(("jwt" = []))
)]
pub async fn list_files(
    Extension(service): Extension<Arc<FileManagerService>>,
    Query(query): Query<FileQuery>,
    Extension(context): Extension<RequestContext>,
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
        .unwrap_or(20)
        .clamp(1, 1000);
    let check_share = query.check_share.is_some_and(|v| v);
    let sort_by = query.base.sort_by;
    let order = query.base.order;
    let keyword = query.base.keyword;
    let params = crate::services::types::PaginationParams {
        page,
        page_size,
        sort_by,
        order,
        keyword,
        check_share: Some(check_share),
    };
    let result = service
        .list_files_paginated(&context, &query.path, params)
        .await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(result) => {
            let pagination = PaginationInfo {
                page: result.page,
                page_size: result.page_size,
                total: result.total,
                total_pages: (result.total + result.page_size - 1) / result.page_size,
                has_next: result.page * result.page_size < result.total,
                has_prev: result.page > 1,
            };
            let response = PaginatedResponse {
                data: result.files,
                pagination,
            };
            Ok((Resp::ok_with_data(request_id, client_ip, response)).into_response())
        }
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/file/recent",
    responses((status = 200, description = "Recent files retrieved successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn list_recent_files(
    Extension(_service): Extension<Arc<FileManagerService>>,
    Extension(_context): Extension<RequestContext>,
) -> Result<Response, AppError> {

    Ok((Resp::ok_with_data(
        _context.request_id.to_owned(),
        _context.client_ip.to_owned(),
        Vec::<crate::services::types::FileInfo>::new(),
    ))
    .into_response())
}

#[utoipa::path(
    get,
    path = "/api/v1/file/recycle-bin/list",
    operation_id = "list_recycle_bin",
    params(RecycleBinQuery),
    responses((status = 200, description = "Recycle bin list retrieved successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn list_recycle_bin(
    Extension(service): Extension<Arc<FileManagerService>>,
    Query(query): Query<RecycleBinQuery>,
    Extension(context): Extension<RequestContext>,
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
        .unwrap_or(20)
        .clamp(1, 1000);
    let sort_by = query.base.sort_by;
    let order = query.base.order;
    let keyword = query.base.keyword;
    let result = service
        .list_recycle_bin(
            &context,
            page as u64,
            page_size as u64,
            sort_by,
            order,
            keyword,
        )
        .await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok((result, total)) => {
            let pagination = PaginationInfo {
                page,
                page_size,
                total: total as i64,
                total_pages: (total as i64 + page_size - 1) / page_size,
                has_next: (page * page_size) < total as i64,
                has_prev: page > 1,
            };
            let response = PaginatedResponse {
                data: result,
                pagination,
            };
            Ok((Resp::ok_with_data(request_id, client_ip, response)).into_response())
        }
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/recycle-bin/clear-all",
    responses((status = 200, description = "Recycle bin cleared successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn clear_recycle_bin(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(task_manager): Extension<Arc<BackgroundTaskManager>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    let user_id = context.user_id.as_deref().ok_or_else(|| {
        AppError::new(
            ErrorCode::Unauthorized,
            "User ID missing from context",
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    let response_req_id = context.request_id.to_owned();
    let response_client_ip = context.client_ip.to_owned();
    let task_id = task_manager
        .create_task(user_id, "clear_recycle_bin", serde_json::json!({}))
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::TaskExecutionFailed,
                e.to_string(),
                response_req_id.to_owned(),
                response_client_ip.to_owned(),
            )
        })?;
    let service_bg = service.to_owned();
    let context_bg = context;
    let task_manager_bg = task_manager.to_owned();
    let timeout_task_manager = Arc::clone(&task_manager_bg);
    spawn_file_handler_task(
        "clear_recycle_bin",
        timeout_task_manager,
        task_id,
        "Clear recycle bin task timed out after 24 hours",
        async move {
            let result = match service_bg
                .clear_recycle_bin(&context_bg)
                .await
                .map_err(|e| e.to_string())
            {
                Ok(result) => result,
                Err(message) => {
                    yh_console_log::yhlog(
                        "error",
                        &format!("[task_id={task_id}] Clear recycle bin task failed: {message}"),
                    );
                    let _ = task_manager_bg.fail_task(task_id, &message).await;
                    return;
                }
            };
            let failed_count = result
                .get("failed")
                .and_then(serde_json::Value::as_array)
                .map_or(0, Vec::len);
            let deleted_count = result
                .get("deleted_paths")
                .and_then(serde_json::Value::as_array)
                .map_or(0, Vec::len);
            let summary = if failed_count == 0 {
                format!("Cleared {} items", deleted_count)
            } else {
                format!(
                    "Cleared {} items, failed {} items",
                    deleted_count, failed_count
                )
            };
            if let Err(e) = task_manager_bg
                .update_task_full(
                    task_id,
                    100,
                    Some(if failed_count == 0 {
                        "success"
                    } else {
                        "failed"
                    }),
                    Some(&summary),
                )
                .await
            {
                let message = e.to_string();
                yh_console_log::yhlog(
                    "error",
                    &format!("[task_id={task_id}] Clear recycle bin task failed: {message}"),
                );
                let _ = task_manager_bg.fail_task(task_id, &message).await;
                return;
            }
            if failed_count == 0 {
                let _ = task_manager_bg.success_task(task_id).await;
            } else {
                let _ = task_manager_bg.fail_task(task_id, &summary).await;
            }
        },
    );
    Ok((Resp::ok_with_data(
        response_req_id,
        response_client_ip,
        serde_json::json!({"task_id": task_id}),
    ))
    .into_response())
}

#[utoipa::path(
    post,
    path = "/api/v1/file/recycle-bin/restore",
    operation_id = "restore_recycle_item",
    request_body = BatchDeleteRequest,
    responses((status = 200, description = "Items restored successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn restore_recycle_item(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(req): AxumJson<BatchDeleteRequest>,
) -> Result<Response, AppError> {
    let result = service
        .restore_recycle_items_batch(&context, &req.paths)
        .await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(res) => Ok((Resp::ok_msg(request_id, client_ip, res.message, res.data)).into_response()),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/recycle-bin/delete-permanent",
    operation_id = "delete_recycle_items_permanent",
    request_body = BatchDeleteRequest,
    responses((status = 200, description = "Items deleted permanently", body = Resp)),
    security(("jwt" = []))
)]
pub async fn delete_recycle_items_permanent(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(req): AxumJson<BatchDeleteRequest>,
) -> Result<Response, AppError> {
    let result = service.delete_permanently_batch(&context, &req.paths).await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(res) => Ok((Resp::ok_msg(request_id, client_ip, res.message, res.data)).into_response()),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/favorites/clear-all",
    responses((status = 200, description = "Favorites cleared successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn clear_favorites(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    let result = service.clear_favorites(&context).await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(_) => Ok((Resp::ok_empty(request_id, client_ip)).into_response()),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

pub async fn add_favorite(
    service: Extension<Arc<FileManagerService>>,
    context: Extension<RequestContext>,
    Json(req): Json<FavoriteActionRequest>,
) -> Result<Response, AppError> {
    let result = service.add_favorite(&context, &req.path).await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(res) => Ok(
            (AxumJson(Resp::ok_msg(request_id, client_ip, res.message, res.data))).into_response(),
        ),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}
pub async fn remove_favorite(
    service: Extension<Arc<FileManagerService>>,
    context: Extension<RequestContext>,
    Json(req): Json<FavoriteActionRequest>,
) -> Result<Response, AppError> {
    let result = service.remove_favorite(&context, &req.path).await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(res) => Ok(
            (AxumJson(Resp::ok_msg(request_id, client_ip, res.message, res.data))).into_response(),
        ),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/favorites/clear-invalid",
    operation_id = "clear_invalid_favorites",
    responses((status = 200, description = "Invalid favorites cleared", body = Resp)),
    security(("jwt" = []))
)]
pub async fn clear_invalid_favorites(
    Extension(_service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    Ok((AxumJson(Resp::ok_msg(
        context.request_id.to_owned(),
        context.client_ip.to_owned(),
        "Cleared 0 invalid items".to_string(),
        None,
    )))
    .into_response())
}

#[utoipa::path(
    post,
    path = "/api/v1/file/rename",
    operation_id = "rename_file",
    request_body = RenameFileQuery,
    responses((status = 200, description = "File renamed successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn rename_file(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(req): AxumJson<RenameFileQuery>,
) -> Result<Response, AppError> {
    let result = service
        .rename_file(&context, &req.old_path, &req.new_path)
        .await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(res) => Ok(
            (AxumJson(Resp::ok_msg(request_id, client_ip, res.message, res.data))).into_response(),
        ),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/move",
    operation_id = "move_file",
    request_body = RenameFileQuery,
    responses((status = 200, description = "File moved successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn move_file(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(req): AxumJson<RenameFileQuery>,
) -> Result<Response, AppError> {
    let result = service
        .rename_file(&context, &req.old_path, &req.new_path)
        .await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(res) => Ok(
            (AxumJson(Resp::ok_msg(request_id, client_ip, res.message, res.data))).into_response(),
        ),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/copy",
    operation_id = "copy_file",
    request_body = CopyFileQuery,
    responses((status = 200, description = "File copied successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn copy_file(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(req): AxumJson<CopyFileQuery>,
) -> Result<Response, AppError> {
    let result = service
        .copy_file(&context, &req.source_path, &req.dest_path)
        .await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(res) => Ok(
            (AxumJson(Resp::ok_msg(request_id, client_ip, res.message, res.data))).into_response(),
        ),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/create-dir",
    operation_id = "create_directory",
    request_body = UploadFileRequest,
    responses((status = 200, description = "Directory created successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn create_directory(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(req): AxumJson<UploadFileRequest>,
) -> Result<Response, AppError> {
    let result = service.create_directory(&context, &req.path).await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(res) => Ok(
            (AxumJson(Resp::ok_msg(request_id, client_ip, res.message, res.data))).into_response(),
        ),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    put,
    path = "/api/v1/file/content",
    request_body = UploadFileRequest,
    responses((status = 200, description = "File content updated successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn update_file_content(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(query): AxumJson<UploadFileRequest>,
) -> Result<Response, AppError> {
    let is_base64 = query.is_base64.is_some_and(|v| v);
    let content = query.content.as_deref().map_or("", |v| v);
    let result = service
        .update_file_content(&context, &query.path, content, is_base64)
        .await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(res) => Ok(
            (AxumJson(Resp::ok_msg(request_id, client_ip, res.message, res.data))).into_response(),
        ),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/file/user-settings",
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn get_user_file_settings(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    let result = service.get_user_file_settings(&context).await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(data) => Ok((AxumJson(Resp::ok(request_id, client_ip, data))).into_response()),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/file/protected-storage/status",
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn get_user_protected_storage_status(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    let result = service.get_user_protected_storage_status(&context).await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(data) => Ok((AxumJson(Resp::ok(request_id, client_ip, data))).into_response()),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/protected-storage/enable",
    request_body = ProtectedStorageEnableRequest,
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn enable_user_protected_storage(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(req): AxumJson<ProtectedStorageEnableRequest>,
) -> Result<Response, AppError> {
    let result = service
        .enable_user_protected_storage(&context, &req.root)
        .await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(data) => Ok((AxumJson(Resp::ok(request_id, client_ip, data))).into_response()),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}


#[utoipa::path(
    put,
    path = "/api/v1/file/user-settings",
    request_body = UserFileSettingsUpdate,
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn update_user_file_settings(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(settings): AxumJson<UserFileSettingsUpdate>,
) -> Result<Response, AppError> {
    let settings_val = serde_json::to_value(settings).map_err(|e| {
        AppError::new(
            ErrorCode::SerializationFailed,
            e.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    let result = service
        .update_user_file_settings(&context, settings_val)
        .await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(_) => Ok((AxumJson(Resp::ok_empty(request_id, client_ip))).into_response()),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/sync-index",
    operation_id = "manual_sync_index",
    request_body = FilePathQuery,
    responses((status = 200, description = "Index synced successfully", body = RespFileInfoList)),
    security(("jwt" = []))
)]
pub async fn manual_sync_index(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(req): AxumJson<FilePathQuery>,
) -> Result<Response, AppError> {
    let storage = match service.get_storage_for_user(&context).await {
        Ok(s) => s,
        Err(e) => {
            return Err(app_error_from_file_operation(
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            ));
        }
    };
    let path = crate::utils::normalize_logical_path(&req.path);
    match storage.sync_index(&path).await {
        Ok(entries) => {
            let files: Vec<crate::services::types::FileInfo> =
                entries.into_iter().map(vfs_info_to_file_info).collect();
            Ok((AxumJson(Resp::ok_with_data(
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
                files,
            )))
            .into_response())
        }
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/file/stat",
    operation_id = "get_file_stat",
    params(FilePathQuery),
    responses(
        (status = 200, description = "File info retrieved successfully", body = Resp),
        (status = 404, description = "File not found", body = Resp)
    ),
    security(("jwt" = []))
)]
pub async fn get_file_stat(
    Extension(service): Extension<Arc<FileManagerService>>,
    Query(query): Query<FilePathQuery>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    let storage = match service.get_storage_for_user(&context).await {
        Ok(s) => s,
        Err(e) => {
            return Err(app_error_from_file_operation(
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            ));
        }
    };
    let path = crate::utils::normalize_logical_path(&query.path);
    match storage.stat(&path).await {
        Ok(info) => Ok((AxumJson(Resp::ok_with_data(
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
            vfs_info_to_file_info(info),
        )))
        .into_response()),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )),
    }
}

#[utoipa::path(
    delete,
    path = "/api/v1/file/delete",
    operation_id = "delete_file",
    request_body = FilePathQuery,
    responses((status = 200, description = "File deleted successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn delete_file(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(req): AxumJson<FilePathQuery>,
) -> Result<Response, AppError> {
    let result = service.delete_file(&context, &req.path).await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(res) => Ok(
            (AxumJson(Resp::ok_msg(request_id, client_ip, res.message, res.data))).into_response(),
        ),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/delete-permanent",
    operation_id = "delete_file_permanent_direct",
    request_body = FilePathQuery,
    responses((status = 200, description = "File deleted permanently", body = Resp)),
    security(("jwt" = []))
)]
pub async fn delete_file_permanent_direct(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(req): AxumJson<FilePathQuery>,
) -> Result<Response, AppError> {
    let result = service
        .delete_permanently_by_path(&context, &req.path)
        .await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(res) => Ok(
            (AxumJson(Resp::ok_msg(request_id, client_ip, res.message, res.data))).into_response(),
        ),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/batch-delete-permanent",
    operation_id = "delete_files_permanent_direct",
    request_body = BatchDeleteRequest,
    responses((status = 200, description = "Files deleted permanently", body = Resp)),
    security(("jwt" = []))
)]
pub async fn delete_files_permanent_direct(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(req): AxumJson<BatchDeleteRequest>,
) -> Result<Response, AppError> {
    let result = service.delete_permanently_batch(&context, &req.paths).await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(res) => Ok(
            (AxumJson(Resp::ok_msg(request_id, client_ip, res.message, res.data))).into_response(),
        ),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/create",
    operation_id = "create_file",
    request_body = UploadFileRequest,
    responses((status = 200, description = "File created successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn create_file(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(req): AxumJson<UploadFileRequest>,
) -> Result<Response, AppError> {
    let content = req.content.as_deref().map_or("", |v| v);
    let result = service
        .create_file(
            &context,
            &req.path,
            content,
            req.is_base64.is_some_and(|v| v),
        )
        .await;
    let (request_id, client_ip) = response_ids(&context);
    match result {
        Ok(res) => Ok(
            (AxumJson(Resp::ok_msg(request_id, client_ip, res.message, res.data))).into_response(),
        ),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            request_id,
            client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/migrate-storage",
    operation_id = "migrate_file_storage",
    request_body = MigrateStorageRequest,
    responses((status = 200, description = "File storage migrated successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn migrate_file_storage(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(req): AxumJson<MigrateStorageRequest>,
) -> Result<Response, AppError> {
    let storage = match service.get_storage_for_user(&context).await {
        Ok(s) => s,
        Err(e) => {
            return Err(app_error_from_file_operation(
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            ));
        }
    };
    match storage
        .migrate_storage(&req.path, &req.target_storage_id)
        .await
    {
        Ok(_info) => Ok((AxumJson(Resp::ok_empty(
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )))
        .into_response()),
        Err(e) => Err(app_error_from_file_operation(
            e.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )),
    }
}
