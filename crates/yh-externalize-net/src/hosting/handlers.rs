use crate::hosting::entities::web_site;
use crate::hosting::manager::{SiteUpsertInput, WebsiteRuntimeManager};
use crate::hosting::matcher::{BindingRule, parse_binding_rules};
use axum::{
    Json,
    extract::{Extension, Path},
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::ToSchema;
use yh_config_infra::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SiteBindingView {
    pub listen_ip: String,
    pub listen_port: u16,
    pub hostnames: Vec<String>,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SitePayload {
    pub name: String,
    pub enabled: bool,
    pub bindings: Vec<SiteBindingView>,
    pub tls_enabled: bool,
    pub tls_acme_cert_id: Option<String>,
    pub tls_cert_path: Option<String>,
    pub tls_key_path: Option<String>,
    pub route_mode: String,
    pub static_root: Option<String>,
    pub proxy_upstream: Option<String>,
    pub proxy_tls_insecure_skip_verify: bool,
    pub proxy_headers_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SiteView {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub bindings: Vec<SiteBindingView>,
    pub tls_enabled: bool,
    pub tls_acme_cert_id: Option<String>,
    pub tls_cert_path: Option<String>,
    pub tls_key_path: Option<String>,
    pub route_mode: String,
    pub static_root: Option<String>,
    pub proxy_upstream: Option<String>,
    pub proxy_tls_insecure_skip_verify: bool,
    pub proxy_headers_json: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ReloadResult {
    pub success: bool,
}

fn to_view(model: web_site::Model) -> SiteView {
    let bindings = parse_binding_rules(
        &model.hostnames_json,
        &model.listen_ips_json,
        &model.listen_ports_json,
    )
    .into_iter()
    .map(|item| SiteBindingView {
        listen_ip: item.listen_ip,
        listen_port: item.listen_port,
        hostnames: item.hostnames,
        is_default: item.is_default,
    })
    .collect();
    SiteView {
        id: model.id,
        name: model.name,
        enabled: model.enabled,
        bindings,
        tls_enabled: model.tls_enabled,
        tls_acme_cert_id: model.tls_acme_cert_id,
        tls_cert_path: model.tls_cert_path,
        tls_key_path: model.tls_key_path,
        route_mode: model.route_mode,
        static_root: model.static_root,
        proxy_upstream: model.proxy_upstream,
        proxy_tls_insecure_skip_verify: model.proxy_tls_insecure_skip_verify,
        proxy_headers_json: model.proxy_headers_json,
        created_at: model.created_at,
        updated_at: model.updated_at,
    }
}

fn to_input(payload: SitePayload) -> SiteUpsertInput {
    SiteUpsertInput {
        name: payload.name,
        enabled: payload.enabled,
        bindings: payload
            .bindings
            .into_iter()
            .map(|item| BindingRule {
                listen_ip: item.listen_ip,
                listen_port: item.listen_port,
                hostnames: item.hostnames,
                is_default: item.is_default,
            })
            .collect(),
        tls_enabled: payload.tls_enabled,
        tls_acme_cert_id: payload.tls_acme_cert_id,
        tls_cert_path: payload.tls_cert_path,
        tls_key_path: payload.tls_key_path,
        route_mode: payload.route_mode,
        static_root: payload.static_root,
        proxy_upstream: payload.proxy_upstream,
        proxy_tls_insecure_skip_verify: payload.proxy_tls_insecure_skip_verify,
        proxy_headers_json: payload.proxy_headers_json,
    }
}

fn map_manager_error(ctx: &RequestContext, error: String) -> AppError {
    let lower = error.to_lowercase();
    let code = if lower.contains("not found") {
        ErrorCode::NotFound
    } else if lower.contains("required") || lower.contains("must") || lower.contains("forbidden") {
        ErrorCode::InvalidParameter
    } else {
        ErrorCode::DatabaseError
    };
    AppError::new(
        code,
        error,
        Arc::clone(&ctx.request_id),
        Arc::clone(&ctx.client_ip),
    )
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/externalize-net/sites",
    responses((status = 200, description = "List web sites", body = Vec<SiteView>)),
    security(("jwt" = [])),
    tag = "ExternalizeNetHosting"
)]
pub async fn list_sites(
    Extension(ctx): Extension<RequestContext>,
    Extension(manager): Extension<Arc<WebsiteRuntimeManager>>,
) -> Result<impl IntoResponse, AppError> {
    let models = manager
        .list_sites()
        .await
        .map_err(|e| map_manager_error(&ctx, e))?;
    let rows: Vec<SiteView> = models.into_iter().map(to_view).collect();
    let rows_val = serde_json::to_value(rows).map_err(|e| {
        AppError::new(
            ErrorCode::SerializationFailed,
            e.to_string(),
            Arc::clone(&ctx.request_id),
            Arc::clone(&ctx.client_ip),
        )
    })?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, rows_val))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/externalize-net/sites",
    request_body = SitePayload,
    responses((status = 200, description = "Create web site", body = SiteView)),
    security(("jwt" = [])),
    tag = "ExternalizeNetHosting"
)]
pub async fn create_site(
    Extension(ctx): Extension<RequestContext>,
    Extension(manager): Extension<Arc<WebsiteRuntimeManager>>,
    Json(payload): Json<SitePayload>,
) -> Result<impl IntoResponse, AppError> {
    let model = manager
        .create_site(to_input(payload))
        .await
        .map_err(|e| map_manager_error(&ctx, e))?;
    let view_val = serde_json::to_value(to_view(model)).map_err(|e| {
        AppError::new(
            ErrorCode::SerializationFailed,
            e.to_string(),
            Arc::clone(&ctx.request_id),
            Arc::clone(&ctx.client_ip),
        )
    })?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, view_val))
}

