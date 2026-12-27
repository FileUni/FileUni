use crate::services::FileManagerService;
use crate::utils::build_content_disposition_value;
use axum::{
    Extension, Json as AxumJson,
    body::Body,
    extract::{Path, Query},
    http::StatusCode,
    http::header,
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
};
use futures::stream::{Stream, unfold};
use sea_orm::EntityTrait;
use serde::{Deserialize, Serialize};
use std::{convert::Infallible, sync::Arc, time::Duration};
use utoipa::{IntoParams, ToSchema};
use yh_api_middlewares::request_context::RequestContext;
use yh_filemanager_vfs_storage_hub::VfsMetricsSnapshot;
use yh_filemanager_vfs_storage_hub::business::services::FileIndexService;
use yh_filemanager_vfs_storage_hub::vfs;
use yh_filemanager_vfs_storage_hub::vfs::VfsStorage;
use yh_filemanager_vfs_storage_hub::vfs::wal::{
    VfsWalManager, WalIssueRecord, WalOperation, WalQueryFilters,
};
use yh_journal_log::{JournalLogger, JournalType};
use yh_response::{AppError, Resp, error::ErrorCode};
use yh_task_registry::BackgroundTaskManager;

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct WalIssueEntryResponse {
    pub id: i64,
    pub user_id: String,
    pub operation_type: String,
    pub operation_data: String,
    pub status: String,
    pub failure_reason: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
}

