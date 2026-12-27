use crate::handlers::common::app_error_from_file_operation;
use crate::services::FileManagerService;
use axum::{
    Extension, Json,
    body::Body,
    extract::{Path, Query},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio_util::io::ReaderStream;
use utoipa::{IntoParams, ToSchema};
use yh_api_middlewares::request_context::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};

#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct WebVideoPlaybackQuery {
    pub path: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct WebVideoPlaybackResponse {
    pub mode: String,
    pub url: Option<String>,
    pub content_type: Option<String>,
    pub retry_after_ms: Option<u64>,
}

#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct WebVideoHlsAssetPath {
    pub session_id: String,
    pub asset: String,
}

#[utoipa::path(
    get,
    path = "/api/v1/file/web-playback/video",
    params(WebVideoPlaybackQuery),
    responses(
        (status = 200, description = "Resolve WebUI video playback entry", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 404, description = "File not found", body = Resp)
    ),
    security(("jwt" = [])),
    tag = "file"
)]
pub async fn get_web_video_playback_entry(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(ctx): Extension<RequestContext>,
    Query(query): Query<WebVideoPlaybackQuery>,
) -> Result<impl IntoResponse, AppError> {
    let req_id = ctx.request_id.to_owned();
    let cip = ctx.client_ip.to_owned();
    let user_info = ctx.user_info.as_ref().ok_or_else(|| {
        AppError::new(
            ErrorCode::Unauthorized,
            "user info missing",
            req_id.to_owned(),
            cip.to_owned(),
        )
    })?;
    let user_id = user_info.user_id.to_string();
    let role_id = user_info.role_id.to_string();
    let logical_path = crate::utils::normalize_logical_path(&query.path);
    let storage = service
        .get_storage_by_id(&user_id, &role_id)
        .await
        .map_err(|error| {
            AppError::new(
                ErrorCode::StorageEngineUnavailable,
                error.to_string(),
                req_id.to_owned(),
                cip.to_owned(),
            )
        })?;
    let info = storage.stat(&logical_path).await.map_err(|error| {
        AppError::new(
            ErrorCode::FileNotFound,
            error.to_string(),
            req_id.to_owned(),
            cip.to_owned(),
        )
    })?;
    if info.is_dir {
        return Err(AppError::new(
            ErrorCode::DirectoryOperationNotAllowed,
            "Cannot play a directory",
            req_id,
            cip,
        ));
    }

    let mime_type = service.guess_mime_type(std::path::Path::new(&logical_path));
    let vfs_cfg = yh_filemanager_vfs_storage_hub::config::get_vfs_hub_config().await;
    let media_cfg = vfs_cfg
        .get_media_transcoding()
        .to_runtime_config(vfs_cfg.get_effective_ffmpeg_path());
    if !media_cfg.is_enabled() || !media_cfg.get_video().is_enabled() {
        let expire_minutes = service.get_file_download_token_expire_minutes().await;
        let token = service
            .issue_download_token_for_path(&user_id, &role_id, &logical_path, expire_minutes)
            .await
            .map_err(|error| {
                AppError::new(
                    ErrorCode::InternalError,
                    error.to_string(),
                    ctx.request_id.to_owned(),
                    ctx.client_ip.to_owned(),
                )
            })?;
        let data = WebVideoPlaybackResponse {
            mode: "direct".to_string(),
            url: Some(format!(
                "/api/v1/file/get-content?file_download_token={}&inline=true",
                urlencoding::encode(&token)
            )),
            content_type: Some(mime_type),
            retry_after_ms: None,
        };
        return Ok(Json(Resp::ok(
            ctx.request_id,
            ctx.client_ip,
            serde_json::to_value(data).map_err(|error| {
                AppError::new(
                    ErrorCode::InternalError,
                    error.to_string(),
                    "".into(),
                    "".into(),
                )
            })?,
        )));
    }

    let session = yh_filemanager_vfs_storage_hub::business::services::ensure_web_video_hls_session(
        storage,
        &user_id,
        &logical_path,
        media_cfg,
    )
    .await
    .map_err(|error| {
        AppError::new(
            ErrorCode::InternalError,
            error.to_string(),
            ctx.request_id.to_owned(),
            ctx.client_ip.to_owned(),
        )
    })?;

    let data = match session.state {
        yh_filemanager_vfs_storage_hub::business::services::VideoTranscodeSessionState::Pending => {
            WebVideoPlaybackResponse {
                mode: "pending".to_string(),
                url: None,
                content_type: Some("application/vnd.apple.mpegurl".to_string()),
                retry_after_ms: Some(1000),
            }
        }
        yh_filemanager_vfs_storage_hub::business::services::VideoTranscodeSessionState::Ready => {
            WebVideoPlaybackResponse {
                mode: "hls".to_string(),
                url: Some(format!(
                    "/api/v1/file/web-media/hls/{}/index.m3u8",
                    session.session_id
                )),
                content_type: Some("application/vnd.apple.mpegurl".to_string()),
                retry_after_ms: None,
            }
        }
        yh_filemanager_vfs_storage_hub::business::services::VideoTranscodeSessionState::Failed => {
            return Err(AppError::new(
                ErrorCode::InternalError,
                session
                    .error_message
                    .unwrap_or_else(|| "Video transcoding failed".to_string()),
                ctx.request_id,
                ctx.client_ip,
            ));
        }
    };
    Ok(Json(Resp::ok(
        ctx.request_id,
        ctx.client_ip,
        serde_json::to_value(data).map_err(|error| {
            AppError::new(
                ErrorCode::InternalError,
                error.to_string(),
                "".into(),
                "".into(),
            )
        })?,
    )))
}

