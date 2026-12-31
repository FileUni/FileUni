use crate::admin::request_context::RequestContext;
use axum::{
    Extension,
    extract::Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use yh_response::{AppError, Resp, error::ErrorCode};

#[utoipa::path(
    get,
    path = "/api/v1/admin/system/config",
    responses(
        (status = 200, description = "Get full configuration", body = yh_response::Resp),
        (status = 403, description = "Permission denied", body = yh_response::Resp),
        (status = 500, description = "Internal server error", body = yh_response::Resp)
    ),
    security(("jwt" = []))
)]
pub async fn get_all_configs(
    Extension(ctx): Extension<RequestContext>,
) -> Result<Response, AppError> {
    if !ctx.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Permission denied",
            ctx.request_id,
            ctx.client_ip,
        ));
    }
    let manager = yh_config_infra::config_require_manager!(
        crate::get_core_config_manager(),
        "config_aggregator"
    );
    let config = manager.get_config_arc();
    let read = config.read().await;
    match serde_json::to_value(&*read) {
        Ok(json) => Ok(Json(Resp::ok(ctx.request_id, ctx.client_ip, json)).into_response()),
        Err(e) => Err(AppError::new(
            ErrorCode::ConfigReadFailed,
            e.to_string(),
            ctx.request_id,
            ctx.client_ip,
        )),
    }
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct UpdateConfigReq {
    pub keys: Vec<String>,
    pub value: serde_json::Value,
}

#[utoipa::path(
    put,
    path = "/api/v1/admin/system/config",
    request_body = UpdateConfigReq,
    responses(
        (status = 200, description = "Configuration updated successfully", body = yh_response::Resp),
        (status = 400, description = "Bad request", body = yh_response::Resp),
        (status = 403, description = "Permission denied", body = yh_response::Resp)
    ),
    security(("jwt" = []))
)]
pub async fn update_config(
    Extension(ctx): Extension<RequestContext>,
    Json(_body): Json<UpdateConfigReq>,
) -> Result<Response, AppError> {
    if !ctx.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Permission denied",
            ctx.request_id,
            ctx.client_ip,
        ));
    }

    let body = _body;
    if body.keys.is_empty() {
        return Err(AppError::new(
            ErrorCode::BadRequest,
            "keys cannot be empty",
            ctx.request_id,
            ctx.client_ip,
        ));
    }
    let reload_manager = yh_config_infra::config_require_manager!(
        crate::orchestrator::get_config_save_manager(),
        "config_aggregator"
    );
    let core_mgr = yh_config_infra::config_require_manager!(
        crate::get_core_config_manager(),
        "config_aggregator"
    );
    let resolved =
        yh_config_infra::format::resolve_config_path(std::path::Path::new(
            core_mgr.inner.get_config_path(),
        ))
        .map_err(|e| {
            AppError::new(
                ErrorCode::BadRequest,
                e,
                ctx.request_id.clone(),
                ctx.client_ip.clone(),
            )
        })?;
    let current = tokio::fs::read_to_string(&resolved).await.map_err(|e| {
        AppError::new(
            ErrorCode::ConfigReadFailed,
            e.to_string(),
            ctx.request_id.clone(),
            ctx.client_ip.clone(),
        )
    })?;
    let format = yh_config_infra::format::ConfigFormat::from_path(&resolved).ok_or_else(|| {
        AppError::new(
            ErrorCode::BadRequest,
            format!("Unsupported config file format: {}", resolved.display()),
            ctx.request_id.clone(),
            ctx.client_ip.clone(),
        )
    })?;
    let mut root =
        yh_config_infra::format::parse_config_content(&current, format).map_err(|e| {
            AppError::new(
                ErrorCode::BadRequest,
                e,
                ctx.request_id.clone(),
                ctx.client_ip.clone(),
            )
        })?;
    for key in &body.keys {
        let keys: Vec<String> = key
            .split('.')
            .filter(|part| !part.trim().is_empty())
            .map(|part| part.to_string())
            .collect();
        yh_config_infra::format::set_value_at_path(&mut root, &keys, body.value.clone())
            .map_err(|e| {
                AppError::new(
                    ErrorCode::BadRequest,
                    format!("Update key '{}' failed: {}", key, e),
                    ctx.request_id.clone(),
                    ctx.client_ip.clone(),
                )
            })?;
    }
    let updated = yh_config_infra::format::serialize_yaml(&root).map_err(|e| {
        AppError::new(
            ErrorCode::BadRequest,
            e,
            ctx.request_id.clone(),
            ctx.client_ip.clone(),
        )
    })?;
    match reload_manager
        .save_config_format(&updated, yh_config_infra::format::ConfigFormat::Yaml)
        .await
    {
        Ok(written) => {
            let data = ConfigSaveResponse {
                message: "Configuration updated successfully".to_string(),
                config_path: written,
                format: "yaml".to_string(),
            };
            Ok(Json(Resp::ok_with_data(ctx.request_id, ctx.client_ip, data)).into_response())
        }
        Err(e) => {
            match crate::orchestrator::run_config_test_with_content(&updated).await {
                Err(errors) => Ok((
                    StatusCode::BAD_REQUEST,
                    Json(Resp::err_with_data(
                        ctx.request_id,
                        ctx.client_ip,
                        ErrorCode::ConfigValidationFailed.as_str().to_string(),
                        "Update failed",
                        errors,
                    )),
                )
                    .into_response()),
                Ok(_) => Err(AppError::new(
                    ErrorCode::ConfigWriteFailed,
                    e,
                    ctx.request_id,
                    ctx.client_ip,
                )),
            }
        }
    }
}