impl From<WalIssueRecord> for WalIssueEntryResponse {
    fn from(value: WalIssueRecord) -> Self {
        Self {
            id: value.id,
            user_id: value.user_id,
            operation_type: value.operation_type,
            operation_data: value.operation_data,
            status: value.status,
            failure_reason: value.failure_reason,
            created_at: value.created_at,
            updated_at: value.updated_at,
            completed_at: value.completed_at,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct WalIssueListQuery {
    #[schema(example = 1, minimum = 1)]
    pub page: Option<u64>,
    #[schema(example = 20, minimum = 1, maximum = 200)]
    pub page_size: Option<u64>,
    #[schema(example = "issues")]
    pub scope: Option<String>,
    #[schema(example = "all")]
    pub status: Option<String>,
    #[schema(example = "user-uuid")]
    pub user_id: Option<String>,
    #[schema(example = "MOVE_TO_TRASH")]
    pub operation_type: Option<String>,
    #[schema(example = "2026-03-20T10:00:00Z")]
    pub updated_from: Option<String>,
    #[schema(example = "2026-03-20T18:00:00Z")]
    pub updated_to: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct WalIssueListResponse {
    pub items: Vec<WalIssueEntryResponse>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
    pub scope: String,
    pub status: String,
    pub user_id: Option<String>,
    pub operation_type: Option<String>,
    pub updated_from: Option<String>,
    pub updated_to: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct WalIssueActionResponse {
    pub id: i64,
    pub status: String,
    pub failure_reason: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct WalIssueBatchActionItemResponse {
    pub id: i64,
    pub success: bool,
    pub status: Option<String>,
    pub failure_reason: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct WalIssueBatchActionResponse {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub items: Vec<WalIssueBatchActionItemResponse>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct WalIssueBatchReplayRequest {
    pub ids: Vec<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct WalIssueMarkHandledRequest {
    #[schema(example = "Reviewed and repaired manually")]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct WalIssueBatchMarkHandledRequest {
    pub ids: Vec<i64>,
    #[schema(example = "Reviewed and repaired manually")]
    pub note: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct WalPathPhysicalStateResponse {
    pub exists: bool,
    pub path: String,
    pub is_dir: Option<bool>,
    pub size: Option<u64>,
    pub modified_at: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct WalPathIndexStateResponse {
    pub exists: bool,
    pub path: String,
    pub is_dir: Option<bool>,
    pub size: Option<i64>,
    pub physical_size: Option<i64>,
    pub storage_id: Option<String>,
    pub backend_type: Option<String>,
    pub backend_key: Option<String>,
    pub protected_meta: Option<String>,
    pub trashed_at: Option<String>,
    pub original_path: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct WalPathDiagnosticResponse {
    pub role: String,
    pub logical_path: String,
    pub physical_path: String,
    pub physical: WalPathPhysicalStateResponse,
    pub index: WalPathIndexStateResponse,
    pub mismatch_flags: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct WalIssueDiagnosticsResponse {
    pub issue: WalIssueEntryResponse,
    pub diagnostics: Vec<WalPathDiagnosticResponse>,
    pub recommended_actions: Vec<WalRecommendedActionResponse>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct WalIssueExportResponse {
    pub exported_at: String,
    pub scope: String,
    pub status: String,
    pub user_id: Option<String>,
    pub operation_type: Option<String>,
    pub updated_from: Option<String>,
    pub updated_to: Option<String>,
    pub total: usize,
    pub items: Vec<WalIssueEntryResponse>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct WalRecommendedActionResponse {
    pub action: String,
    pub reason_code: String,
    pub signals: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct VfsPerformanceSnapshotResponse {
    pub read_cache_hits: u64,
    pub read_cache_misses: u64,
    pub read_cache_puts: u64,
    pub read_cache_put_bytes: u64,
    pub write_cache_enqueues: u64,
    pub write_cache_bypasses: u64,
    pub write_cache_pending_reads: u64,
    pub write_cache_flush_success: u64,
    pub write_cache_flush_failures: u64,
    pub write_cache_abnormal_spills: u64,
    pub index_sync_spawned: u64,
    pub index_sync_skipped_debounce: u64,
    pub index_sync_skipped_inflight: u64,
    pub index_sync_completed: u64,
    pub index_sync_failed: u64,
    pub index_sync_rows: u64,
    pub index_sync_chunks: u64,
    pub quota_sync_scheduled: u64,
    pub quota_sync_success: u64,
    pub quota_sync_failed: u64,
}

impl From<VfsMetricsSnapshot> for VfsPerformanceSnapshotResponse {
    fn from(value: VfsMetricsSnapshot) -> Self {
        Self {
            read_cache_hits: value.read_cache_hits,
            read_cache_misses: value.read_cache_misses,
            read_cache_puts: value.read_cache_puts,
            read_cache_put_bytes: value.read_cache_put_bytes,
            write_cache_enqueues: value.write_cache_enqueues,
            write_cache_bypasses: value.write_cache_bypasses,
            write_cache_pending_reads: value.write_cache_pending_reads,
            write_cache_flush_success: value.write_cache_flush_success,
            write_cache_flush_failures: value.write_cache_flush_failures,
            write_cache_abnormal_spills: value.write_cache_abnormal_spills,
            index_sync_spawned: value.index_sync_spawned,
            index_sync_skipped_debounce: value.index_sync_skipped_debounce,
            index_sync_skipped_inflight: value.index_sync_skipped_inflight,
            index_sync_completed: value.index_sync_completed,
            index_sync_failed: value.index_sync_failed,
            index_sync_rows: value.index_sync_rows,
            index_sync_chunks: value.index_sync_chunks,
            quota_sync_scheduled: value.quota_sync_scheduled,
            quota_sync_success: value.quota_sync_success,
            quota_sync_failed: value.quota_sync_failed,
        }
    }
}

fn wal_issue_error_code(message: &str) -> ErrorCode {
    if message.contains("not found") {
        ErrorCode::FileNotFound
    } else {
        ErrorCode::FileManagerDataAccessFailed
    }
}

fn app_error_with_context(
    code: ErrorCode,
    message: impl Into<String>,
    context: &RequestContext,
) -> AppError {
    AppError::new(
        code,
        message.into(),
        context.request_id.clone(),
        context.client_ip.clone(),
    )
}

fn require_admin(context: &RequestContext) -> Result<(), AppError> {
    if context.is_admin() {
        Ok(())
    } else {
        Err(app_error_with_context(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            context,
        ))
    }
}

fn file_manager_data_access_error(
    message: impl Into<String>,
    context: &RequestContext,
) -> AppError {
    app_error_with_context(ErrorCode::FileManagerDataAccessFailed, message, context)
}

fn serialization_error(message: impl Into<String>, context: &RequestContext) -> AppError {
    app_error_with_context(ErrorCode::SerializationFailed, message, context)
}

fn wal_issue_operation_error(message: String, context: &RequestContext) -> AppError {
    let code = wal_issue_error_code(&message);
    app_error_with_context(code, message, context)
}

fn normalized_wal_ids_or_bad_request(
    ids: Vec<i64>,
    context: &RequestContext,
) -> Result<Vec<i64>, AppError> {
    normalize_wal_ids(ids).ok_or_else(|| {
        app_error_with_context(ErrorCode::BadRequest, "ids must not be empty", context)
    })
}

async fn get_wal_issue_or_not_found(
    wal_manager: &VfsWalManager,
    id: i64,
    not_found_message: &'static str,
    context: &RequestContext,
) -> Result<WalIssueRecord, AppError> {
    let issue = wal_manager
        .get_issue_record_by_id(id)
        .await
        .map_err(|e| file_manager_data_access_error(e.to_string(), context))?;
    issue.ok_or_else(|| app_error_with_context(ErrorCode::FileNotFound, not_found_message, context))
}

async fn build_wal_batch_success_item(
    wal_manager: &VfsWalManager,
    id: i64,
    not_found_message: &'static str,
    context: &RequestContext,
) -> Result<WalIssueBatchActionItemResponse, AppError> {
    let issue = get_wal_issue_or_not_found(wal_manager, id, not_found_message, context).await?;
    Ok(build_batch_action_item(id, Some(issue), None))
}

async fn get_visible_task_or_error(
    task_manager: &BackgroundTaskManager,
    id: uuid::Uuid,
    user_id: &str,
    role_id: i16,
    context: &RequestContext,
) -> Result<yh_task_registry::entity::Model, AppError> {
    let task = task_manager
        .get_task(id)
        .await
        .map_err(|e| {
            app_error_with_context(ErrorCode::TaskExecutionFailed, e.to_string(), context)
        })?
        .ok_or_else(|| {
            app_error_with_context(ErrorCode::TaskNotFound, "Task not found", context)
        })?;

    if task.user_id != user_id && role_id != 0 {
        return Err(app_error_with_context(
            ErrorCode::PermissionDenied,
            "Access denied to this task",
            context,
        ));
    }

    Ok(task)
}

fn task_access_error_code(message: &str) -> ErrorCode {
    if message.contains("not found") {
        ErrorCode::TaskNotFound
    } else if message.contains("Unauthorized") {
        ErrorCode::PermissionDenied
    } else {
        ErrorCode::TaskExecutionFailed
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/file/admin/file-manager/performance/vfs-snapshot",
    responses(
        (status = 200, description = "VFS performance snapshot retrieved successfully", body = Resp),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error")
    ),
    tag = "Admin: FileManager",
    security(("jwt" = []))
)]
pub async fn get_vfs_performance_snapshot(
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    require_admin(&context)?;
    let snapshot = yh_filemanager_vfs_storage_hub::snapshot_global_vfs_metrics();
    Ok((
        StatusCode::OK,
        AxumJson(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            VfsPerformanceSnapshotResponse::from(snapshot),
        )),
    )
        .into_response())
}

#[utoipa::path(
    post,
    path = "/api/v1/file/admin/file-manager/trash/cleanup-now",
    responses(
        (status = 200, description = "Expired trash cleanup completed", body = Resp),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error")
    ),
    tag = "Admin: FileManager",
    security(("jwt" = []))
)]
pub async fn cleanup_trash_now(
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    require_admin(&context)?;
    let hub = yh_filemanager_vfs_storage_hub::vfs::hub::get_vfs_storage_hub().ok_or_else(|| {
        file_manager_data_access_error("VFS storage hub is not initialized", &context)
    })?;
    let cleaned = yh_filemanager_vfs_storage_hub::vfs::maintenance::VfsMaintenanceService::cleanup_expired_trash(Arc::clone(hub))
        .await
        .map_err(|e| file_manager_data_access_error(e.to_string(), &context))?;
    Ok((
        StatusCode::OK,
        AxumJson(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            serde_json::json!({ "cleaned": cleaned }),
        )),
    )
        .into_response())
}

#[utoipa::path(
    post,
    path = "/api/v1/file/admin/file-manager/wal/terminate",
    responses(
        (status = 200, description = "Successfully terminated all operations and unlocked system", body = Resp),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error")
    ),
    tag = "Admin: FileManager",
    security(("jwt" = []))
)]
pub async fn terminate_wal(
    Extension(wal_manager): Extension<Arc<VfsWalManager>>,
    Extension(task_manager): Extension<Arc<BackgroundTaskManager>>,
    Extension(journal_logger): Extension<Arc<JournalLogger>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    require_admin(&context)?;

    let tasks_affected = match yh_task_registry::entity::Entity::delete_many()
        .exec(task_manager.get_db())
        .await
    {
        Ok(res) => res.rows_affected,
        Err(e) => {
            return Err(file_manager_data_access_error(e.to_string(), &context));
        }
    };

    let wal_affected = match wal_manager.revoke_all().await {
        Ok(count) => count,
        Err(e) => {
            return Err(file_manager_data_access_error(e.to_string(), &context));
        }
    };

    vfs::clear_all_maintenance();

    journal_logger
        .log_event(yh_journal_log::LogEvent {
            user_id: "admin_system".into(),
            journal_type: JournalType::System,
            action: "ADMIN:TERMINATE_ALL_TASKS".into(),
            src: format!(
                "Manual override: cleared {} tasks and {} WAL entries",
                tasks_affected, wal_affected
            )
            .into(),
            dst: None,
            success: true,
            error: None,
        })
        .await;
    yh_console_log::yhlog(
        "warn",
        &format!(
            "Administrator PERFORMED EMERGENCY UNLOCK. Tasks: {}, WAL: {}",
            tasks_affected, wal_affected
        ),
    );
    Ok((
        StatusCode::OK,
        AxumJson(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            tasks_affected + wal_affected,
        )),
    )
        .into_response())
}

#[utoipa::path(
    get,
    path = "/api/v1/file/admin/file-manager/wal/issues",
    params(WalIssueListQuery),
    responses(
        (status = 200, description = "Active WAL issue entries", body = Resp),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error")
    ),
    tag = "Admin: FileManager",
    security(("jwt" = []))
)]
pub async fn list_wal_issues(
    Extension(wal_manager): Extension<Arc<VfsWalManager>>,
    Query(query): Query<WalIssueListQuery>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    require_admin(&context)?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 200);
    let scope = query.scope.unwrap_or_else(|| "issues".to_string());
    let status = query.status.unwrap_or_else(|| "all".to_string());
    let user_id_filter = query.user_id.filter(|value| !value.trim().is_empty());
    let operation_type_filter = query
        .operation_type
        .filter(|value| !value.trim().is_empty());
    let updated_from =
        parse_optional_wal_datetime(query.updated_from.as_deref(), "updated_from", &context)?;
    let updated_to =
        parse_optional_wal_datetime(query.updated_to.as_deref(), "updated_to", &context)?;
    let result = wal_manager
        .list_issue_records_paginated(
            page,
            page_size,
            WalQueryFilters {
                scope: Some(scope.as_str()),
                status: Some(status.as_str()),
                user_id: user_id_filter.as_deref(),
                operation_type: operation_type_filter.as_deref(),
                updated_from,
                updated_to,
            },
        )
        .await
        .map_err(|e| file_manager_data_access_error(e.to_string(), &context))?;
    let payload = WalIssueListResponse {
        items: result.items.into_iter().map(Into::into).collect(),
        total: result.total,
        page: result.page,
        page_size: result.page_size,
        scope,
        status,
        user_id: user_id_filter,
        operation_type: operation_type_filter,
        updated_from: query.updated_from,
        updated_to: query.updated_to,
    };
    Ok((
        StatusCode::OK,
        AxumJson(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            payload,
        )),
    )
        .into_response())
}

#[utoipa::path(
    get,
    path = "/api/v1/file/admin/file-manager/wal/export",
    params(WalIssueListQuery),
    responses(
        (status = 200, description = "Export filtered WAL rows as JSON"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error")
    ),
    tag = "Admin: FileManager",
    security(("jwt" = []))
)]
pub async fn export_wal_records(
    Extension(wal_manager): Extension<Arc<VfsWalManager>>,
    Query(query): Query<WalIssueListQuery>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    require_admin(&context)?;
    let scope = query.scope.unwrap_or_else(|| "history".to_string());
    let status = query.status.unwrap_or_else(|| "all".to_string());
    let user_id_filter = query.user_id.filter(|value| !value.trim().is_empty());
    let operation_type_filter = query
        .operation_type
        .filter(|value| !value.trim().is_empty());
    let updated_from =
        parse_optional_wal_datetime(query.updated_from.as_deref(), "updated_from", &context)?;
    let updated_to =
        parse_optional_wal_datetime(query.updated_to.as_deref(), "updated_to", &context)?;
    let rows = wal_manager
        .list_issue_records_filtered(
            WalQueryFilters {
                scope: Some(scope.as_str()),
                status: Some(status.as_str()),
                user_id: user_id_filter.as_deref(),
                operation_type: operation_type_filter.as_deref(),
                updated_from,
                updated_to,
            },
            None,
        )
        .await
        .map_err(|e| file_manager_data_access_error(e.to_string(), &context))?;
    let payload = WalIssueExportResponse {
        exported_at: chrono::Utc::now().to_rfc3339(),
        scope,
        status,
        user_id: user_id_filter,
        operation_type: operation_type_filter,
        updated_from: query.updated_from,
        updated_to: query.updated_to,
        total: rows.len(),
        items: rows.into_iter().map(Into::into).collect(),
    };
    let body = serde_json::to_vec_pretty(&payload)
        .map_err(|e| serialization_error(e.to_string(), &context))?;
    let filename = format!(
        "fileuni-wal-{}-{}.json",
        payload.scope,
        chrono::Utc::now().format("%Y%m%d-%H%M%S")
    );
    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json; charset=utf-8");
    if let Some(content_disposition) =
        build_content_disposition_value("attachment", filename.as_str(), "fileuni-wal.json")
    {
        builder = builder.header(header::CONTENT_DISPOSITION, content_disposition);
    }
    let response = builder
        .body(Body::from(body))
        .map_err(|e| serialization_error(e.to_string(), &context))?;
    Ok(response)
}

#[utoipa::path(
    get,
    path = "/api/v1/file/admin/file-manager/wal/{id}/diagnostics",
    params(("id" = i64, Path, description = "WAL log ID")),
    responses(
        (status = 200, description = "WAL diagnostics", body = Resp),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "WAL issue not found"),
        (status = 500, description = "Internal server error")
    ),
    tag = "Admin: FileManager",
    security(("jwt" = []))
)]
pub async fn diagnose_wal_issue(
    Extension(wal_manager): Extension<Arc<VfsWalManager>>,
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    require_admin(&context)?;
    let issue =
        get_wal_issue_or_not_found(wal_manager.as_ref(), id, "WAL issue not found", &context)
            .await?;
    let operation: WalOperation = serde_json::from_str(&issue.operation_data)
        .map_err(|e| serialization_error(e.to_string(), &context))?;
    let pool = service
        .storage_hub
        .route_for_user(service.db.as_ref(), &issue.user_id, "100")
        .await
        .map_err(|e| file_manager_data_access_error(e.to_string(), &context))?;
    let index_service = FileIndexService::new(Arc::clone(&service.db));
    let diagnostics = build_wal_diagnostics(&pool, &index_service, &issue.user_id, &operation)
        .await
        .map_err(|e| file_manager_data_access_error(e, &context))?;
    let recommended_actions = recommend_wal_actions(&issue, &diagnostics);
    let payload = WalIssueDiagnosticsResponse {
        issue: issue.into(),
        diagnostics,
        recommended_actions,
    };
    Ok((
        StatusCode::OK,
        AxumJson(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            payload,
        )),
    )
        .into_response())
}

