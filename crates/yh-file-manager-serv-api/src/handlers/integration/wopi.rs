use crate::services::FileManagerService;
use crate::services::upload_download::{limit_io_stream_by_bytes, upload_size_limit_message};
use crate::utils::normalize_logical_path;
use axum::{
    Json,
    body::Body,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use futures::StreamExt;
use serde_json::json;
use std::sync::Arc;
use utoipa::{IntoParams, ToSchema};
use yh_api_middlewares::request_context::RequestContext;
use yh_filemanager_vfs_storage_hub::VfsStorage;
use yh_response::{AppError, Resp, error::ErrorCode};
use yh_user_center::nextcloud::infer_server_origin;
#[derive(serde::Deserialize, ToSchema, IntoParams)]
pub struct WopiQueryParams {
    #[schema(example = "wopi_token")]
    pub access_token: String,
}
#[derive(serde::Deserialize, ToSchema, IntoParams)]
pub struct WopiOpenQuery {
    #[schema(example = "/docs/demo.docx")]
    pub path: String,
    #[schema(example = "edit")]
    pub mode: Option<String>,
}
#[derive(serde::Serialize, ToSchema)]
pub struct WopiHostResponse {
    #[schema(example = true)]
    pub enabled: bool,
    #[schema(example = "http://127.0.0.1:9980")]
    pub discovery_url: String,
    #[schema(example = json!(["127.0.0.1", "localhost"]))]
    pub allowed_hosts: Vec<String>,
}


#[utoipa::path(
    get,
    path = "/api/v1/file/integration/wopi/host",
    responses(
        (status = 200, description = "WOPI host configuration", body = Resp)
    ),
    security(("jwt" = []))
)]
pub async fn get_wopi_host(
    State(service): State<Arc<FileManagerService>>,
    axum::Extension(context): axum::Extension<RequestContext>,
) -> Result<Response, AppError> {
    let config_arc = service.wopi_service.get_config_arc();
    let config_read = config_arc.read().await;
    let config = &config_read.external_apps;
    let discovery_url = config.wopi_discovery_url.as_ref().ok_or_else(|| {
        AppError::new(
            ErrorCode::MissingRequiredConfig,
            "external_apps.wopi_discovery_url is required",
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    let allowed_hosts = config.wopi_allowed_hosts.as_ref().ok_or_else(|| {
        AppError::new(
            ErrorCode::MissingRequiredConfig,
            "external_apps.wopi_allowed_hosts is required (use [] when empty)",
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    let payload = WopiHostResponse {
        enabled: config.is_enabled() && config.is_wopi_enabled(),
        discovery_url: discovery_url.to_owned(),
        allowed_hosts: allowed_hosts.to_owned(),
    };
    let data = serde_json::to_value(payload).map_err(|e| {
        AppError::new(
            ErrorCode::SerializationFailed,
            format!("Serialize WOPI host payload failed: {}", e),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        )
    })?;
    Ok(Json(Resp::ok(context.request_id, context.client_ip, data)).into_response())
}


#[utoipa::path(
    get,
    path = "/api/v1/file/integration/wopi/open",
    params(WopiOpenQuery),
    responses(
        (status = 200, description = "WOPI session created", body = Resp)
    ),
    security(("jwt" = []))
)]
pub async fn wopi_open(
    State(service): State<Arc<FileManagerService>>,
    headers: axum::http::HeaderMap,
    axum::Extension(context): axum::Extension<RequestContext>,
    Query(query): Query<WopiOpenQuery>,
) -> Result<Response, AppError> {
    let req_id = context.request_id.to_owned();
    let cip = context.client_ip.to_owned();
    let user_id = context.user_id.to_owned().ok_or_else(|| {
        AppError::new(
            ErrorCode::UserContextMissing,
            "Unauthorized",
            req_id.to_owned(),
            cip.to_owned(),
        )
    })?;
    let role_id = if let Some(info) = &context.user_info {
        info.role_id.to_string()
    } else {
        let uc_manager = yh_config_infra::config_require_manager!(
            yh_user_center::config::get_user_center_config_manager(),
            "user_center"
        );
        let arc = uc_manager.get_config_arc();
        let read = arc.read().await;
        read.user_center.get_default_role_id().to_string()
    };

    let user_settings = service
        .get_user_file_settings_snapshot(&user_id, &role_id)
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::FileManagerDataAccessFailed,
                e.to_string(),
                req_id.to_owned(),
                cip.to_owned(),
            )
        })?;
    let can_write = query.mode.as_deref() == Some("edit");
    let config_arc = service.wopi_service.get_config_arc();
    let config_read = config_arc.read().await;
    let config = &config_read.external_apps;
    let wopi_enabled = config.is_enabled() && config.is_wopi_enabled();
    if !wopi_enabled {
        return Err(AppError::new(
            ErrorCode::FeatureDisabled,
            "WOPI disabled",
            req_id,
            cip,
        ));
    }

    let token = service
        .wopi_service
        .generate_token(
            &user_id,
            &role_id,
            &user_settings.pool_name,
            &query.path,
            can_write,
        )
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::TokenGenerationFailed,
                e,
                req_id.to_owned(),
                cip.to_owned(),
            )
        })?;
    let my_base_url = infer_server_origin(&headers).ok_or_else(|| {
        AppError::new(
            ErrorCode::BadRequest,
            "Unable to infer public server origin from request headers",
            req_id.to_owned(),
            cip.to_owned(),
        )
    })?;


    let safe_path = query.path.trim_start_matches('/');
    let encoded_path = urlencoding::encode(safe_path);
    let wopi_src = format!("{}/api/v1/file/wopi/files/{}", my_base_url, encoded_path);

    let ext = match query.path.split('.').next_back() {
        Some(v) => v.to_lowercase(),
        None => String::new(),
    };
    let action = if can_write { "edit" } else { "view" };

    let category = match ext.as_str() {
        "xls" | "xlsx" | "ods" | "csv" | "ots" => "cell",
        "ppt" | "pptx" | "odp" | "ppsx" | "potx" => "slide",
        "pdf" => "pdf",
        _ => "word",
    };

    let wopi_discovery_url = config.wopi_discovery_url.as_deref().ok_or_else(|| {
        AppError::new(
            ErrorCode::MissingRequiredConfig,
            "external_apps.wopi_discovery_url is required",
            req_id.to_owned(),
            cip.to_owned(),
        )
    })?;
    let oos_url = if wopi_discovery_url.contains(".aspx") || wopi_discovery_url.contains(".html") {

        format!(
            "{}?WOPISrc={}&access_token={}",
            wopi_discovery_url,
            urlencoding::encode(&wopi_src),
            token
        )
    } else if wopi_discovery_url.contains(":9980") || wopi_discovery_url.contains("collabora") {

        format!(
            "{}/browser/dist/cool.html?WOPISrc={}&access_token={}",
            wopi_discovery_url.trim_end_matches('/'),
            urlencoding::encode(&wopi_src),
            token
        )
    } else if wopi_discovery_url.contains(":8100") || wopi_discovery_url.contains("onlyoffice") {

        format!(
            "{}/hosting/wopi/{}/{}?WOPISrc={}&access_token={}",
            wopi_discovery_url.trim_end_matches('/'),
            category,
            action,
            urlencoding::encode(&wopi_src),
            token
        )
    } else {


        let (prefix, frame) = match (category, can_write) {
            ("cell", _) => ("xl", "xlviewerframe.aspx"),
            ("slide", _) => ("p", "powerviewerframe.aspx"),
            ("pdf", _) => ("wv", "wordviewerframe.aspx"),
            (_, false) => ("wv", "wordviewerframe.aspx"),
            (_, true) => ("we", "wordeditorframe.aspx"),
        };
        format!(
            "{}/{}/{}?WOPISrc={}&access_token={}",
            wopi_discovery_url.trim_end_matches('/'),
            prefix,
            frame,
            urlencoding::encode(&wopi_src),
            token
        )
    };

    Ok(Json(Resp::ok(req_id, cip, json!({ "url": oos_url }))).into_response())
}