fn parse_request_format(
    format: &Option<String>,
    ctx: &RequestContext,
) -> Result<yh_config_infra::format::ConfigFormat, AppError> {
    match format {
        None => Ok(yh_config_infra::format::ConfigFormat::Yaml),
        Some(name) => yh_config_infra::format::ConfigFormat::from_name(name).ok_or_else(|| {
            AppError::new(
                ErrorCode::BadRequest,
                format!(
                    "Unsupported config format '{}'. Only yaml and lua are supported.",
                    name
                ),
                ctx.request_id.clone(),
                ctx.client_ip.clone(),
            )
        }),
    }
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ConfigRawResponse {
    pub config_path: String,
    pub content: String,
    pub format: String,
    pub yaml_content: String,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct UpdateConfigRawReq {
    pub content: String,
    pub format: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ConfigNoteEntry {

    pub desc_zh: String,

    pub desc_en: String,

    pub example: String,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ConfigNotesResponse {

    pub notes: std::collections::BTreeMap<String, ConfigNoteEntry>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ConfigTestResponse {

    pub message: String,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ConfigSaveResponse {
    pub message: String,
    pub config_path: String,
    pub format: String,
}

pub use yh_config_infra::traits::ConfigMetadata;
static METADATA_PROVIDER: once_cell::sync::OnceCell<fn() -> Vec<ConfigMetadata>> =
    once_cell::sync::OnceCell::new();
pub fn set_config_metadata_provider(provider: fn() -> Vec<ConfigMetadata>) {
    let _ = METADATA_PROVIDER.set(provider);
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/system/config/notes",
    responses(
        (status = 200, description = "Get config notes", body = yh_response::Resp),
        (status = 403, description = "Permission denied", body = yh_response::Resp),
        (status = 500, description = "Internal server error", body = yh_response::Resp)
    ),
    security(("jwt" = []))
)]
pub async fn get_config_notes(
    Extension(ctx): Extension<RequestContext>,
) -> Result<Response, AppError> {
    if !ctx.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Permission denied",
            ctx.request_id,
            ctx.client_ip,
        ));
    }
    let metadata = if let Some(provider) = METADATA_PROVIDER.get() {
        provider()
    } else {
        use yh_config_infra::traits::ConfigDocTrait;
        crate::AppConfig::get_config_metadata()
    };
    let mut notes_map = std::collections::BTreeMap::new();
    for m in metadata {
        notes_map.insert(
            m.key.to_string(),
            ConfigNoteEntry {
                desc_zh: m.desc_zh.to_string(),
                desc_en: m.desc_en.to_string(),
                example: m.example.to_string(),
            },
        );
    }
    Ok(Json(Resp::ok_with_data(
        ctx.request_id,
        ctx.client_ip,
        ConfigNotesResponse { notes: notes_map },
    ))
    .into_response())
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct ConfigOpReq {
    pub content: String,
    pub format: Option<String>,
}


#[utoipa::path(
    post,
    path = "/api/v1/admin/system/config/test",
    request_body = ConfigOpReq,
    responses(
        (status = 200, description = "Configuration test passed", body = yh_response::Resp),
        (status = 400, description = "Configuration test failed", body = yh_response::Resp),
        (status = 403, description = "Permission denied", body = yh_response::Resp)
    ),
    security(("jwt" = []))
)]
pub async fn config_test(
    Extension(ctx): Extension<RequestContext>,
    Json(body): Json<ConfigOpReq>,
) -> Result<Response, AppError> {
    if !ctx.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Permission denied",
            ctx.request_id,
            ctx.client_ip,
        ));
    }
    let format = parse_request_format(&body.format, &ctx)?;
    match crate::orchestrator::run_config_test_with_content_format(&body.content, format).await {
        Ok(_) => {
            let data = ConfigTestResponse {
                message: "Configuration test passed".to_string(),
            };
            Ok(Json(Resp::ok_with_data(ctx.request_id, ctx.client_ip, data)).into_response())
        }
        Err(errors) => Ok((
            StatusCode::BAD_REQUEST,
            Json(Resp::err_with_data(
                ctx.request_id,
                ctx.client_ip,
                ErrorCode::ConfigValidationFailed.as_str().to_string(),
                "Validation failed",
                errors,
            )),
        )
            .into_response()),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/system/config/save",
    request_body = ConfigOpReq,
    responses(
        (status = 200, description = "Configuration saved", body = yh_response::Resp),
        (status = 400, description = "Configuration save failed", body = yh_response::Resp),
        (status = 403, description = "Permission denied", body = yh_response::Resp)
    ),
    security(("jwt" = []))
)]
pub async fn config_save(
    Extension(ctx): Extension<RequestContext>,
    Json(body): Json<ConfigOpReq>,
) -> Result<Response, AppError> {
    if !ctx.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Permission denied",
            ctx.request_id,
            ctx.client_ip,
        ));
    }
    let manager = yh_config_infra::config_require_manager!(
        crate::orchestrator::get_config_save_manager(),
        "config_aggregator"
    );
    let format = parse_request_format(&body.format, &ctx)?;
    match manager.save_config_format(&body.content, format).await {
        Ok(written) => {
            let data = ConfigSaveResponse {
                message: "Configuration saved successfully. Restart the backend to apply changes."
                    .to_string(),
                config_path: written,
                format: "yaml".to_string(),
            };
            Ok(Json(Resp::ok_with_data(ctx.request_id, ctx.client_ip, data)).into_response())
        }
        Err(e) => {

            match crate::orchestrator::run_config_test_with_content_format(&body.content, format).await {
                Err(errors) => Ok((
                    StatusCode::BAD_REQUEST,
                    Json(Resp::err_with_data(
                        ctx.request_id,
                        ctx.client_ip,
                        ErrorCode::ConfigValidationFailed.as_str().to_string(),
                        "Update failed",
                        errors,
                    )),
                )
                    .into_response()),
                Ok(_) => Err(AppError::new(
                    ErrorCode::ConfigWriteFailed,
                    e,
                    ctx.request_id,
                    ctx.client_ip,
                )),
            }
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/system/config/check-db",
    request_body = crate::config_runtime_checks::DbCheckRequest,
    responses(
        (status = 200, description = "Database connection successful", body = yh_response::Resp),
        (status = 400, description = "Database connection failed", body = yh_response::Resp),
        (status = 403, description = "Permission denied", body = yh_response::Resp)
    ),
    security(("jwt" = []))
)]
pub async fn check_db_connection_handler(
    Extension(ctx): Extension<RequestContext>,
    Json(body): Json<crate::config_runtime_checks::DbCheckRequest>,
) -> Result<Response, AppError> {
    if !ctx.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Permission denied",
            ctx.request_id,
            ctx.client_ip,
        ));
    }

    crate::verify_database_roundtrip(&body.db_type, &body.connection_string)
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::DatabaseConnectionFailed,
                e,
                ctx.request_id.clone(),
                ctx.client_ip.clone(),
            )
        })?;

    Ok(Json(Resp::ok_msg(
        ctx.request_id,
        ctx.client_ip,
        "Database connection successful",
        None,
    ))
    .into_response())
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/system/config/check-kv",
    request_body = crate::config_runtime_checks::KvCheckRequest,
    responses(
        (status = 200, description = "KV storage connection successful", body = yh_response::Resp),
        (status = 400, description = "KV storage connection failed", body = yh_response::Resp),
        (status = 403, description = "Permission denied", body = yh_response::Resp)
    ),
    security(("jwt" = []))
)]
pub async fn check_kv_connection_handler(
    Extension(ctx): Extension<RequestContext>,
    Json(body): Json<crate::config_runtime_checks::KvCheckRequest>,
) -> Result<Response, AppError> {
    if !ctx.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Permission denied",
            ctx.request_id,
            ctx.client_ip,
        ));
    }
    crate::verify_kv_connection(&body.kv_type, &body.connection_string)
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::KvConnectionFailed,
                e,
                ctx.request_id.clone(),
                ctx.client_ip.clone(),
            )
        })?;

    Ok(Json(Resp::ok_msg(
        ctx.request_id,
        ctx.client_ip,
        "KV Storage connection successful",
        None,
    ))
    .into_response())
}