#[utoipa::path(
    post,
    path = "/api/v1/file/admin/file-manager/wal/replay-batch",
    request_body = WalIssueBatchReplayRequest,
    responses(
        (status = 200, description = "WAL issue batch replay finished", body = Resp),
        (status = 400, description = "Bad request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error")
    ),
    tag = "Admin: FileManager",
    security(("jwt" = []))
)]
pub async fn replay_wal_issue_batch(
    Extension(wal_manager): Extension<Arc<VfsWalManager>>,
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(body): AxumJson<WalIssueBatchReplayRequest>,
) -> Result<Response, AppError> {
    require_admin(&context)?;
    let ids = normalized_wal_ids_or_bad_request(body.ids, &context)?;
    let mut items = Vec::with_capacity(ids.len());
    let mut succeeded = 0usize;
    for id in ids {
        match wal_manager
            .replay_issue(id, Arc::clone(&service.storage_hub))
            .await
        {
            Ok(_) => {
                succeeded += 1;
                items.push(
                    build_wal_batch_success_item(
                        wal_manager.as_ref(),
                        id,
                        "WAL issue not found after replay",
                        &context,
                    )
                    .await?,
                );
            }
            Err(err) => items.push(build_batch_action_item(id, None, Some(err.to_string()))),
        }
    }
    let payload = WalIssueBatchActionResponse {
        total: items.len(),
        succeeded,
        failed: items.len().saturating_sub(succeeded),
        items,
    };
    Ok((
        StatusCode::OK,
        AxumJson(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            payload,
        )),
    )
        .into_response())
}