#[utoipa::path(
    put,
    path = "/api/v1/admin/externalize-net/sites/{id}",
    params(("id" = String, Path, description = "Site ID")),
    request_body = SitePayload,
    responses((status = 200, description = "Update web site", body = SiteView)),
    security(("jwt" = [])),
    tag = "ExternalizeNetHosting"
)]
pub async fn update_site(
    Extension(ctx): Extension<RequestContext>,
    Extension(manager): Extension<Arc<WebsiteRuntimeManager>>,
    Path(id): Path<String>,
    Json(payload): Json<SitePayload>,
) -> Result<impl IntoResponse, AppError> {
    let model = manager
        .update_site(&id, to_input(payload))
        .await
        .map_err(|e| map_manager_error(&ctx, e))?;
    let view_val = serde_json::to_value(to_view(model)).map_err(|e| {
        AppError::new(
            ErrorCode::SerializationFailed,
            e.to_string(),
            Arc::clone(&ctx.request_id),
            Arc::clone(&ctx.client_ip),
        )
    })?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, view_val))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/externalize-net/sites/{id}",
    params(("id" = String, Path, description = "Site ID")),
    responses((status = 200, description = "Delete web site", body = bool)),
    security(("jwt" = [])),
    tag = "ExternalizeNetHosting"
)]
pub async fn delete_site(
    Extension(ctx): Extension<RequestContext>,
    Extension(manager): Extension<Arc<WebsiteRuntimeManager>>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    manager
        .delete_site(&id)
        .await
        .map_err(|e| map_manager_error(&ctx, e))?;
    let true_val = serde_json::to_value(true).map_err(|e| {
        AppError::new(
            ErrorCode::SerializationFailed,
            e.to_string(),
            Arc::clone(&ctx.request_id),
            Arc::clone(&ctx.client_ip),
        )
    })?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, true_val))
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TestUpstreamPayload {
    pub upstream: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TestUpstreamResult {
    pub success: bool,
    pub message: String,
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/externalize-net/test-upstream",
    request_body = TestUpstreamPayload,
    responses((status = 200, description = "Test proxy upstream connection", body = TestUpstreamResult)),
    security(("jwt" = [])),
    tag = "ExternalizeNetHosting"
)]
pub async fn test_upstream(
    Extension(ctx): Extension<RequestContext>,
    Json(payload): Json<TestUpstreamPayload>,
) -> Result<impl IntoResponse, AppError> {
    let upstream = payload.upstream.trim();
    if upstream.is_empty() {
        return Err(AppError::new(
            ErrorCode::InvalidParameter,
            "upstream is empty",
            Arc::clone(&ctx.request_id),
            Arc::clone(&ctx.client_ip),
        ));
    }
    let url = match reqwest::Url::parse(upstream) {
        Ok(v) => v,
        Err(e) => {
            let result = serde_json::to_value(TestUpstreamResult {
                success: false,
                message: format!("Invalid URL: {}", e),
            })
            .map_err(|se| {
                AppError::internal(
                    se.to_string(),
                    Arc::clone(&ctx.request_id),
                    Arc::clone(&ctx.client_ip),
                )
            })?;
            return Ok(Resp::ok(ctx.request_id, ctx.client_ip, result));
        }
    };
    let host = match url.host_str() {
        Some(v) => v,
        None => {
            return Err(AppError::new(
                ErrorCode::InvalidParameter,
                "invalid host in upstream URL",
                Arc::clone(&ctx.request_id),
                Arc::clone(&ctx.client_ip),
            ));
        }
    };
    let port = match url.port_or_known_default() {
        Some(v) => v,
        None => {
            return Err(AppError::new(
                ErrorCode::InvalidParameter,
                "unable to resolve upstream port",
                Arc::clone(&ctx.request_id),
                Arc::clone(&ctx.client_ip),
            ));
        }
    };

    let success = match tokio::time::timeout(
        std::time::Duration::from_secs(5),
        tokio::net::TcpStream::connect((host, port)),
    )
    .await
    {
        Ok(Ok(_)) => true,
        Ok(Err(e)) => {
            yh_console_log::yhlog(
                "warn",
                &format!("Upstream test failed for {}:{}: {}", host, port, e),
            );
            false
        }
        Err(_) => {
            yh_console_log::yhlog(
                "warn",
                &format!("Upstream test timed out for {}:{}", host, port),
            );
            false
        }
    };
    let result = TestUpstreamResult {
        success,
        message: if success {
            "Connected successfully".to_string()
        } else {
            "Connection failed or timed out".to_string()
        },
    };
    let data = serde_json::to_value(result).map_err(|e| {
        AppError::new(
            ErrorCode::SerializationFailed,
            e.to_string(),
            Arc::clone(&ctx.request_id),
            Arc::clone(&ctx.client_ip),
        )
    })?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/externalize-net/reload",
    responses((status = 200, description = "Reload website runtime", body = ReloadResult)),
    security(("jwt" = [])),
    tag = "ExternalizeNetHosting"
)]
pub async fn reload_runtime(
    Extension(ctx): Extension<RequestContext>,
    Extension(manager): Extension<Arc<WebsiteRuntimeManager>>,
) -> Result<impl IntoResponse, AppError> {
    manager
        .reload_from_db()
        .await
        .map_err(|e| map_manager_error(&ctx, e))?;
    let data = serde_json::to_value(ReloadResult { success: true }).map_err(|e| {
        AppError::new(
            ErrorCode::SerializationFailed,
            e.to_string(),
            Arc::clone(&ctx.request_id),
            Arc::clone(&ctx.client_ip),
        )
    })?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}