#[utoipa::path(
    get,
    path = "/api/v1/admin/system/config/raw",
    responses(
        (status = 200, description = "Get raw configuration", body = yh_response::Resp),
        (status = 403, description = "Permission denied", body = yh_response::Resp),
        (status = 500, description = "Internal server error", body = yh_response::Resp)
    ),
    security(("jwt" = []))
)]
pub async fn get_config_raw(
    Extension(ctx): Extension<RequestContext>,
) -> Result<Response, AppError> {
    if !ctx.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Permission denied",
            ctx.request_id,
            ctx.client_ip,
        ));
    }
    let manager = yh_config_infra::config_require_manager!(
        crate::get_core_config_manager(),
        "config_aggregator"
    );
    let resolved = yh_config_infra::format::resolve_config_path(std::path::Path::new(
        manager.inner.get_config_path(),
    ))
    .map_err(|e| {
        AppError::new(
            ErrorCode::BadRequest,
            e,
            ctx.request_id.clone(),
            ctx.client_ip.clone(),
        )
    })?;
    match tokio::fs::read_to_string(&resolved).await {
        Ok(content) => {
            let abs_path = match std::fs::canonicalize(&resolved) {
                Ok(path) => path,
                Err(_) => match std::env::current_dir() {
                    Ok(dir) => dir.join(&resolved),
                    Err(_) => resolved.clone(),
                },
            };
            let format = yh_config_infra::format::ConfigFormat::from_path(&resolved)
                .ok_or_else(|| {
                    AppError::new(
                        ErrorCode::BadRequest,
                        format!("Unsupported config file format: {}", resolved.display()),
                        ctx.request_id.clone(),
                        ctx.client_ip.clone(),
                    )
                })?;
            let yaml_content = if format == yh_config_infra::format::ConfigFormat::Yaml {
                content.clone()
            } else {
                let value =
                    yh_config_infra::format::parse_config_content(&content, format).map_err(
                        |e| {
                            AppError::new(
                                ErrorCode::BadRequest,
                                e,
                                ctx.request_id.clone(),
                                ctx.client_ip.clone(),
                            )
                        },
                    )?;
                yh_config_infra::format::serialize_yaml(&value).map_err(|e| {
                    AppError::new(
                        ErrorCode::BadRequest,
                        e,
                        ctx.request_id.clone(),
                        ctx.client_ip.clone(),
                    )
                })?
            };
            let resp = ConfigRawResponse {
                config_path: yh_config_infra::utils::path_to_string(&abs_path),
                content,
                format: format.name().to_string(),
                yaml_content,
            };
            Ok(Json(Resp::ok_with_data(ctx.request_id, ctx.client_ip, resp)).into_response())
        }
        Err(e) => Err(AppError::new(
            ErrorCode::ConfigReadFailed,
            e.to_string(),
            ctx.request_id,
            ctx.client_ip,
        )),
    }
}