pub async fn handle_wopi_request(
    state: State<Arc<FileManagerService>>,
    method: axum::http::Method,
    Path(file_id): Path<String>,
    query: Query<WopiQueryParams>,
    headers: axum::http::HeaderMap,
    body: axum::body::Body,
) -> Result<Response, AppError> {

    if let Some(override_header) = headers.get("x-wopi-override") {
        let op = override_header.to_str().map_err(|e| {
            AppError::new(
                ErrorCode::BadRequest,
                format!("Invalid x-wopi-override header: {}", e),
                Arc::from("wopi_override"),
                Arc::from("0.0.0.0"),
            )
        })?;
        if op == "LOCK" || op == "UNLOCK" || op == "REFRESH_LOCK" {
            yh_console_log::yhlog(
                "debug",
                &format!("WOPI Lock Operation: {} for {}", op, file_id),
            );


            return Ok(axum::http::StatusCode::OK.into_response());
        }
    }
    if file_id.ends_with("/contents") {
        let real_id = file_id.trim_end_matches("/contents").to_string();
        if method == axum::http::Method::GET {
            get_file_content(state, Path(real_id), query).await
        } else {
            put_file_content(state, Path(real_id), query, headers, body).await
        }
    } else {
        check_file_info(state, Path(file_id), query).await
    }
}