#[utoipa::path(
    post,
    path = "/api/v1/file/admin/file-manager/wal/{id}/replay",
    params(("id" = i64, Path, description = "WAL log ID")),
    responses(
        (status = 200, description = "WAL issue replayed", body = Resp),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "WAL issue not found"),
        (status = 500, description = "Internal server error")
    ),
    tag = "Admin: FileManager",
    security(("jwt" = []))
)]
pub async fn replay_wal_issue(
    Extension(wal_manager): Extension<Arc<VfsWalManager>>,
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    require_admin(&context)?;
    wal_manager
        .replay_issue(id, Arc::clone(&service.storage_hub))
        .await
        .map_err(|e| wal_issue_operation_error(e.to_string(), &context))?;
    let issue = get_wal_issue_or_not_found(
        wal_manager.as_ref(),
        id,
        "WAL issue not found after replay",
        &context,
    )
    .await?;
    let payload = WalIssueActionResponse {
        id: issue.id,
        status: issue.status,
        failure_reason: issue.failure_reason,
    };
    Ok((
        StatusCode::OK,
        AxumJson(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            payload,
        )),
    )
        .into_response())
}

#[utoipa::path(
    post,
    path = "/api/v1/file/admin/file-manager/wal/{id}/mark-handled",
    params(("id" = i64, Path, description = "WAL log ID")),
    request_body = WalIssueMarkHandledRequest,
    responses(
        (status = 200, description = "WAL issue marked handled", body = Resp),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "WAL issue not found"),
        (status = 500, description = "Internal server error")
    ),
    tag = "Admin: FileManager",
    security(("jwt" = []))
)]
pub async fn mark_wal_issue_handled(
    Extension(wal_manager): Extension<Arc<VfsWalManager>>,
    Extension(context): Extension<RequestContext>,
    Path(id): Path<i64>,
    AxumJson(body): AxumJson<WalIssueMarkHandledRequest>,
) -> Result<Response, AppError> {
    require_admin(&context)?;
    wal_manager
        .mark_issue_handled(id, body.note.as_deref())
        .await
        .map_err(|e| wal_issue_operation_error(e.to_string(), &context))?;
    let issue = get_wal_issue_or_not_found(
        wal_manager.as_ref(),
        id,
        "WAL issue not found after mark handled",
        &context,
    )
    .await?;
    let payload = WalIssueActionResponse {
        id: issue.id,
        status: issue.status,
        failure_reason: issue.failure_reason,
    };
    Ok((
        StatusCode::OK,
        AxumJson(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            payload,
        )),
    )
        .into_response())
}

#[utoipa::path(
    post,
    path = "/api/v1/file/admin/file-manager/wal/mark-handled-batch",
    request_body = WalIssueBatchMarkHandledRequest,
    responses(
        (status = 200, description = "WAL issue batch marked handled", body = Resp),
        (status = 400, description = "Bad request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error")
    ),
    tag = "Admin: FileManager",
    security(("jwt" = []))
)]
pub async fn mark_wal_issue_handled_batch(
    Extension(wal_manager): Extension<Arc<VfsWalManager>>,
    Extension(context): Extension<RequestContext>,
    AxumJson(body): AxumJson<WalIssueBatchMarkHandledRequest>,
) -> Result<Response, AppError> {
    require_admin(&context)?;
    let ids = normalized_wal_ids_or_bad_request(body.ids, &context)?;
    let mut items = Vec::with_capacity(ids.len());
    let mut succeeded = 0usize;
    for id in ids {
        match wal_manager
            .mark_issue_handled(id, body.note.as_deref())
            .await
        {
            Ok(_) => {
                succeeded += 1;
                items.push(
                    build_wal_batch_success_item(
                        wal_manager.as_ref(),
                        id,
                        "WAL issue not found after mark handled",
                        &context,
                    )
                    .await?,
                );
            }
            Err(err) => items.push(build_batch_action_item(id, None, Some(err.to_string()))),
        }
    }
    let payload = WalIssueBatchActionResponse {
        total: items.len(),
        succeeded,
        failed: items.len().saturating_sub(succeeded),
        items,
    };
    Ok((
        StatusCode::OK,
        AxumJson(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            payload,
        )),
    )
        .into_response())
}

fn normalize_wal_ids(ids: Vec<i64>) -> Option<Vec<i64>> {
    let mut ids: Vec<i64> = ids.into_iter().filter(|id| *id > 0).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() { None } else { Some(ids) }
}

