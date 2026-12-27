use super::common::{CompressRequest, DecompressRequest};
use crate::services::FileManagerService;
use axum::{
    Extension, Json,
    response::{IntoResponse, Response},
};
use std::sync::Arc;
use yh_api_middlewares::request_context::RequestContext;
use yh_response::{AppError, Resp};

#[utoipa::path(
    post,
    path = "/api/v1/file/compress",
    request_body = CompressRequest,
    responses((status = 200, description = "File compressed successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn compress_file(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<CompressRequest>,
) -> Result<Response, AppError> {
    match service.compress_file(&context, req).await {
        Ok(res) => Ok(
            (Resp::ok_msg(context.request_id, context.client_ip, res.message, res.data))
                .into_response(),
        ),
        Err(e) => Err(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/decompress",
    request_body = DecompressRequest,
    responses((status = 200, description = "File decompressed successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn decompress_file(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<DecompressRequest>,
) -> Result<Response, AppError> {
    match service
        .decompress_file(
            &context,
            &req.archive_path,
            req.target_path.as_deref(),
            req.overwrite.is_some_and(|v| v),
            req.password.as_deref(),
            req.delete_archive.is_some_and(|v| v),
        )
        .await
    {
        Ok(res) => Ok(
            (Resp::ok_msg(context.request_id, context.client_ip, res.message, res.data))
                .into_response(),
        ),
        Err(e) => Err(e),
    }
}
