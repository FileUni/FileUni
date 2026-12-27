use crate::backup::{backup_to_local, create_backup_stream};
use crate::config::get_system_backup_config;
use crate::restore::restore_backup;
use axum::{
    body::Body,
    extract::{Extension, Multipart},
    http::{StatusCode, header},
    response::Response,
};
use sea_orm::DatabaseConnection;
use std::sync::Arc;
use utoipa::ToSchema;
use yh_config_infra::RequestContext;
use yh_response::error::ErrorCode;
use yh_response::{AppError, Resp};
#[derive(ToSchema)]
pub struct BackupUpload {
    #[schema(format = Binary)]
    pub _file: Vec<u8>,
}
#[utoipa::path(
    post,
    path = "/api/v1/admin/system/backup/export",
    responses(
        (status = 200, description = "Export system backup", body = Vec<u8>, content_type = "application/gzip")
    ),
    security(
        ("jwt" = [])
    ),
    tag = "System Backup"
)]
pub async fn export_backup(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
) -> Result<Response, AppError> {


    let bytes = create_backup_stream(&db).await.map_err(|e| {
        AppError::internal(
            e.to_string(),
            Arc::clone(&ctx.request_id),
            Arc::clone(&ctx.client_ip),
        )
    })?;
    let filename = format!(
        "backup_{}.tar.gz",
        chrono::Local::now().format("%Y%m%d%H%M%S")
    );
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/gzip")
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}\"", filename),
        )
        .body(Body::from(bytes))
        .map_err(|e| {
            AppError::internal(
                format!("Failed to build backup response: {}", e),
                Arc::clone(&ctx.request_id),
                Arc::clone(&ctx.client_ip),
            )
        })
}
#[utoipa::path(
    post,
    path = "/api/v1/admin/system/backup/run-local",
    responses(
        (status = 200, description = "Run local backup", body = Resp)
    ),
    security(
        ("jwt" = [])
    ),
    tag = "System Backup"
)]
pub async fn run_local_backup(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
) -> Result<Resp, AppError> {
    let path = backup_to_local(&db).await.map_err(|e| {
        AppError::internal(
            e.to_string(),
            Arc::clone(&ctx.request_id),
            Arc::clone(&ctx.client_ip),
        )
    })?;
    let json_value = serde_json::to_value(path.to_string_lossy().to_string()).map_err(|e| {
        AppError::internal(
            e.to_string(),
            Arc::clone(&ctx.request_id),
            Arc::clone(&ctx.client_ip),
        )
    })?;
    Ok(Resp::ok(
        Arc::clone(&ctx.request_id),
        Arc::clone(&ctx.client_ip),
        json_value,
    ))
}
#[utoipa::path(
    post,
    path = "/api/v1/admin/system/backup/import",
    request_body(content = BackupUpload, description = "Backup file", content_type = "multipart/form-data"),
    responses(
        (status = 200, description = "Import successful")
    ),
    security(
        ("jwt" = [])
    ),
    tag = "System Backup"
)]
pub async fn import_backup(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    mut multipart: Multipart,
) -> Result<Resp, AppError> {
    let config_guard = get_system_backup_config().ok_or_else(|| {
        AppError::internal(
            "Config not initialized",
            Arc::clone(&ctx.request_id),
            Arc::clone(&ctx.client_ip),
        )
    })?;
    let config = config_guard.read().await;
    let max_size = config.system_backup.get_max_backup_size_mb() * 1024 * 1024;
    while let Some(field) = multipart.next_field().await.map_err(|e| {
        AppError::new(
            ErrorCode::MultipartParseFailed,
            e.to_string(),
            Arc::clone(&ctx.request_id),
            Arc::clone(&ctx.client_ip),
        )
    })? {
        let name = field.name().ok_or_else(|| {
            AppError::new(
                ErrorCode::MultipartParseFailed,
                "Multipart field name is missing",
                Arc::clone(&ctx.request_id),
                Arc::clone(&ctx.client_ip),
            )
        })?;
        if name == "file" {
            let data = field.bytes().await.map_err(|e| {
                AppError::new(
                    ErrorCode::MultipartParseFailed,
                    e.to_string(),
                    Arc::clone(&ctx.request_id),
                    Arc::clone(&ctx.client_ip),
                )
            })?;
            if data.len() as u64 > max_size {
                return Err(AppError::new(
                    ErrorCode::RequestPayloadTooLarge,
                    format!(
                        "File too large. Max {}MB",
                        config.system_backup.get_max_backup_size_mb()
                    ),
                    Arc::clone(&ctx.request_id),
                    Arc::clone(&ctx.client_ip),
                ));
            }
            restore_backup(&db, &data).await.map_err(|e| {
                AppError::internal(
                    e.to_string(),
                    Arc::clone(&ctx.request_id),
                    Arc::clone(&ctx.client_ip),
                )
            })?;
            return Ok(Resp::ok(
                Arc::clone(&ctx.request_id),
                Arc::clone(&ctx.client_ip),
                serde_json::Value::Null,
            ));
        }
    }
    Err(AppError::new(
        ErrorCode::FileUploadMissing,
        "No file uploaded",
        Arc::clone(&ctx.request_id),
        Arc::clone(&ctx.client_ip),
    ))
}
