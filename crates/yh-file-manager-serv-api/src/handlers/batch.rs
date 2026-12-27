use super::common::{
    BatchCompressRequest, BatchCopyRequest, BatchDecompressRequest, BatchDeleteRequest,
    BatchMoveRequest, VideoCompressRequest,
};
use crate::services::FileManagerService;
use axum::{
    Extension, Json,
    response::{IntoResponse, Response},
};
use std::sync::Arc;
use yh_api_middlewares::request_context::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};
#[utoipa::path(
    post,
    path = "/api/v1/file/batch-delete",
    request_body = BatchDeleteRequest,
    responses((status = 200, description = "Files moved to recycle bin", body = Resp)),
    security(("jwt" = []))
)]
pub async fn batch_delete(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<BatchDeleteRequest>,
) -> Result<Response, AppError> {
    match service.batch_delete(&context, req.paths).await {
        Ok(res) => Ok(
            (Resp::ok_msg(context.request_id, context.client_ip, res.message, res.data))
                .into_response(),
        ),
        Err(e) => Err(AppError::new(
            ErrorCode::FileOperationFailed,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}
#[utoipa::path(
    post,
    path = "/api/v1/file/batch-move",
    request_body = BatchMoveRequest,
    responses((status = 200, description = "Files moved successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn batch_move(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<BatchMoveRequest>,
) -> Result<Response, AppError> {
    match service
        .batch_move(&context, req.paths, &req.target_path)
        .await
    {
        Ok(res) => Ok(
            (Resp::ok_msg(context.request_id, context.client_ip, res.message, res.data))
                .into_response(),
        ),
        Err(e) => Err(AppError::new(
            ErrorCode::FileOperationFailed,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}
#[utoipa::path(
    post,
    path = "/api/v1/file/batch-copy",
    request_body = BatchCopyRequest,
    responses((status = 200, description = "Files copied successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn batch_copy(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<BatchCopyRequest>,
) -> Result<Response, AppError> {
    match service
        .batch_copy(&context, req.paths, &req.target_path)
        .await
    {
        Ok(res) => Ok(
            (Resp::ok_msg(context.request_id, context.client_ip, res.message, res.data))
                .into_response(),
        ),
        Err(e) => Err(AppError::new(
            ErrorCode::FileOperationFailed,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/batch-compress",
    request_body = BatchCompressRequest,
    responses((status = 200, description = "Files compressed successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn batch_compress(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<BatchCompressRequest>,
) -> Result<Response, AppError> {
    match service.batch_compress(&context, req).await {
        Ok(res) => Ok(
            (Resp::ok_msg(context.request_id, context.client_ip, res.message, res.data))
                .into_response(),
        ),
        Err(e) => Err(AppError::new(
            ErrorCode::FileOperationFailed,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}
#[utoipa::path(
    post,
    path = "/api/v1/file/batch-compress-all",
    request_body = BatchCompressRequest,
    responses((status = 200, description = "Files compressed successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn batch_compress_all(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<BatchCompressRequest>,
) -> Result<Response, AppError> {
    match service.batch_compress_all(&context, req).await {
        Ok(res) => Ok(
            (Resp::ok_msg(context.request_id, context.client_ip, res.message, res.data))
                .into_response(),
        ),
        Err(e) => Err(AppError::new(
            ErrorCode::FileOperationFailed,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/batch-decompress",
    request_body = BatchDecompressRequest,
    responses((status = 200, description = "Archives decompressed successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn batch_decompress(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<BatchDecompressRequest>,
) -> Result<Response, AppError> {
    match service.batch_decompress(&context, req).await {
        Ok(res) => Ok(
            (Resp::ok_msg(context.request_id, context.client_ip, res.message, res.data))
                .into_response(),
        ),
        Err(e) => Err(AppError::new(
            ErrorCode::FileOperationFailed,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/video-compress",
    request_body = VideoCompressRequest,
    responses((status = 200, description = "Video compression task queued", body = Resp)),
    security(("jwt" = []))
)]
pub async fn video_compress(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<VideoCompressRequest>,
) -> Result<Response, AppError> {
    match service.video_compress(&context, req).await {
        Ok(res) => Ok(
            (Resp::ok_msg(context.request_id, context.client_ip, res.message, res.data))
                .into_response(),
        ),
        Err(e) => Err(AppError::new(
            ErrorCode::FileOperationFailed,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}