#[utoipa::path(
                put,
                path = "/api/v1/admin/system/config/raw",
                request_body = UpdateConfigRawReq,
                responses(
                    (status = 200, description = "Configuration updated successfully", body = yh_response::Resp),
                    (status = 400, description = "Bad request", body = yh_response::Resp),
                    (status = 403, description = "Permission denied", body = yh_response::Resp)
                ),
                security(("jwt" = []))
            )]
pub async fn update_config_raw(
    Extension(ctx): Extension<RequestContext>,
    Json(body): Json<UpdateConfigRawReq>,
) -> Result<Response, AppError> {
    if !ctx.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Permission denied",
            ctx.request_id,
            ctx.client_ip,
        ));
    }
    let manager = yh_config_infra::config_require_manager!(
        crate::get_core_config_manager(),
        "config_aggregator"
    );
    let format = parse_request_format(&body.format, &ctx)?;
    let service = crate::admin::service::ConfigAdminService::new(manager.inner.get_config_path());
    match service.update_config_raw(&body.content, format).await {
        Ok(written) => {
            let data = ConfigSaveResponse {
                message: "Configuration updated successfully".to_string(),
                config_path: yh_config_infra::utils::path_to_string(&written),
                format: "yaml".to_string(),
            };
            Ok((
                StatusCode::OK,
                Json(Resp::ok_with_data(ctx.request_id, ctx.client_ip, data)),
            )
                .into_response())
        }
        Err(e) => Err(AppError::new(
            ErrorCode::ConfigWriteFailed,
            e,
            ctx.request_id,
            ctx.client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/system/config/external-tools/diagnose",
    request_body = crate::external_tools::ExternalToolDiagnoseReq,
    responses(
        (status = 200, description = "Diagnose external desktop tools", body = yh_response::Resp),
        (status = 403, description = "Permission denied", body = yh_response::Resp)
    ),
    security(("jwt" = []))
)]
pub async fn diagnose_external_tools_handler(
    Extension(ctx): Extension<RequestContext>,
    Json(body): Json<crate::external_tools::ExternalToolDiagnoseReq>,
) -> Result<Response, AppError> {
    if !ctx.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Permission denied",
            ctx.request_id,
            ctx.client_ip,
        ));
    }

    let data = crate::external_tools::diagnose_external_tools(&body.configured_values).await;
    Ok(Json(Resp::ok_with_data(ctx.request_id, ctx.client_ip, data)).into_response())
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/system/config/external-tools/probe",
    request_body = crate::external_tools::ExternalToolProbeReq,
    responses(
        (status = 200, description = "Probe a configured external tool path", body = yh_response::Resp),
        (status = 403, description = "Permission denied", body = yh_response::Resp)
    ),
    security(("jwt" = []))
)]
pub async fn probe_external_tool_handler(
    Extension(ctx): Extension<RequestContext>,
    Json(body): Json<crate::external_tools::ExternalToolProbeReq>,
) -> Result<Response, AppError> {
    if !ctx.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Permission denied",
            ctx.request_id,
            ctx.client_ip,
        ));
    }

    let data = crate::external_tools::probe_external_tool(&body).await;
    Ok(Json(Resp::ok_with_data(ctx.request_id, ctx.client_ip, data)).into_response())
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/system/config/media-backend/probe",
    request_body = crate::external_tools::MediaBackendProbeReq,
    responses(
        (status = 200, description = "Probe FFmpeg and video hardware backend", body = yh_response::Resp),
        (status = 403, description = "Permission denied", body = yh_response::Resp)
    ),
    security(("jwt" = []))
)]
pub async fn probe_media_backend_handler(
    Extension(ctx): Extension<RequestContext>,
    Json(body): Json<crate::external_tools::MediaBackendProbeReq>,
) -> Result<Response, AppError> {
    if !ctx.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Permission denied",
            ctx.request_id,
            ctx.client_ip,
        ));
    }

    let data = crate::external_tools::probe_media_backend(&body).await;
    Ok(Json(Resp::ok_with_data(ctx.request_id, ctx.client_ip, data)).into_response())
}