#[utoipa::path(
    get,
    path = "/api/v1/file/wopi/files/{id}",
    params(
        ("id" = String, Path, description = "WOPI file id"),
        WopiQueryParams
    ),
    responses(
        (status = 200, description = "WOPI CheckFileInfo response")
    )
)]
pub async fn check_file_info(
    State(service): State<Arc<FileManagerService>>,
    Path(file_id): Path<String>,
    Query(params): Query<WopiQueryParams>,
) -> Result<Response, AppError> {
    let req_id = "wopi_check".to_string();
    let cip = "0.0.0.0".to_string();

    yh_console_log::yhlog(
        "debug",
        &format!(
            "WOPI CheckFileInfo: file_id={}, token_len={}",
            file_id,
            params.access_token.len()
        ),
    );

    let token_data = service
        .wopi_service
        .validate_token(&params.access_token)
        .await
        .map_err(|e| {
            yh_console_log::yhlog("error", &format!("WOPI Token validation failed: {}", e));
            AppError::new(
                ErrorCode::InvalidToken,
                format!("Invalid WOPI token: {}", e),
                Arc::from(req_id.to_owned()),
                Arc::from(cip.to_owned()),
            )
        })?;

    let storage = service
        .storage_hub
        .create_scoped_engine_with_pool(
            service.db.to_owned(),
            &token_data.user_id,
            &token_data.role_id,
            &token_data.pool_name,
            Some(service.journal_logger.to_owned()),
        )
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::IntegrationServiceUnavailable,
                e.to_string(),
                Arc::from(req_id.to_owned()),
                Arc::from(cip.to_owned()),
            )
        })?;


    let logical_path = normalize_logical_path(&token_data.file_path);
    yh_console_log::yhlog("debug", &format!("WOPI accessing path: {}", logical_path));
    let info = storage.stat(&logical_path).await.map_err(
        |e: yh_filemanager_vfs_storage_hub::vfs::VfsError| {
            yh_console_log::yhlog(
                "error",
                &format!("WOPI File not found: {} - {}", logical_path, e),
            );
            AppError::new(
                ErrorCode::FileNotFound,
                e.to_string(),
                Arc::from(req_id.to_owned()),
                Arc::from(cip.to_owned()),
            )
        },
    )?;
    let filename = std::path::Path::new(&logical_path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .ok_or_else(|| {
            AppError::new(
                ErrorCode::InvalidPath,
                "Invalid file path for WOPI",
                Arc::from(req_id.to_owned()),
                Arc::from(cip.to_owned()),
            )
        })?;
    let last_modified_time = match info.modified {
        Some(v) => v.to_rfc3339(),
        None => String::new(),
    };

    let resp = json!({
        "BaseFileName": filename,
        "OwnerId": token_data.user_id,
        "Size": info.size,
        "UserId": token_data.user_id,
        "UserFriendlyName": token_data.user_id,
        "Version": last_modified_time,
        "SupportsUpdate": token_data.can_write,
        "UserCanWrite": token_data.can_write,
        "SupportsLocks": true,
        "SupportsGetLock": true,
        "SupportsExtendedLockLength": true,
        "WebEditingDisabled": !token_data.can_write,
        "LastModifiedTime": last_modified_time,
        "BreadcrumbBrandName": "FileUni",
        "BreadcrumbDocName": filename,
        "ReadOnly": !token_data.can_write,
        "UserCanNotWriteRelative": false,
        "SupportsRename": false,
        "SupportsDeleteFile": false,
        "SupportsUserInfo": true,
    });
    Ok(Json(resp).into_response())
}