fn build_batch_action_item(
    id: i64,
    issue: Option<WalIssueRecord>,
    error: Option<String>,
) -> WalIssueBatchActionItemResponse {
    if let Some(issue) = issue {
        WalIssueBatchActionItemResponse {
            id,
            success: error.is_none(),
            status: Some(issue.status),
            failure_reason: issue.failure_reason,
            error,
        }
    } else {
        WalIssueBatchActionItemResponse {
            id,
            success: false,
            status: None,
            failure_reason: None,
            error,
        }
    }
}

fn parse_optional_wal_datetime(
    raw: Option<&str>,
    field: &str,
    context: &RequestContext,
) -> Result<Option<chrono::DateTime<chrono::Utc>>, AppError> {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };

    if let Ok(value) = chrono::DateTime::parse_from_rfc3339(raw) {
        return Ok(Some(value.with_timezone(&chrono::Utc)));
    }

    if let Ok(value) = chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M") {
        return Ok(Some(
            chrono::DateTime::<chrono::Utc>::from_naive_utc_and_offset(value, chrono::Utc),
        ));
    }

    Err(app_error_with_context(
        ErrorCode::InvalidParameter,
        format!("{} must be RFC3339 or datetime-local", field),
        context,
    ))
}

fn wal_operation_paths(operation: &WalOperation) -> Vec<(&'static str, &str)> {
    match operation {
        WalOperation::Write { path, .. } => vec![("target", path.as_str())],
        WalOperation::Delete { path } => vec![("target", path.as_str())],
        WalOperation::Copy { src, dst, .. } => {
            vec![("source", src.as_str()), ("destination", dst.as_str())]
        }
        WalOperation::Move { src, dst } => {
            vec![("source", src.as_str()), ("destination", dst.as_str())]
        }
        WalOperation::Rename { old_path, new_path } => vec![
            ("source", old_path.as_str()),
            ("destination", new_path.as_str()),
        ],
        WalOperation::MoveToTrash { path, trash_path } => {
            vec![("source", path.as_str()), ("trash", trash_path.as_str())]
        }
        WalOperation::CreateDir { path } => vec![("directory", path.as_str())],
        WalOperation::RestoreTrash {
            trash_path,
            original_path,
        } => vec![
            ("trash", trash_path.as_str()),
            ("original", original_path.as_str()),
        ],
    }
}

fn logical_to_physical_path(user_id: &str, logical_path: &str) -> String {
    let logical_path = logical_path.trim_start_matches('/');
    let mut physical_path = String::with_capacity(user_id.len() + 1 + logical_path.len());
    physical_path.push_str(user_id);
    physical_path.push('/');
    physical_path.push_str(logical_path);
    physical_path
}

async fn build_wal_diagnostics(
    pool: &Arc<yh_filemanager_vfs_storage_hub::vfs::pool::VfsPool>,
    index_service: &FileIndexService,
    user_id: &str,
    operation: &WalOperation,
) -> Result<Vec<WalPathDiagnosticResponse>, String> {
    let path_pairs = wal_operation_paths(operation);
    let mut diagnostics = Vec::with_capacity(path_pairs.len());

    for (role, logical_path) in path_pairs {
        let index_row = index_service
            .get_file_metadata(user_id, logical_path)
            .await
            .map_err(|e| e.to_string())?;
        let physical_path = index_row
            .as_ref()
            .and_then(|row| row.backend_key.clone())
            .unwrap_or_else(|| logical_to_physical_path(user_id, logical_path));
        let (physical, physical_meta) = match pool.exists(&physical_path).await {
            Ok(true) => match pool.stat(&physical_path).await {
                Ok(info) => {
                    let modified_at = info.modified.map(|value| value.to_rfc3339());
                    (
                        WalPathPhysicalStateResponse {
                            exists: true,
                            path: physical_path.clone(),
                            is_dir: Some(info.is_dir),
                            size: Some(info.size),
                            modified_at,
                            error: None,
                        },
                        Some(info),
                    )
                }
                Err(err) => (
                    WalPathPhysicalStateResponse {
                        exists: true,
                        path: physical_path.clone(),
                        is_dir: None,
                        size: None,
                        modified_at: None,
                        error: Some(err.to_string()),
                    },
                    None,
                ),
            },
            Ok(false) => (
                WalPathPhysicalStateResponse {
                    exists: false,
                    path: physical_path.clone(),
                    is_dir: None,
                    size: None,
                    modified_at: None,
                    error: None,
                },
                None,
            ),
            Err(err) => (
                WalPathPhysicalStateResponse {
                    exists: false,
                    path: physical_path.clone(),
                    is_dir: None,
                    size: None,
                    modified_at: None,
                    error: Some(err.to_string()),
                },
                None,
            ),
        };

        let index = if let Some(row) = &index_row {
            WalPathIndexStateResponse {
                exists: true,
                path: row.path.clone(),
                is_dir: Some(row.is_dir),
                size: Some(row.size),
                physical_size: row.physical_size,
                storage_id: row.storage_id.clone(),
                backend_type: row.backend_type.clone(),
                backend_key: row.backend_key.clone(),
                protected_meta: row.protected_meta.clone(),
                trashed_at: row
                    .file_trashed_at
                    .map(|value| chrono::DateTime::<chrono::Utc>::from(value).to_rfc3339()),
                original_path: row.original_path.clone(),
            }
        } else {
            WalPathIndexStateResponse {
                exists: false,
                path: logical_path.to_owned(),
                is_dir: None,
                size: None,
                physical_size: None,
                storage_id: None,
                backend_type: None,
                backend_key: None,
                protected_meta: None,
                trashed_at: None,
                original_path: None,
            }
        };

        let mut mismatch_flags = Vec::with_capacity(5);
        if physical.exists && !index.exists {
            mismatch_flags.push("index_missing".to_string());
        }
        if !physical.exists && index.exists {
            mismatch_flags.push("physical_missing".to_string());
        }
        if let Some(row) = index_row.as_ref()
            && row.protected_meta.is_some()
        {
            if row.backend_key.as_deref().is_none_or(str::is_empty) {
                mismatch_flags.push("protected_backend_key_missing".to_string());
            }
            if row.physical_size.is_none() {
                mismatch_flags.push("protected_physical_size_missing".to_string());
            }
        }
        if let (Some(meta), Some(row)) = (physical_meta.as_ref(), index_row.as_ref()) {
            if meta.is_dir != row.is_dir {
                mismatch_flags.push("kind_mismatch".to_string());
            }
            if !meta.is_dir && meta.size as i64 != row.physical_size.unwrap_or(row.size) {
                mismatch_flags.push("size_mismatch".to_string());
            }
            if row.protected_meta.is_none()
                && row.backend_key.as_deref() != Some(physical_path.as_str())
            {
                mismatch_flags.push("backend_key_mismatch".to_string());
            }
        }
        if role == "trash" {
            if index.exists && index.trashed_at.is_none() {
                mismatch_flags.push("trash_flag_missing".to_string());
            }
            if index.exists && index.original_path.is_none() {
                mismatch_flags.push("original_path_missing".to_string());
            }
        }
        if (role == "original" || role == "destination" || role == "target")
            && index.exists
            && index.trashed_at.is_some()
        {
            mismatch_flags.push("still_marked_trashed".to_string());
        }

        diagnostics.push(WalPathDiagnosticResponse {
            role: role.to_owned(),
            logical_path: logical_path.to_owned(),
            physical_path,
            physical,
            index,
            mismatch_flags,
        });
    }

    Ok(diagnostics)
}

