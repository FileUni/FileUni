use super::common::{UploadFileRequest, app_error_from_file_operation};
use crate::services::FileManagerService;
use axum::{
    Extension, Json,
    body::Body,
    extract::Query,
    http::HeaderMap,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use futures::StreamExt;
use std::sync::Arc;
use yh_api_middlewares::request_context::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};


#[utoipa::path(
    post,
    path = "/api/v1/file/upload-raw",
    params(("path" = String, Query, description = "Target logical path")),
    responses((
        status = 200, description = "File uploaded successfully", body = Resp
    ), (
        status = 400, description = "Bad request", body = Resp
    ), (
        status = 500, description = "Internal server error", body = Resp
    )),
    security(("jwt" = []))
)]
pub async fn upload_raw_stream(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Query(params): Query<UploadFileRequest>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, AppError> {
    let request_id = context.request_id.to_owned();
    let client_ip = context.client_ip.to_owned();
    if params.path.is_empty() {
        return Err(AppError::new(
            ErrorCode::BadRequest,
            "Missing path parameter",
            request_id,
            client_ip,
        ));
    }
    let stream = body.into_data_stream();
    let content_length = headers
        .get(axum::http::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);

    let io_stream = stream.map(|res| res.map_err(|e| std::io::Error::other(e.to_string())));
    match service
        .upload_file_stream(&context, &params.path, Box::pin(io_stream), content_length)
        .await
    {
        Ok(result) => {
            if result.success {
                Ok((
                    StatusCode::OK,
                    Json(Resp::ok_msg(
                        request_id,
                        client_ip,
                        result.message,
                        result.data,
                    )),
                )
                    .into_response())
            } else {
                Err(app_error_from_file_operation(
                    result.message,
                    request_id,
                    client_ip,
                ))
            }
        }
        Err(e) => Err(app_error_from_file_operation(
            format!("Upload failed: {}", e),
            request_id,
            client_ip,
        )),
    }
}