#[utoipa::path(
    get,
    path = "/api/v1/file/wopi/files/{id}/contents",
    params(
        ("id" = String, Path, description = "WOPI file id"),
        WopiQueryParams
    ),
    responses(
        (status = 200, description = "WOPI file content")
    )
)]
pub async fn get_file_content(
    State(service): State<Arc<FileManagerService>>,
    Path(_file_id): Path<String>,
    Query(params): Query<WopiQueryParams>,
) -> Result<Response, AppError> {
    let req_id = "wopi_get".to_string();
    let cip = "0.0.0.0".to_string();
    let token_data = service
        .wopi_service
        .validate_token(&params.access_token)
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::InvalidToken,
                format!("Invalid WOPI token: {}", e),
                Arc::from(req_id.to_owned()),
                Arc::from(cip.to_owned()),
            )
        })?;
    let storage = service
        .storage_hub
        .create_scoped_engine_with_pool(
            service.db.to_owned(),
            &token_data.user_id,
            &token_data.role_id,
            &token_data.pool_name,
            Some(service.journal_logger.to_owned()),
        )
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::IntegrationServiceUnavailable,
                e.to_string(),
                Arc::from(req_id.to_owned()),
                Arc::from(cip.to_owned()),
            )
        })?;
    let logical_path = normalize_logical_path(&token_data.file_path);
    let (stream, _info) = storage.read_stream(&logical_path).await.map_err(
        |e: yh_filemanager_vfs_storage_hub::vfs::VfsError| {
            AppError::new(
                ErrorCode::FileOperationFailed,
                e.to_string(),
                Arc::from(req_id.to_owned()),
                Arc::from(cip.to_owned()),
            )
        },
    )?;
    let body_stream = stream.map(
        |r: Result<bytes::Bytes, yh_filemanager_vfs_storage_hub::vfs::VfsError>| {
            r.map_err(|e| std::io::Error::other(e.to_string()))
        },
    );
    Ok(Body::from_stream(body_stream).into_response())
}


#[utoipa::path(
    post,
    path = "/api/v1/file/wopi/files/{id}/contents",
    params(
        ("id" = String, Path, description = "WOPI file id"),
        WopiQueryParams
    ),
    responses(
        (status = 200, description = "WOPI file updated")
    )
)]
pub async fn put_file_content(
    State(service): State<Arc<FileManagerService>>,
    Path(_file_id): Path<String>,
    Query(params): Query<WopiQueryParams>,
    headers: axum::http::HeaderMap,
    body: Body,
) -> Result<Response, AppError> {
    let req_id = "wopi_put".to_string();
    let cip = "0.0.0.0".to_string();
    let token_data = service
        .wopi_service
        .validate_token(&params.access_token)
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::InvalidToken,
                format!("Invalid WOPI token: {}", e),
                Arc::from(req_id.to_owned()),
                Arc::from(cip.to_owned()),
            )
        })?;
    if !token_data.can_write {
        return Err(AppError::new(
            ErrorCode::PermissionDenied,
            "Token does not have write permission",
            Arc::from(req_id),
            Arc::from(cip),
        ));
    }
    let storage = service
        .storage_hub
        .create_scoped_engine_with_pool(
            service.db.to_owned(),
            &token_data.user_id,
            &token_data.role_id,
            &token_data.pool_name,
            Some(service.journal_logger.to_owned()),
        )
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::IntegrationServiceUnavailable,
                e.to_string(),
                Arc::from(req_id.to_owned()),
                Arc::from(cip.to_owned()),
            )
        })?;
    let logical_path = normalize_logical_path(&token_data.file_path);
    let max_upload_size = service.get_max_upload_file_size().await;
    if headers
        .get(axum::http::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .is_some_and(|len| len > max_upload_size)
    {
        return Err(AppError::new(
            ErrorCode::BadRequest,
            upload_size_limit_message(max_upload_size),
            Arc::from(req_id),
            Arc::from(cip),
        ));
    }

    let io_stream = body
        .into_data_stream()
        .map(|r: Result<bytes::Bytes, axum::Error>| {
            r.map_err(|e| std::io::Error::other(e.to_string()))
        });
    let limited_stream = limit_io_stream_by_bytes(Box::pin(io_stream), max_upload_size);
    let vfs_stream = limited_stream.map(|r| {
        r.map_err(|e| yh_filemanager_vfs_storage_hub::vfs::VfsError::Internal(e.to_string()))
    });

    storage
        .write_stream(&logical_path, Box::pin(vfs_stream))
        .await
        .map_err(|e: yh_filemanager_vfs_storage_hub::vfs::VfsError| {
            AppError::new(
                ErrorCode::FileOperationFailed,
                e.to_string(),
                Arc::from(req_id.to_owned()),
                Arc::from(cip.to_owned()),
            )
        })?;
    Ok(StatusCode::OK.into_response())
}