fn recommend_wal_actions(
    issue: &WalIssueRecord,
    diagnostics: &[WalPathDiagnosticResponse],
) -> Vec<WalRecommendedActionResponse> {
    let mut actions = Vec::new();
    let mut seen = std::collections::HashSet::new();

    let all_signals: Vec<String> = diagnostics
        .iter()
        .flat_map(|item| item.mismatch_flags.iter().cloned())
        .collect();
    let any_physical_error = diagnostics.iter().any(|item| {
        item.physical
            .error
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty())
    });
    let any_physical_conflict = diagnostics.iter().any(|item| {
        item.mismatch_flags.iter().any(|flag| {
            matches!(
                flag.as_str(),
                "physical_missing" | "kind_mismatch" | "size_mismatch"
            )
        })
    });
    let any_metadata_only_mismatch = diagnostics.iter().any(|item| {
        item.mismatch_flags.iter().any(|flag| {
            matches!(
                flag.as_str(),
                "index_missing"
                    | "backend_key_mismatch"
                    | "protected_backend_key_missing"
                    | "protected_physical_size_missing"
                    | "trash_flag_missing"
                    | "original_path_missing"
                    | "still_marked_trashed"
            )
        })
    });
    let protected_manual_repair_required = issue
        .failure_reason
        .as_deref()
        .is_some_and(|reason| reason.contains("manual backend_key repair"));
    let is_active_issue = !matches!(
        issue.status.trim().to_ascii_lowercase().as_str(),
        "completed"
    );

    if any_physical_error {
        push_recommended_action(
            &mut actions,
            &mut seen,
            "inspect_backend",
            "physical_error_detected",
            diagnostics
                .iter()
                .filter_map(|item| item.physical.error.as_ref().map(|_| item.role.clone()))
                .collect(),
        );
    }

    if protected_manual_repair_required {
        push_recommended_action(
            &mut actions,
            &mut seen,
            "manual_review_required",
            "protected_backend_key_rebind_required",
            vec!["protected_backend_key_missing".to_string()],
        );
    }

    if any_physical_conflict {
        push_recommended_action(
            &mut actions,
            &mut seen,
            "manual_repair_then_replay",
            "physical_state_conflict",
            all_signals
                .iter()
                .filter(|flag| {
                    matches!(
                        flag.as_str(),
                        "physical_missing" | "kind_mismatch" | "size_mismatch"
                    )
                })
                .cloned()
                .collect(),
        );
    } else if any_metadata_only_mismatch {
        push_recommended_action(
            &mut actions,
            &mut seen,
            "replay",
            "metadata_only_mismatch",
            all_signals
                .iter()
                .filter(|flag| {
                    matches!(
                        flag.as_str(),
                        "index_missing"
                            | "backend_key_mismatch"
                            | "protected_backend_key_missing"
                            | "protected_physical_size_missing"
                            | "trash_flag_missing"
                            | "original_path_missing"
                            | "still_marked_trashed"
                    )
                })
                .cloned()
                .collect(),
        );
    }

    if !any_physical_error && all_signals.is_empty() {
        if is_active_issue {
            push_recommended_action(
                &mut actions,
                &mut seen,
                "mark_handled",
                "state_already_converged",
                Vec::new(),
            );
        } else {
            push_recommended_action(
                &mut actions,
                &mut seen,
                "no_action_required",
                "already_consistent",
                Vec::new(),
            );
        }
    }

    if actions.is_empty() {
        push_recommended_action(
            &mut actions,
            &mut seen,
            "manual_review_required",
            "mixed_state_requires_review",
            all_signals,
        );
    }

    actions
}

fn push_recommended_action(
    actions: &mut Vec<WalRecommendedActionResponse>,
    seen: &mut std::collections::HashSet<&'static str>,
    action: &'static str,
    reason_code: &'static str,
    signals: Vec<String>,
) {
    if seen.insert(action) {
        actions.push(WalRecommendedActionResponse {
            action: action.to_string(),
            reason_code: reason_code.to_string(),
            signals,
        });
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/file/task/{id}",
    params(
        ("id" = uuid::Uuid, Path, description = "Task ID")
    ),
    responses(
        (status = 200, description = "Task found", body = Resp),
        (status = 404, description = "Task not found"),
        (status = 500, description = "Internal server error")
    ),
    tag = "FileManager: Task",
    security(("jwt" = []))
)]
pub async fn get_task_status(
    Extension(task_manager): Extension<Arc<BackgroundTaskManager>>,
    Extension(context): Extension<RequestContext>,
    axum::extract::Path(id): axum::extract::Path<uuid::Uuid>,
) -> Result<Response, AppError> {
    let user_info = super::common::get_user_info(&context)?;
    let task = get_visible_task_or_error(
        task_manager.as_ref(),
        id,
        user_info.user_id.as_ref(),
        user_info.role_id,
        &context,
    )
    .await?;
    Ok((
        StatusCode::OK,
        AxumJson(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            task,
        )),
    )
        .into_response())
}