#[utoipa::path(
    get,
    path = "/api/v1/file/web-media/hls/{session_id}/{asset}",
    params(WebVideoHlsAssetPath),
    responses(
        (status = 200, description = "Get WebUI HLS manifest or segment"),
        (status = 404, description = "Session or asset not found")
    ),
    tag = "file"
)]
pub async fn get_web_video_hls_asset(
    Extension(_service): Extension<Arc<FileManagerService>>,
    Path((session_id, asset)): Path<(String, String)>,
) -> Result<Response, AppError> {
    let vfs_cfg = yh_filemanager_vfs_storage_hub::config::get_vfs_hub_config().await;
    let cleanup_ttl_secs = vfs_cfg.get_media_transcoding().get_cleanup_ttl_secs();
    let asset = yh_filemanager_vfs_storage_hub::business::services::resolve_web_video_hls_asset(
        &session_id,
        &asset,
        cleanup_ttl_secs,
    )
    .await
    .map_err(|error| {
        AppError::new(
            ErrorCode::InternalError,
            error.to_string(),
            "".into(),
            "".into(),
        )
    })?;
    let Some(asset) = asset else {
        return Err(AppError::new(
            ErrorCode::FileNotFound,
            "HLS asset not found",
            "".into(),
            "".into(),
        ));
    };

    let file = tokio::fs::File::open(&asset.path)
        .await
        .map_err(|error| app_error_from_file_operation(error.to_string(), "".into(), "".into()))?;
    let metadata = file
        .metadata()
        .await
        .map_err(|error| app_error_from_file_operation(error.to_string(), "".into(), "".into()))?;
    let stream = ReaderStream::new(file);
    let body = Body::from_stream(stream);
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        asset
            .content_type
            .parse::<axum::http::HeaderValue>()
            .map_err(|error| {
                AppError::new(
                    ErrorCode::InternalError,
                    error.to_string(),
                    "".into(),
                    "".into(),
                )
            })?,
    );
    headers.insert(header::CONTENT_LENGTH, metadata.len().into());
    let cache_control = if asset.content_type == "application/vnd.apple.mpegurl" {
        "no-store"
    } else {
        "private, max-age=60"
    };
    headers.insert(
        header::CACHE_CONTROL,
        cache_control
            .parse::<axum::http::HeaderValue>()
            .map_err(|error| {
                AppError::new(
                    ErrorCode::InternalError,
                    error.to_string(),
                    "".into(),
                    "".into(),
                )
            })?,
    );
    Ok((StatusCode::OK, headers, body).into_response())
}