#[utoipa::path(
    get,
    path = "/api/v1/file/task/{id}/events",
    params(
        ("id" = uuid::Uuid, Path, description = "Task ID")
    ),
    responses(
        (status = 200, description = "SSE stream: initial snapshot + incremental task updates"),
        (status = 404, description = "Task not found"),
        (status = 403, description = "Permission denied")
    ),
    tag = "FileManager: Task",
    security(("jwt" = []))
)]
pub async fn watch_task_events(
    Extension(task_manager): Extension<Arc<BackgroundTaskManager>>,
    Extension(context): Extension<RequestContext>,
    axum::extract::Path(id): axum::extract::Path<uuid::Uuid>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, AppError> {
    let user_info = super::common::get_user_info(&context)?;
    let task = get_visible_task_or_error(
        task_manager.as_ref(),
        id,
        user_info.user_id.as_ref(),
        user_info.role_id,
        &context,
    )
    .await?;

    let snapshot_json = serde_json::to_string(&task).map_err(|e| {
        app_error_with_context(ErrorCode::SerializationFailed, e.to_string(), &context)
    })?;

    let done_after_snapshot = matches!(task.status.as_str(), "success" | "failed" | "interrupted");
    let rx = task_manager.subscribe_task_events();

    struct TaskSseState {
        task_id: uuid::Uuid,
        rx: tokio::sync::broadcast::Receiver<yh_task_registry::TaskUpdateEvent>,
        sent_snapshot: bool,
        snapshot_json: String,
        last_status: String,
        done: bool,
    }

    let init_state = TaskSseState {
        task_id: id,
        rx,
        sent_snapshot: false,
        snapshot_json,
        last_status: task.status,
        done: done_after_snapshot,
    };

    let stream = unfold(init_state, |mut state| async move {
        if state.done && state.sent_snapshot {
            return None;
        }

        if !state.sent_snapshot {
            state.sent_snapshot = true;
            let snapshot_json = std::mem::take(&mut state.snapshot_json);
            let evt = Event::default().event("snapshot").data(snapshot_json);
            return Some((Ok(evt), state));
        }

        loop {
            match state.rx.recv().await {
                Ok(update) => {
                    if update.id != state.task_id {
                        continue;
                    }
                    if let Some(status) = update.status.as_deref() {
                        state.last_status = status.to_string();
                    }

                    let json = match serde_json::to_string(&update) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    let evt = Event::default().event("update").data(json);

                    if matches!(
                        state.last_status.as_str(),
                        "success" | "failed" | "interrupted"
                    ) {
                        state.done = true;
                    }
                    return Some((Ok(evt), state));
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {

                    let evt = Event::default().event("resync").data("lagged");
                    return Some((Ok(evt), state));
                }
            }
        }
    });

    Ok(Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keep-alive"),
    ))
}


#[utoipa::path(
    get,
    path = "/api/v1/file/task/{id}/statistics",
    params(
        ("id" = uuid::Uuid, Path, description = "Task ID")
    ),
    responses(
        (status = 200, description = "Statistics retrieved successfully", body = Resp),
        (status = 404, description = "Task not found"),
        (status = 500, description = "Internal server error")
    ),
    tag = "FileManager: Task",
    security(("jwt" = []))
)]
pub async fn get_batch_statistics(
    Extension(task_manager): Extension<Arc<BackgroundTaskManager>>,
    Extension(context): Extension<RequestContext>,
    axum::extract::Path(id): axum::extract::Path<uuid::Uuid>,
) -> Result<Response, AppError> {
    let user_info = super::common::get_user_info(&context)?;
    match task_manager
        .get_batch_statistics_scoped(id, &user_info.user_id)
        .await
    {
        Ok(stats) => Ok((
            StatusCode::OK,
            AxumJson(Resp::ok_with_data(
                context.request_id,
                context.client_ip,
                stats,
            )),
        )
            .into_response()),
        Err(e) => {
            let err_msg = e.to_string();
            let code = task_access_error_code(&err_msg);
            Err(AppError::new(
                code,
                err_msg,
                context.request_id,
                context.client_ip,
            ))
        }
    }
}


#[utoipa::path(
    post,
    path = "/api/v1/file/admin/file-manager/task/{id}/continue",
    params(
        ("id" = uuid::Uuid, Path, description = "Task ID")
    ),
    responses(
        (status = 200, description = "Continue operation started", body = Resp,
            example = json!({
                "code": 200,
                "request_id": "req-123",
                "client_ip": "127.0.0.1",
                "message": "Continue operation started",
                "data": {
                    "new_task_id": "550e8400-e29b-41d4-a716-446655440002",
                    "retry_count": 5
                }
            })
        ),
        (status = 400, description = "Task cannot be continued", body = Resp,
            example = json!({
                "code": 400,
                "request_id": "req-123",
                "client_ip": "127.0.0.1",
                "message": "Task cannot be continued: no failed items found",
                "data": null
            })
        ),
        (status = 404, description = "Task not found", body = Resp,
            example = json!({
                "code": 404,
                "request_id": "req-123",
                "client_ip": "127.0.0.1",
                "message": "Task not found",
                "data": null
            })
        ),
        (status = 500, description = "Internal server error", body = Resp,
            example = json!({
                "code": 500,
                "request_id": "req-123",
                "client_ip": "127.0.0.1",
                "message": "Internal server error",
                "data": null
            })
        )
    ),
    tag = "System",
    security(("jwt" = []))
)]
pub async fn continue_batch_operation(
    Extension(task_manager): Extension<Arc<BackgroundTaskManager>>,
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    axum::extract::Path(id): axum::extract::Path<uuid::Uuid>,
) -> Result<Response, AppError> {
    let user_info = super::common::get_user_info(&context)?;
    let task = task_manager
        .get_task(id)
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::TaskExecutionFailed,
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?
        .ok_or_else(|| {
            AppError::new(
                ErrorCode::TaskNotFound,
                "Task not found",
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
    if task.user_id != *user_info.user_id && user_info.role_id != 0 {
        return Err(AppError::new(
            ErrorCode::PermissionDenied,
            "Access denied to this task",
            context.request_id,
            context.client_ip,
        ));
    }
    if task.status != "failed" && task.status != "interrupted" {
        return Err(AppError::new(
            ErrorCode::InvalidParameter,
            "Task cannot be continued unless status is failed or interrupted",
            context.request_id,
            context.client_ip,
        ));
    }
    let logs = task_manager
        .get_batch_logs_scoped(id, &user_info.user_id)
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::TaskExecutionFailed,
                e,
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
    let retry_paths: Vec<String> = logs
        .into_iter()
        .filter(|log| log.status == "failed")
        .map(|log| log.file_path)
        .collect();
    let retry_count = retry_paths.len();
    if retry_paths.is_empty() {
        return Err(AppError::new(
            ErrorCode::InvalidParameter,
            "Task cannot be continued: no failed items found",
            context.request_id,
            context.client_ip,
        ));
    }
    let payload: serde_json::Value = serde_json::from_str(&task.payload).map_err(|e| {
        AppError::new(
            ErrorCode::InvalidParameter,
            format!("Invalid task payload: {}", e),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    let continue_result = match task.task_type.as_str() {
        "batch_move" => {
            let target = payload
                .get("dst_dir")
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    AppError::new(
                        ErrorCode::MissingRequiredConfig,
                        "Missing dst_dir in task payload",
                        context.request_id.to_owned(),
                        context.client_ip.to_owned(),
                    )
                })?;
            service
                .batch_move(&context, retry_paths, target)
                .await
                .map_err(|e| {
                    app_error_with_context(ErrorCode::TaskExecutionFailed, e.to_string(), &context)
                })?
        }
        "batch_copy" => {
            let target = payload
                .get("dst_dir")
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    AppError::new(
                        ErrorCode::MissingRequiredConfig,
                        "Missing dst_dir in task payload",
                        context.request_id.to_owned(),
                        context.client_ip.to_owned(),
                    )
                })?;
            service
                .batch_copy(&context, retry_paths, target)
                .await
                .map_err(|e| {
                    app_error_with_context(ErrorCode::TaskExecutionFailed, e.to_string(), &context)
                })?
        }
        "batch_delete" => service
            .batch_delete(&context, retry_paths)
            .await
            .map_err(|e| {
                app_error_with_context(ErrorCode::TaskExecutionFailed, e.to_string(), &context)
            })?,
        "batch_compress" | "compress" => {
            let archive_name = payload
                .get("archive_name")
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    AppError::new(
                        ErrorCode::MissingRequiredConfig,
                        "Missing archive_name in task payload",
                        context.request_id.to_owned(),
                        context.client_ip.to_owned(),
                    )
                })?;
            let options = payload
                .get("options")
                .cloned()
                .ok_or_else(|| {
                    AppError::new(
                        ErrorCode::MissingRequiredConfig,
                        "Missing options in task payload",
                        context.request_id.to_owned(),
                        context.client_ip.to_owned(),
                    )
                })
                .and_then(|value| {
                    serde_json::from_value::<
                        yh_filemanager_vfs_storage_hub::utils::CompressionOptions,
                    >(value)
                    .map_err(|e| {
                        AppError::new(
                            ErrorCode::InvalidParameter,
                            format!("Invalid compression options in task payload: {}", e),
                            context.request_id.to_owned(),
                            context.client_ip.to_owned(),
                        )
                    })
                })?;
            let delete_source = payload
                .get("delete_source")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let storage = service.get_storage_for_user(&context).await.map_err(|e| {
                app_error_with_context(ErrorCode::TaskExecutionFailed, e.to_string(), &context)
            })?;
            let task_id = storage
                .submit_batch_compress(
                    retry_paths,
                    archive_name.to_string(),
                    options,
                    delete_source,
                )
                .await
                .map_err(|e| {
                    app_error_with_context(ErrorCode::TaskExecutionFailed, e.to_string(), &context)
                })?;
            crate::services::types::FileOperationResponse {
                success: true,
                message: format!("Batch compression task '{}' queued.", task_id),
                data: Some(serde_json::json!({ "task_id": task_id, "target_path": archive_name })),
            }
        }
        "batch_decompress" | "decompress" => {
            let output_dir = payload
                .get("output_dir")
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    AppError::new(
                        ErrorCode::MissingRequiredConfig,
                        "Missing output_dir in task payload",
                        context.request_id.to_owned(),
                        context.client_ip.to_owned(),
                    )
                })?;
            let options = payload
                .get("options")
                .cloned()
                .ok_or_else(|| {
                    AppError::new(
                        ErrorCode::MissingRequiredConfig,
                        "Missing options in task payload",
                        context.request_id.to_owned(),
                        context.client_ip.to_owned(),
                    )
                })
                .and_then(|value| {
                    serde_json::from_value::<
                        yh_filemanager_vfs_storage_hub::utils::DecompressionOptions,
                    >(value)
                    .map_err(|e| {
                        AppError::new(
                            ErrorCode::InvalidParameter,
                            format!("Invalid decompression options in task payload: {}", e),
                            context.request_id.to_owned(),
                            context.client_ip.to_owned(),
                        )
                    })
                })?;
            let delete_archive = payload
                .get("delete_archive")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let storage = service.get_storage_for_user(&context).await.map_err(|e| {
                app_error_with_context(ErrorCode::TaskExecutionFailed, e.to_string(), &context)
            })?;
            let task_id = storage
                .submit_batch_decompress(
                    retry_paths,
                    output_dir.to_string(),
                    options,
                    delete_archive,
                )
                .await
                .map_err(|e| {
                    app_error_with_context(ErrorCode::TaskExecutionFailed, e.to_string(), &context)
                })?;
            crate::services::types::FileOperationResponse {
                success: true,
                message: format!("Batch decompression task '{}' queued.", task_id),
                data: Some(serde_json::json!({ "task_id": task_id, "output_dir": output_dir })),
            }
        }
        _ => {
            return Err(AppError::new(
                ErrorCode::BadRequest,
                format!("Task type '{}' does not support continue", task.task_type),
                context.request_id,
                context.client_ip,
            ));
        }
    };
    let new_task_id = continue_result
        .data
        .as_ref()
        .and_then(|v| v.get("task_id"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            app_error_with_context(
                ErrorCode::TaskExecutionFailed,
                "Continue operation did not produce task_id",
                &context,
            )
        })?
        .to_owned();
    let data = serde_json::json!({
        "new_task_id": new_task_id,
        "retry_count": retry_count
    });
    Ok((
        StatusCode::OK,
        AxumJson(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            data,
        )),
    )
        .into_response())
}

#[utoipa::path(
    get,
    path = "/api/v1/file/task/{id}/export",
    params(
        ("id" = uuid::Uuid, Path, description = "Task ID")
    ),
    responses(
        (status = 200, description = "Report exported"),
        (status = 404, description = "Task not found")
    ),
    tag = "FileManager: Task",
    security(("jwt" = []))
)]
pub async fn export_batch_report(
    Extension(task_manager): Extension<Arc<BackgroundTaskManager>>,
    Extension(context): Extension<RequestContext>,
    axum::extract::Path(id): axum::extract::Path<uuid::Uuid>,
) -> Result<Response, AppError> {
    let user_info = super::common::get_user_info(&context)?;
    match task_manager
        .get_batch_logs_scoped(id, &user_info.user_id)
        .await
    {
        Ok(logs) => {
            let json_content = serde_json::to_string_pretty(&logs)
                .map_err(|e| serialization_error(e.to_string(), &context))?;
            Ok((
                StatusCode::OK,
                [
                    ("Content-Type", "application/json"),
                    (
                        "Content-Disposition",
                        &format!("attachment; filename=batch_report_{}.json", id),
                    ),
                ],
                json_content,
            )
                .into_response())
        }
        Err(e) => {
            let err_msg = e.to_string();
            let code = task_access_error_code(&err_msg);
            Err(app_error_with_context(code, err_msg, &context))
        }
    }
}
