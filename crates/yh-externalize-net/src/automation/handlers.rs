use crate::acme_service;
use crate::asset_service;
use crate::ddns_service;
use crate::entities::{
    domain_cert_run_log, domain_certificate, domain_ddns_entry, domain_ddns_run_log,
    domain_provider_account, domain_zerossl_account,
};
use axum::{
    Json,
    extract::{Extension, Path, Query},
    response::IntoResponse,
};
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::fs;
use utoipa::{IntoParams, ToSchema};
use yh_api_middlewares::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProviderAccountPayload {
    pub name: String,
    pub provider_key: String,
    pub credential_json_enc: String,
    pub config_json: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DdnsEntryPayload {
    pub name: String,
    pub enabled: bool,
    pub provider_account_id: String,
    pub zone: String,
    pub host: String,
    pub fqdn: String,
    pub ttl: i32,
    pub proxied: bool,
    pub ipv4_enabled: bool,
    pub ipv6_enabled: bool,
    pub ipv4_source_json: String,
    pub ipv6_source_json: String,
    pub webhook_json: String,
    pub force_update: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CertificatePayload {
    pub name: String,
    pub enabled: bool,
    pub auto_renew: bool,
    pub ca_provider: String,
    pub challenge_type: String,
    pub domains_json: String,
    pub provider_account_id: Option<String>,
    pub dns_config_json: String,
    pub account_email: String,
    pub export_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CertRunAllCheckPayload {
    #[serde(default)]
    pub force_update: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CertPlanPayload {
    #[serde(default)]
    pub force_update: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProviderTestDnsPayload {
    pub zone: String,
    #[serde(default)]
    pub host: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProviderTestDnsResult {
    pub fqdn: String,
    pub status: String,
    pub message: String,
    pub observed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProviderTestAuthResult {
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CertTestDns01Result {
    pub fqdn: String,
    pub status: String,
    pub message: String,
    pub observed: bool,
}

#[derive(Debug, Clone)]
struct ProviderAuthTestCacheItem {
    status: String,
    message: String,
    checked_at: chrono::DateTime<chrono::Utc>,
}

static PROVIDER_AUTH_TEST_CACHE: once_cell::sync::OnceCell<
    tokio::sync::Mutex<std::collections::HashMap<String, ProviderAuthTestCacheItem>>,
> = once_cell::sync::OnceCell::new();

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CertPreflightItem {
    pub key: String,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CertPreflightResult {
    pub cert_id: String,
    pub name: String,
    pub overall_status: String,
    pub items: Vec<CertPreflightItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ZeroSslAccountPayload {
    pub name: String,
    pub eab_kid: String,
    pub eab_hmac_key: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ZeroSslAccountView {
    pub id: String,
    pub name: String,
    pub eab_kid: String,
    pub enabled: bool,
    pub has_eab_hmac_key: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProviderAccountView {
    pub id: String,
    pub name: String,
    pub provider_key: String,
    pub config_json: String,
    pub enabled: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub has_credential: bool,
    pub auth_ok: bool,
    pub auth_error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth_test_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth_test_message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth_test_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DdnsPlanRequest {
    #[serde(default)]
    pub ids: Option<Vec<String>>,
    #[serde(default)]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CertificateView {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub auto_renew: bool,
    pub ca_provider: String,
    pub challenge_type: String,
    pub domains_json: String,
    pub provider_account_id: Option<String>,
    pub dns_config_json: String,
    pub account_email: String,
    pub export_path: Option<String>,
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
    pub last_issue_at: Option<chrono::DateTime<chrono::Utc>>,
    pub last_renew_at: Option<chrono::DateTime<chrono::Utc>>,
    pub last_status: Option<String>,
    pub last_error: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub has_account_key: bool,
    pub has_cert_key: bool,
    pub has_cert_pem: bool,
    pub has_fullchain_pem: bool,
}

fn map_db_error(ctx: &RequestContext, err: impl ToString) -> AppError {
    AppError::new(
        ErrorCode::OperationNotSupported,
        err.to_string(),
        Arc::<str>::from(ctx.request_id.as_ref()),
        Arc::<str>::from(ctx.client_ip.as_ref()),
    )
}

fn invalid_parameter(ctx: &RequestContext, message: impl Into<String>) -> AppError {
    AppError::new(
        ErrorCode::InvalidParameter,
        message.into(),
        Arc::<str>::from(ctx.request_id.as_ref()),
        Arc::<str>::from(ctx.client_ip.as_ref()),
    )
}

fn normalize_non_empty(value: &str, field: &str, ctx: &RequestContext) -> Result<String, AppError> {
    let normalized = value.trim();
    if normalized.is_empty() {
        return Err(invalid_parameter(
            ctx,
            format!("{} must not be empty", field),
        ));
    }
    Ok(normalized.to_string())
}

fn validate_json_text(value: &str, field: &str, ctx: &RequestContext) -> Result<(), AppError> {
    serde_json::from_str::<serde_json::Value>(value)
        .map(|_| ())
        .map_err(|e| invalid_parameter(ctx, format!("{} must be valid json: {}", field, e)))
}

#[derive(Debug, Deserialize, ToSchema, IntoParams)]
pub struct PageQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct PageResp<T> {
    pub items: Vec<T>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}

fn validate_domain_name_like(
    value: &str,
    field: &str,
    ctx: &RequestContext,
) -> Result<(), AppError> {
    if value.len() > 253 {
        return Err(invalid_parameter(ctx, format!("{} is too long", field)));
    }
    if value.contains(' ') {
        return Err(invalid_parameter(
            ctx,
            format!("{} must not contain spaces", field),
        ));
    }
    if value.starts_with('.') || value.ends_with('.') || !value.contains('.') {
        return Err(invalid_parameter(
            ctx,
            format!("{} is not a valid domain-like value", field),
        ));
    }
    Ok(())
}

fn expected_fqdn(zone: &str, host: &str) -> String {
    if host == "@" {
        zone.to_string()
    } else {
        format!("{}.{}", host, zone)
    }
}

async fn validate_provider_for_ddns(
    db: &DatabaseConnection,
    provider_account_id: &str,
    ctx: &RequestContext,
) -> Result<(), AppError> {
    let provider = domain_provider_account::Entity::find_by_id(provider_account_id.to_string())
        .one(db)
        .await
        .map_err(|e| map_db_error(ctx, e))?
        .ok_or_else(|| invalid_parameter(ctx, "provider_account_id does not exist"))?;
    let normalized = crate::provider_executor::normalize_provider_key(&provider.provider_key);
    let profiles = crate::provider_catalog::builtin_provider_profiles();
    let profile = profiles
        .iter()
        .find(|p| p.key == normalized)
        .ok_or_else(|| {
            invalid_parameter(ctx, "provider_account_id references unsupported provider")
        })?;
    if !crate::provider_executor::provider_supported_for_ddns(profile) {
        return Err(invalid_parameter(ctx, "provider does not support ddns"));
    }
    if !provider.enabled {
        return Err(invalid_parameter(ctx, "provider account is disabled"));
    }
    Ok(())
}

async fn validate_provider_for_acme(
    db: &DatabaseConnection,
    provider_account_id: &str,
    ctx: &RequestContext,
) -> Result<(), AppError> {
    let provider = domain_provider_account::Entity::find_by_id(provider_account_id.to_string())
        .one(db)
        .await
        .map_err(|e| map_db_error(ctx, e))?
        .ok_or_else(|| invalid_parameter(ctx, "provider_account_id does not exist"))?;
    let normalized = crate::provider_executor::normalize_provider_key(&provider.provider_key);
    let profiles = crate::provider_catalog::builtin_provider_profiles();
    let profile = profiles
        .iter()
        .find(|p| p.key == normalized)
        .ok_or_else(|| {
            invalid_parameter(ctx, "provider_account_id references unsupported provider")
        })?;
    if !crate::provider_executor::provider_supported_for_acme(profile) {
        return Err(invalid_parameter(
            ctx,
            "provider does not support acme dns01",
        ));
    }
    if !provider.enabled {
        return Err(invalid_parameter(ctx, "provider account is disabled"));
    }
    Ok(())
}

fn validate_http01_webroot(dns_config_json: &str, ctx: &RequestContext) -> Result<(), AppError> {
    let value = serde_json::from_str::<serde_json::Value>(dns_config_json).map_err(|e| {
        invalid_parameter(ctx, format!("dns_config_json must be valid json: {}", e))
    })?;
    let Some(obj) = value.as_object() else {
        return Err(invalid_parameter(
            ctx,
            "dns_config_json must be json object",
        ));
    };
    let webroot = obj
        .get("http_webroot")
        .or_else(|| obj.get("webroot"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|v| !v.is_empty());
    if webroot.is_none() {
        return Err(invalid_parameter(
            ctx,
            "http01 challenge requires dns_config_json.webroot or dns_config_json.http_webroot",
        ));
    }
    Ok(())
}

fn validate_dns01_zone(dns_config_json: &str, ctx: &RequestContext) -> Result<(), AppError> {
    let cfg_value: serde_json::Value = serde_json::from_str(dns_config_json).map_err(|e| {
        invalid_parameter(ctx, format!("dns_config_json must be json object: {}", e))
    })?;
    let obj = cfg_value
        .as_object()
        .ok_or_else(|| invalid_parameter(ctx, "dns_config_json must be json object"))?;
    let zone = obj
        .get("dns_zone")
        .or_else(|| obj.get("zone"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");
    if zone.is_empty() {
        return Err(invalid_parameter(
            ctx,
            "dns01 requires dns_config_json.dns_zone",
        ));
    }
    Ok(())
}

fn read_zerossl_eab_pair_from_json(json_text: &str) -> Option<(String, String)> {
    let value = serde_json::from_str::<serde_json::Value>(json_text).ok()?;
    let obj = value.as_object()?;
    let pick = |keys: &[&str]| -> Option<String> {
        keys.iter().find_map(|key| {
            obj.get(*key)
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(|v| v.to_string())
        })
    };
    let kid = pick(&["zerossl_eab_kid", "eab_kid", "kid"])?;
    let hmac = pick(&["zerossl_eab_hmac_key", "eab_hmac_key", "hmac_key", "hmac"])?;
    Some((kid, hmac))
}

async fn validate_zerossl_eab_required(
    db: &DatabaseConnection,
    dns_config_json: &str,
    provider_account_id: Option<&str>,
    ctx: &RequestContext,
) -> Result<(), AppError> {
    if read_zerossl_eab_pair_from_json(dns_config_json).is_some() {
        return Ok(());
    }
    let cfg_value = serde_json::from_str::<serde_json::Value>(dns_config_json).map_err(|e| {
        invalid_parameter(ctx, format!("dns_config_json must be valid json: {}", e))
    })?;
    if let Some(obj) = cfg_value.as_object()
        && let Some(zerossl_account_id) = obj
            .get("zerossl_account_id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|v| !v.is_empty())
    {
        let row = domain_zerossl_account::Entity::find_by_id(zerossl_account_id.to_string())
            .one(db)
            .await
            .map_err(|e| map_db_error(ctx, e))?
            .ok_or_else(|| invalid_parameter(ctx, "zerossl_account_id does not exist"))?;
        if !row.enabled {
            return Err(invalid_parameter(ctx, "zerossl account is disabled"));
        }
        if !row.eab_kid.trim().is_empty() && !row.eab_hmac_key_enc.trim().is_empty() {
            return Ok(());
        }
    }
    if let Some(provider_id) = provider_account_id {
        let provider = domain_provider_account::Entity::find_by_id(provider_id.to_string())
            .one(db)
            .await
            .map_err(|e| map_db_error(ctx, e))?
            .ok_or_else(|| invalid_parameter(ctx, "provider_account_id does not exist"))?;
        if read_zerossl_eab_pair_from_json(&provider.config_json).is_some() {
            return Ok(());
        }
    }
    Err(invalid_parameter(
        ctx,
        "zerossl requires EAB kid/hmac in dns_config_json or provider account config_json",
    ))
}

async fn provider_view(model: domain_provider_account::Model) -> ProviderAccountView {
    let has_credential = !model.credential_json_enc.trim().is_empty();
    let mut auth_ok = false;
    let mut auth_error: Option<String> = None;

    if !has_credential {
        auth_error = Some("missing credentials".to_string());
    } else {
        match crate::secret_crypto::decrypt_for_runtime(&model.credential_json_enc).await {
            Ok(decrypted) => match crate::provider_executor::validate_provider_auth(
                &model.provider_key,
                &decrypted,
                &model.config_json,
            ) {
                Ok(()) => {
                    auth_ok = true;
                }
                Err(e) => {
                    auth_error = Some(e);
                }
            },
            Err(e) => {
                auth_error = Some(e);
            }
        }
    }

    let (auth_test_status, auth_test_message, auth_test_at) = {
        let map = PROVIDER_AUTH_TEST_CACHE
            .get_or_init(|| tokio::sync::Mutex::new(std::collections::HashMap::new()));
        let guard = map.lock().await;
        match guard.get(model.id.as_str()) {
            Some(item) => (
                Some(item.status.clone()),
                Some(item.message.clone()),
                Some(item.checked_at),
            ),
            None => (None, None, None),
        }
    };

    ProviderAccountView {
        id: model.id,
        name: model.name,
        provider_key: model.provider_key,
        config_json: model.config_json,
        enabled: model.enabled,
        created_at: model.created_at,
        updated_at: model.updated_at,
        has_credential,
        auth_ok,
        auth_error,
        auth_test_status,
        auth_test_message,
        auth_test_at,
    }
}

fn cert_view(model: domain_certificate::Model) -> CertificateView {
    CertificateView {
        id: model.id,
        name: model.name,
        enabled: model.enabled,
        auto_renew: model.auto_renew,
        ca_provider: model.ca_provider,
        challenge_type: model.challenge_type,
        domains_json: model.domains_json,
        provider_account_id: model.provider_account_id,
        dns_config_json: model.dns_config_json,
        account_email: model.account_email,
        export_path: model.export_path,
        expires_at: model.expires_at,
        last_issue_at: model.last_issue_at,
        last_renew_at: model.last_renew_at,
        last_status: model.last_status,
        last_error: model.last_error,
        created_at: model.created_at,
        updated_at: model.updated_at,
        has_account_key: model
            .account_key_pem_enc
            .as_ref()
            .is_some_and(|v| !v.trim().is_empty()),
        has_cert_key: model
            .cert_key_pem_enc
            .as_ref()
            .is_some_and(|v| !v.trim().is_empty()),
        has_cert_pem: model
            .cert_pem
            .as_ref()
            .is_some_and(|v| !v.trim().is_empty()),
        has_fullchain_pem: model
            .fullchain_pem
            .as_ref()
            .is_some_and(|v| !v.trim().is_empty()),
    }
}

fn zerossl_view(model: domain_zerossl_account::Model) -> ZeroSslAccountView {
    ZeroSslAccountView {
        id: model.id,
        name: model.name,
        eab_kid: model.eab_kid,
        enabled: model.enabled,
        has_eab_hmac_key: !model.eab_hmac_key_enc.trim().is_empty(),
        created_at: model.created_at,
        updated_at: model.updated_at,
    }
}

async fn ensure_provider_unique(
    db: &DatabaseConnection,
    provider_key: &str,
    name: &str,
    credential_json_enc: &str,
    exclude_id: Option<&str>,
    ctx: &RequestContext,
) -> Result<(), AppError> {

    let mut name_query = domain_provider_account::Entity::find()
        .filter(domain_provider_account::Column::ProviderKey.eq(provider_key.to_string()))
        .filter(domain_provider_account::Column::Name.eq(name.to_string()));
    if let Some(id) = exclude_id {
        name_query = name_query.filter(domain_provider_account::Column::Id.ne(id.to_string()));
    }
    if name_query
        .one(db)
        .await
        .map_err(|e| map_db_error(ctx, e))?
        .is_some()
    {
        return Err(invalid_parameter(
            ctx,
            format!(
                "Provider account name '{}' already exists for provider '{}'",
                name, provider_key
            ),
        ));
    }


    if !credential_json_enc.is_empty() && credential_json_enc != "{}" {
        let all_providers = domain_provider_account::Entity::find()
            .filter(domain_provider_account::Column::ProviderKey.eq(provider_key.to_string()))
            .all(db)
            .await
            .map_err(|e| map_db_error(ctx, e))?;

        for p in all_providers {
            if let Some(id) = exclude_id
                && p.id == id
            {
                continue;
            }

            if let Ok(existing_cred) =
                crate::secret_crypto::decrypt_for_runtime(&p.credential_json_enc).await
                && existing_cred == credential_json_enc
            {
                return Err(invalid_parameter(
                    ctx,
                    format!(
                        "A provider account with the same credentials already exists: '{}'",
                        p.name
                    ),
                ));
            }
        }
    }

    Ok(())
}

async fn ensure_zerossl_name_unique(
    db: &DatabaseConnection,
    name: &str,
    exclude_id: Option<&str>,
    ctx: &RequestContext,
) -> Result<(), AppError> {
    let mut query = domain_zerossl_account::Entity::find()
        .filter(domain_zerossl_account::Column::Name.eq(name.to_string()));
    if let Some(id) = exclude_id {
        query = query.filter(domain_zerossl_account::Column::Id.ne(id.to_string()));
    }
    if query
        .one(db)
        .await
        .map_err(|e| map_db_error(ctx, e))?
        .is_some()
    {
        return Err(invalid_parameter(
            ctx,
            format!("ZeroSSL account name '{}' already exists", name),
        ));
    }
    Ok(())
}

async fn ensure_ddns_unique(
    db: &DatabaseConnection,
    _provider_account_id: &str,
    fqdn: &str,
    exclude_id: Option<&str>,
    ctx: &RequestContext,
) -> Result<(), AppError> {
    let mut query = domain_ddns_entry::Entity::find()
        .filter(domain_ddns_entry::Column::Fqdn.eq(fqdn.to_ascii_lowercase()));

    if let Some(id) = exclude_id {
        query = query.filter(domain_ddns_entry::Column::Id.ne(id.to_string()));
    }

    if let Some(existing) = query.one(db).await.map_err(|e| map_db_error(ctx, e))? {
        return Err(invalid_parameter(
            ctx,
            format!(
                "Domain '{}' is already used by DDNS entry '{}' (provider account id: {})",
                fqdn, existing.name, existing.provider_account_id
            ),
        ));
    }
    Ok(())
}

async fn ensure_cert_unique(
    db: &DatabaseConnection,
    name: &str,
    domains_json: &str,
    exclude_id: Option<&str>,
    ctx: &RequestContext,
) -> Result<(), AppError> {

    let mut name_query = domain_certificate::Entity::find()
        .filter(domain_certificate::Column::Name.eq(name.to_string()));
    if let Some(id) = exclude_id {
        name_query = name_query.filter(domain_certificate::Column::Id.ne(id.to_string()));
    }
    if name_query
        .one(db)
        .await
        .map_err(|e| map_db_error(ctx, e))?
        .is_some()
    {
        return Err(invalid_parameter(
            ctx,
            format!("Certificate name '{}' already exists", name),
        ));
    }


    let new_domains: Vec<String> = serde_json::from_str(domains_json).map_err(|e| {
        invalid_parameter(
            ctx,
            format!("domains_json must be a valid string array: {}", e),
        )
    })?;
    let all_certs = domain_certificate::Entity::find()
        .all(db)
        .await
        .map_err(|e| map_db_error(ctx, e))?;
    for cert in all_certs {
        if let Some(id) = exclude_id
            && cert.id == id
        {
            continue;
        }
        let existing_domains: Vec<String> =
            serde_json::from_str(&cert.domains_json).map_err(|e| {
                invalid_parameter(
                    ctx,
                    format!(
                        "existing domains_json is invalid for cert '{}': {}",
                        cert.name, e
                    ),
                )
            })?;
        for d in &new_domains {
            if existing_domains.contains(d) {
                return Err(invalid_parameter(
                    ctx,
                    format!(
                        "Domain '{}' is already included in certificate '{}'",
                        d, cert.name
                    ),
                ));
            }
        }
    }

    Ok(())
}

fn preflight_push(
    items: &mut Vec<CertPreflightItem>,
    key: &str,
    status: &str,
    message: impl Into<String>,
) {
    items.push(CertPreflightItem {
        key: key.to_string(),
        status: status.to_string(),
        message: message.into(),
    });
}

fn preflight_overall(items: &[CertPreflightItem]) -> String {
    let mut has_fail = false;
    let mut has_warn = false;
    for it in items {
        match it.status.as_str() {
            "fail" => has_fail = true,
            "warn" => has_warn = true,
            _ => {}
        }
    }
    if has_fail {
        "fail".to_string()
    } else if has_warn {
        "warn".to_string()
    } else {
        "ok".to_string()
    }
}

fn validate_provider_payload(
    payload: &ProviderAccountPayload,
    ctx: &RequestContext,
) -> Result<(String, String, String, String), AppError> {
    let name = normalize_non_empty(&payload.name, "name", ctx)?;
    if name.len() > 128 {
        return Err(invalid_parameter(ctx, "name is too long"));
    }

    let provider_key = crate::provider_executor::normalize_provider_key(&payload.provider_key);
    if provider_key.is_empty() {
        return Err(invalid_parameter(ctx, "provider_key must not be empty"));
    }
    let profiles = crate::provider_catalog::builtin_provider_profiles();
    if !profiles.iter().any(|p| p.key == provider_key) {
        return Err(invalid_parameter(
            ctx,
            "provider_key is not in builtin provider profiles",
        ));
    }

    let credential_json_enc =
        normalize_non_empty(&payload.credential_json_enc, "credential_json_enc", ctx)?;
    validate_json_text(&credential_json_enc, "credential_json_enc", ctx)?;
    let config_json = payload.config_json.trim().to_string();
    validate_json_text(&config_json, "config_json", ctx)?;

    if let Err(e) = crate::provider_executor::validate_provider_auth(
        &provider_key,
        &credential_json_enc,
        &config_json,
    ) {
        return Err(invalid_parameter(ctx, e));
    }

    Ok((name, provider_key, credential_json_enc, config_json))
}

fn validate_provider_payload_for_update(
    payload: &ProviderAccountPayload,
    ctx: &RequestContext,
) -> Result<(String, String, Option<String>, String), AppError> {
    let name = normalize_non_empty(&payload.name, "name", ctx)?;
    if name.len() > 128 {
        return Err(invalid_parameter(ctx, "name is too long"));
    }

    let provider_key = crate::provider_executor::normalize_provider_key(&payload.provider_key);
    if provider_key.is_empty() {
        return Err(invalid_parameter(ctx, "provider_key must not be empty"));
    }
    let profiles = crate::provider_catalog::builtin_provider_profiles();
    if !profiles.iter().any(|p| p.key == provider_key) {
        return Err(invalid_parameter(
            ctx,
            "provider_key is not in builtin provider profiles",
        ));
    }

    let credential_json_enc = {
        let trimmed = payload.credential_json_enc.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    };

    let config_json = payload.config_json.trim().to_string();
    validate_json_text(&config_json, "config_json", ctx)?;

    if let Some(v) = credential_json_enc.as_ref() {
        validate_json_text(v, "credential_json_enc", ctx)?;
    }

    Ok((name, provider_key, credential_json_enc, config_json))
}

async fn validate_ddns_payload(
    db: &DatabaseConnection,
    payload: &DdnsEntryPayload,
    ctx: &RequestContext,
) -> Result<(String, String, String, String, String, String, String), AppError> {
    let name = normalize_non_empty(&payload.name, "name", ctx)?;
    if name.len() > 128 {
        return Err(invalid_parameter(ctx, "name is too long"));
    }
    if payload.ttl < 60 || payload.ttl > 86400 {
        return Err(invalid_parameter(ctx, "ttl must be between 60 and 86400"));
    }
    if !payload.ipv4_enabled && !payload.ipv6_enabled {
        return Err(invalid_parameter(
            ctx,
            "at least one of ipv4_enabled or ipv6_enabled must be true",
        ));
    }

    let provider_account_id =
        normalize_non_empty(&payload.provider_account_id, "provider_account_id", ctx)?;
    validate_provider_for_ddns(db, &provider_account_id, ctx).await?;

    let zone = normalize_non_empty(&payload.zone, "zone", ctx)?.to_ascii_lowercase();
    validate_domain_name_like(&zone, "zone", ctx)?;

    let host = normalize_non_empty(&payload.host, "host", ctx)?.to_ascii_lowercase();
    if host.contains(' ') {
        return Err(invalid_parameter(ctx, "host must not contain spaces"));
    }

    let fqdn = normalize_non_empty(&payload.fqdn, "fqdn", ctx)?.to_ascii_lowercase();
    validate_domain_name_like(&fqdn, "fqdn", ctx)?;

    let expected = expected_fqdn(&zone, &host);
    if fqdn != expected {
        return Err(invalid_parameter(
            ctx,
            format!("fqdn must match zone+host (expected: {})", expected),
        ));
    }

    let ipv4_source_json = payload.ipv4_source_json.trim().to_string();
    let ipv6_source_json = payload.ipv6_source_json.trim().to_string();
    let webhook_json = payload.webhook_json.trim().to_string();
    validate_json_text(&ipv4_source_json, "ipv4_source_json", ctx)?;
    validate_json_text(&ipv6_source_json, "ipv6_source_json", ctx)?;
    validate_json_text(&webhook_json, "webhook_json", ctx)?;

    Ok((
        name,
        provider_account_id,
        zone,
        host,
        fqdn,
        ipv4_source_json,
        ipv6_source_json,
    ))
}

async fn validate_cert_payload(
    db: &DatabaseConnection,
    payload: &CertificatePayload,
    ctx: &RequestContext,
) -> Result<
    (
        String,
        String,
        String,
        String,
        String,
        Option<String>,
        String,
        Option<String>,
    ),
    AppError,
> {
    let name = normalize_non_empty(&payload.name, "name", ctx)?;
    if name.len() > 128 {
        return Err(invalid_parameter(ctx, "name is too long"));
    }

    let mut ca_provider =
        normalize_non_empty(&payload.ca_provider, "ca_provider", ctx)?.to_ascii_lowercase();
    ca_provider = match ca_provider.as_str() {
        "letsencrypt" | "let'sencrypt" => "letsencrypt".to_string(),
        "letsencrypt-staging" | "letsencrypt_test" | "letsencrypt-test" => {
            "letsencrypt-staging".to_string()
        }
        "zerossl" | "zero_ssl" | "zero-ssl" => "zerossl".to_string(),
        _ => {
            return Err(invalid_parameter(
                ctx,
                "ca_provider must be letsencrypt, letsencrypt-staging, or zerossl",
            ));
        }
    };
    let challenge_type =
        normalize_non_empty(&payload.challenge_type, "challenge_type", ctx)?.to_ascii_lowercase();
    if challenge_type != "dns01" && challenge_type != "http01" {
        return Err(invalid_parameter(
            ctx,
            "challenge_type must be dns01 or http01",
        ));
    }

    let domains_json = payload.domains_json.trim().to_string();
    let domains = serde_json::from_str::<Vec<String>>(&domains_json).map_err(|e| {
        invalid_parameter(
            ctx,
            format!("domains_json must be json string array: {}", e),
        )
    })?;
    if domains.is_empty() {
        return Err(invalid_parameter(
            ctx,
            "domains_json must contain at least one domain",
        ));
    }
    for domain in &domains {
        validate_domain_name_like(
            &domain.trim().to_ascii_lowercase(),
            "domains_json item",
            ctx,
        )?;
    }

    let dns_config_json = payload.dns_config_json.trim().to_string();
    validate_json_text(&dns_config_json, "dns_config_json", ctx)?;

    let account_email = normalize_non_empty(&payload.account_email, "account_email", ctx)?;
    if !account_email.contains('@') {
        return Err(invalid_parameter(ctx, "account_email is invalid"));
    }

    let provider_account_id = payload.provider_account_id.as_ref().and_then(|v| {
        let trimmed = v.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    });

    if challenge_type == "dns01" {
        let provider_id = provider_account_id.as_ref().ok_or_else(|| {
            invalid_parameter(
                ctx,
                "provider_account_id is required when challenge_type is dns01",
            )
        })?;
        validate_provider_for_acme(db, provider_id, ctx).await?;
        validate_dns01_zone(&dns_config_json, ctx)?;
    } else {
        validate_http01_webroot(&dns_config_json, ctx)?;
    }
    if ca_provider == "zerossl" {
        validate_zerossl_eab_required(db, &dns_config_json, provider_account_id.as_deref(), ctx)
            .await?;
    }

    let export_path = payload.export_path.as_ref().and_then(|value| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    });

    Ok((
        name,
        ca_provider,
        challenge_type,
        domains_json,
        dns_config_json,
        provider_account_id,
        account_email,
        export_path,
    ))
}

async fn export_certificate_files(
    cert: &domain_certificate::Model,
) -> Result<serde_json::Value, String> {
    let export_root = match cert
        .export_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(v) => v,
        None => {
            return Ok(serde_json::json!({
                "status": "skipped",
                "reason": "export_path is empty",
            }));
        }
    };

    let fullchain = cert
        .fullchain_pem
        .as_deref()
        .or(cert.cert_pem.as_deref())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "certificate PEM content is missing".to_string())?;

    let private_key_enc_or_plain = cert
        .cert_key_pem_enc
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "certificate private key content is missing".to_string())?;
    let private_key = crate::secret_crypto::decrypt_for_runtime(private_key_enc_or_plain).await?;

    let cert_only = match cert.cert_pem.as_deref() {
        Some(v) => v,
        None => fullchain,
    };

    let mut dir = PathBuf::from(export_root);
    dir.push(&cert.id);
    fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("create export directory failed: {}", e))?;

    let cert_path = dir.join("cert.pem");
    let fullchain_path = dir.join("fullchain.pem");
    let key_path = dir.join("privkey.pem");

    fs::write(&cert_path, cert_only)
        .await
        .map_err(|e| format!("write cert.pem failed: {}", e))?;
    fs::write(&fullchain_path, fullchain)
        .await
        .map_err(|e| format!("write fullchain.pem failed: {}", e))?;
    fs::write(&key_path, private_key)
        .await
        .map_err(|e| format!("write privkey.pem failed: {}", e))?;

    Ok(serde_json::json!({
        "cert_path": cert_path.to_string_lossy(),
        "fullchain_path": fullchain_path.to_string_lossy(),
        "key_path": key_path.to_string_lossy(),
        "status": "success"
    }))
}

#[utoipa::path(get, path = "/api/v1/admin/externalize-net/providers/profiles", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn list_provider_profiles(
    Extension(ctx): Extension<RequestContext>,
) -> Result<impl IntoResponse, AppError> {
    let profiles = crate::provider_catalog::builtin_provider_profiles();
    let data = serde_json::to_value(profiles).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(get, path = "/api/v1/admin/externalize-net/providers/accounts", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn list_provider_accounts(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
) -> Result<impl IntoResponse, AppError> {
    let rows = domain_provider_account::Entity::find()
        .all(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let mut views = Vec::with_capacity(rows.len());
    for row in rows {
        views.push(provider_view(row).await);
    }
    let data = serde_json::to_value(views).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/providers/accounts", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn create_provider_account(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Json(payload): Json<ProviderAccountPayload>,
) -> Result<impl IntoResponse, AppError> {
    let (name, provider_key, credential_json_enc, config_json) =
        validate_provider_payload(&payload, &ctx)?;
    ensure_provider_unique(
        db.as_ref(),
        &provider_key,
        &name,
        &credential_json_enc,
        None,
        &ctx,
    )
    .await?;
    let credential_json_enc = crate::secret_crypto::encrypt_for_storage(&credential_json_enc)
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let now = Utc::now();
    let id = uuid::Uuid::now_v7().to_string();
    let model = domain_provider_account::ActiveModel {
        id: Set(id),
        name: Set(name),
        provider_key: Set(provider_key),
        credential_json_enc: Set(credential_json_enc),
        config_json: Set(config_json),
        enabled: Set(payload.enabled),
        created_at: Set(now),
        updated_at: Set(now),
    }
    .insert(db.as_ref())
    .await
    .map_err(|e| map_db_error(&ctx, e))?;
    let view = provider_view(model).await;
    let data = serde_json::to_value(view).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(put, path = "/api/v1/admin/externalize-net/providers/accounts/{id}", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn update_provider_account(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
    Json(payload): Json<ProviderAccountPayload>,
) -> Result<impl IntoResponse, AppError> {
    let (name, provider_key, credential_json_enc, config_json) =
        validate_provider_payload_for_update(&payload, &ctx)?;
    ensure_provider_unique(db.as_ref(), &provider_key, &name, "", Some(&id), &ctx).await?;
    let model = domain_provider_account::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .ok_or_else(|| map_db_error(&ctx, "provider account not found"))?;
    let existing_decrypted = match crate::secret_crypto::decrypt_for_runtime(
        model.credential_json_enc.as_str(),
    )
    .await
    {
        Ok(v) => v,
        Err(e) => {

            yh_console_log::yhlog(
                "warn",
                &format!(
                    "[req_id={}] Failed to decrypt existing provider credentials (fallback to empty object): {}",
                    ctx.request_id, e
                ),
            );
            "{}".to_string()
        }
    };


    let existing_value: serde_json::Value = match serde_json::from_str(&existing_decrypted) {
        Ok(v) => v,
        Err(e) => {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "[req_id={}] Existing provider credentials are not valid json (fallback to empty object): {}",
                    ctx.request_id, e
                ),
            );
            serde_json::json!({})
        }
    };
    let mut merged = existing_value
        .as_object()
        .cloned()
        .unwrap_or_else(serde_json::Map::new);

    let mut patch_non_empty = false;
    if let Some(credential_json_enc) = credential_json_enc {
        let patch_value: serde_json::Value =
            serde_json::from_str(&credential_json_enc).map_err(|e| {
                invalid_parameter(
                    &ctx,
                    format!("credential_json_enc must be valid json: {}", e),
                )
            })?;
        let patch_obj = patch_value
            .as_object()
            .cloned()
            .ok_or_else(|| invalid_parameter(&ctx, "credential_json_enc must be a json object"))?;

        for (k, v) in patch_obj {

            if v.as_str().is_some_and(|s| s.trim().is_empty()) {
                continue;
            }
            patch_non_empty = true;
            merged.insert(k, v);
        }
    }


    if payload.enabled {
        let merged_raw = serde_json::to_string(&merged).map_err(|e| {
            invalid_parameter(
                &ctx,
                format!("credential_json_enc must be valid json: {}", e),
            )
        })?;
        if let Err(e) = crate::provider_executor::validate_provider_auth(
            provider_key.as_str(),
            merged_raw.as_str(),
            config_json.as_str(),
        ) {
            return Err(invalid_parameter(&ctx, e));
        }
        if patch_non_empty {
            let encrypted = crate::secret_crypto::encrypt_for_storage(merged_raw.as_str())
                .await
                .map_err(|e| map_db_error(&ctx, e))?;
            let mut active: domain_provider_account::ActiveModel = model.into();
            active.name = Set(name);
            active.provider_key = Set(provider_key);
            active.config_json = Set(config_json);
            active.enabled = Set(payload.enabled);
            active.credential_json_enc = Set(encrypted);
            active.updated_at = Set(Utc::now());
            let updated = active
                .update(db.as_ref())
                .await
                .map_err(|e| map_db_error(&ctx, e))?;
            let view = provider_view(updated).await;
            let data = serde_json::to_value(view).map_err(|e| map_db_error(&ctx, e))?;
            return Ok(Resp::ok(ctx.request_id, ctx.client_ip, data));
        }
    }

    let mut active: domain_provider_account::ActiveModel = model.into();
    active.name = Set(name);
    active.provider_key = Set(provider_key);
    active.config_json = Set(config_json);
    active.enabled = Set(payload.enabled);
    active.updated_at = Set(Utc::now());
    let updated = active
        .update(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let view = provider_view(updated).await;
    let data = serde_json::to_value(view).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(delete, path = "/api/v1/admin/externalize-net/providers/accounts/{id}", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn delete_provider_account(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let ddns_ref_count = domain_ddns_entry::Entity::find()
        .filter(domain_ddns_entry::Column::ProviderAccountId.eq(id.as_str()))
        .all(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .len();
    if ddns_ref_count > 0 {
        return Err(invalid_parameter(
            &ctx,
            format!(
                "provider account is referenced by {} ddns entries",
                ddns_ref_count
            ),
        ));
    }
    let cert_ref_count = domain_certificate::Entity::find()
        .filter(domain_certificate::Column::ProviderAccountId.eq(id.as_str()))
        .all(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .len();
    if cert_ref_count > 0 {
        return Err(invalid_parameter(
            &ctx,
            format!(
                "provider account is referenced by {} certificates",
                cert_ref_count
            ),
        ));
    }

    let model = domain_provider_account::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .ok_or_else(|| map_db_error(&ctx, "provider account not found"))?;
    let active: domain_provider_account::ActiveModel = model.into();
    active
        .delete(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(
        ctx.request_id,
        ctx.client_ip,
        serde_json::json!(true),
    ))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/providers/accounts/{id}/test-dns", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn test_provider_dns(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
    Json(payload): Json<ProviderTestDnsPayload>,
) -> Result<impl IntoResponse, AppError> {
    let zone = normalize_non_empty(&payload.zone, "zone", &ctx)?.to_ascii_lowercase();
    validate_domain_name_like(&zone, "zone", &ctx)?;

    let host = payload.host.as_deref().unwrap_or("_fileuni_verify");
    let host = host.trim().to_ascii_lowercase();
    if host.contains(' ') {
        return Err(invalid_parameter(&ctx, "host must not contain spaces"));
    }
    let fqdn = expected_fqdn(&zone, &host);

    let model = domain_provider_account::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .ok_or_else(|| map_db_error(&ctx, "provider account not found"))?;
    let normalized_provider_key =
        crate::provider_executor::normalize_provider_key(&model.provider_key);

    let token = format!("fileuni-{}", uuid::Uuid::now_v7());
    let ttl = 120;


    let upsert = crate::provider_executor::upsert_dns_record(
        crate::provider_executor::UpsertDnsRecordRequest {
            provider_key: model.provider_key.as_str(),
            credential_json_enc: model.credential_json_enc.as_str(),
            config_json: model.config_json.as_str(),
            zone: zone.as_str(),
            fqdn: fqdn.as_str(),
            kind: crate::provider_executor::DnsRecordKind::Txt,
            content: token.as_str(),
            ttl,
            proxied: false,
        },
    )
    .await
    .map_err(|e| invalid_parameter(&ctx, e))?;


    let cfg_arc = crate::config::get_externalize_net_config()
        .ok_or_else(|| map_db_error(&ctx, "externalize_net config manager is not initialized"))?;
    let guard = cfg_arc.read().await;
    let allow_insecure_tls = yh_config_infra::config_require_clone!(
        guard.externalize_net.allow_insecure_tls,
        "externalize_net",
        "allow_insecure_tls"
    );
    let timeout_sec = yh_config_infra::config_require_clone!(
        guard.externalize_net.request_timeout_sec,
        "externalize_net",
        "request_timeout_sec"
    );
    let dns_servers = yh_config_infra::config_require_slice!(
        guard.externalize_net.dns_servers,
        "externalize_net",
        "dns_servers"
    )
    .to_vec();
    let client = crate::dns_probe::build_http_client(&crate::dns_probe::DnsProbeConfig {
        allow_insecure_tls,
        timeout_sec,
    })
    .await
    .map_err(|e| map_db_error(&ctx, e))?;

    let observed = if normalized_provider_key == "callback" {
        false
    } else {
        crate::dns_probe::wait_for_txt_value(
            &client,
            &dns_servers,
            fqdn.as_str(),
            token.as_str(),
            20,
            2,
        )
        .await
        .unwrap_or(false)
    };


    let _ = crate::provider_executor::delete_dns_record(
        crate::provider_executor::DeleteDnsRecordRequest {
            provider_key: model.provider_key.as_str(),
            credential_json_enc: model.credential_json_enc.as_str(),
            config_json: model.config_json.as_str(),
            zone: zone.as_str(),
            fqdn: fqdn.as_str(),
            kind: crate::provider_executor::DnsRecordKind::Txt,
            content: Some(token.as_str()),
            ttl: Some(ttl),
        },
    )
    .await;

    let message = if observed {
        format!("ok: {} (propagation observed)", upsert.message)
    } else if normalized_provider_key == "callback" {
        format!(
            "ok: {} (callback provider simulated, propagation skipped)",
            upsert.message
        )
    } else {
        format!("ok: {} (propagation not observed yet)", upsert.message)
    };
    let data = serde_json::to_value(ProviderTestDnsResult {
        fqdn,
        status: "success".to_string(),
        message,
        observed,
    })
    .map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/providers/accounts/{id}/test-auth", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn test_provider_auth(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let model = domain_provider_account::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .ok_or_else(|| map_db_error(&ctx, "provider account not found"))?;

    let result = crate::provider_executor::test_provider_auth(
        crate::provider_executor::TestProviderAuthRequest {
            provider_key: model.provider_key.as_str(),
            credential_json_enc: model.credential_json_enc.as_str(),
            config_json: model.config_json.as_str(),
        },
    )
    .await
    .map_err(|e| map_db_error(&ctx, e))?;


    {
        let map = PROVIDER_AUTH_TEST_CACHE
            .get_or_init(|| tokio::sync::Mutex::new(std::collections::HashMap::new()));
        let mut guard = map.lock().await;
        guard.insert(
            model.id.clone(),
            ProviderAuthTestCacheItem {
                status: result.status.clone(),
                message: result.message.clone(),
                checked_at: chrono::Utc::now(),
            },
        );
    }

    let data = serde_json::to_value(ProviderTestAuthResult {
        status: result.status,
        message: result.message,
    })
    .map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(get, path = "/api/v1/admin/externalize-net/zerossl/accounts", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn list_zerossl_accounts(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
) -> Result<impl IntoResponse, AppError> {
    let rows = domain_zerossl_account::Entity::find()
        .all(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let views = rows.into_iter().map(zerossl_view).collect::<Vec<_>>();
    let data = serde_json::to_value(views).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/zerossl/accounts", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn create_zerossl_account(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Json(payload): Json<ZeroSslAccountPayload>,
) -> Result<impl IntoResponse, AppError> {
    let name = normalize_non_empty(&payload.name, "name", &ctx)?;
    let eab_kid = normalize_non_empty(&payload.eab_kid, "eab_kid", &ctx)?;
    let eab_hmac_key = normalize_non_empty(&payload.eab_hmac_key, "eab_hmac_key", &ctx)?;
    ensure_zerossl_name_unique(db.as_ref(), &name, None, &ctx).await?;
    let hmac_enc = crate::secret_crypto::encrypt_for_storage(&eab_hmac_key)
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let now = Utc::now();
    let model = domain_zerossl_account::ActiveModel {
        id: Set(uuid::Uuid::now_v7().to_string()),
        name: Set(name),
        eab_kid: Set(eab_kid),
        eab_hmac_key_enc: Set(hmac_enc),
        enabled: Set(payload.enabled),
        created_at: Set(now),
        updated_at: Set(now),
    }
    .insert(db.as_ref())
    .await
    .map_err(|e| map_db_error(&ctx, e))?;
    let data = serde_json::to_value(zerossl_view(model)).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(put, path = "/api/v1/admin/externalize-net/zerossl/accounts/{id}", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn update_zerossl_account(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
    Json(payload): Json<ZeroSslAccountPayload>,
) -> Result<impl IntoResponse, AppError> {
    let name = normalize_non_empty(&payload.name, "name", &ctx)?;
    let eab_kid = normalize_non_empty(&payload.eab_kid, "eab_kid", &ctx)?;
    ensure_zerossl_name_unique(db.as_ref(), &name, Some(&id), &ctx).await?;
    let model = domain_zerossl_account::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .ok_or_else(|| map_db_error(&ctx, "zerossl account not found"))?;
    let mut active: domain_zerossl_account::ActiveModel = model.into();
    active.name = Set(name);
    active.eab_kid = Set(eab_kid);
    if !payload.eab_hmac_key.trim().is_empty() {
        let hmac_enc = crate::secret_crypto::encrypt_for_storage(payload.eab_hmac_key.trim())
            .await
            .map_err(|e| map_db_error(&ctx, e))?;
        active.eab_hmac_key_enc = Set(hmac_enc);
    }
    active.enabled = Set(payload.enabled);
    active.updated_at = Set(Utc::now());
    let updated = active
        .update(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let data = serde_json::to_value(zerossl_view(updated)).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(delete, path = "/api/v1/admin/externalize-net/zerossl/accounts/{id}", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn delete_zerossl_account(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let model = domain_zerossl_account::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .ok_or_else(|| map_db_error(&ctx, "zerossl account not found"))?;
    let active: domain_zerossl_account::ActiveModel = model.into();
    active
        .delete(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(
        ctx.request_id,
        ctx.client_ip,
        serde_json::json!(true),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/externalize-net/ddns/entries",
    params(PageQuery),
    security(("jwt" = [])),
    tag = "ExternalizeNetAutomation"
)]
pub async fn list_ddns_entries(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Query(q): Query<PageQuery>,
) -> Result<impl IntoResponse, AppError> {
    let page = q.page.unwrap_or(1).max(1);
    let page_size = q.page_size.unwrap_or(20).clamp(1, 100);

    let total = domain_ddns_entry::Entity::find()
        .count(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let paginator = domain_ddns_entry::Entity::find()
        .order_by_desc(domain_ddns_entry::Column::UpdatedAt)
        .paginate(db.as_ref(), page_size);
    let rows = paginator
        .fetch_page(page.saturating_sub(1))
        .await
        .map_err(|e| map_db_error(&ctx, e))?;

    let data = serde_json::to_value(PageResp {
        items: rows,
        total,
        page,
        page_size,
    })
    .map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/externalize-net/ddns/entries/{id}/logs",
    params(("id" = String, Path, description = "DDNS entry ID"), PageQuery),
    security(("jwt" = [])),
    tag = "ExternalizeNetAutomation"
)]
pub async fn list_ddns_entry_logs(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
    Query(q): Query<PageQuery>,
) -> Result<impl IntoResponse, AppError> {
    let page = q.page.unwrap_or(1).max(1);
    let page_size = q.page_size.unwrap_or(20).clamp(1, 100);

    let total = domain_ddns_run_log::Entity::find()
        .filter(domain_ddns_run_log::Column::DdnsEntryId.eq(id.as_str()))
        .count(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let paginator = domain_ddns_run_log::Entity::find()
        .filter(domain_ddns_run_log::Column::DdnsEntryId.eq(id.as_str()))
        .order_by_desc(domain_ddns_run_log::Column::RunAt)
        .paginate(db.as_ref(), page_size);
    let rows = paginator
        .fetch_page(page.saturating_sub(1))
        .await
        .map_err(|e| map_db_error(&ctx, e))?;

    let data = serde_json::to_value(PageResp {
        items: rows,
        total,
        page,
        page_size,
    })
    .map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/ddns/entries/{id}/check", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn check_ddns_entry_now(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let result = ddns_service::check_entry_now(db.as_ref(), id.as_str())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let data = serde_json::to_value(result).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/ddns/entries/{id}/inspect", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn inspect_ddns_entry_now(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let result = ddns_service::inspect_entry_now(db.as_ref(), id.as_str())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let data = serde_json::to_value(result).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/ddns/plan", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn plan_ddns(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Json(payload): Json<DdnsPlanRequest>,
) -> Result<impl IntoResponse, AppError> {
    let result = ddns_service::plan_entries(
        db.as_ref(),
        ddns_service::DdnsPlanPayload {
            ids: payload.ids,
            limit: payload.limit,
        },
    )
    .await
    .map_err(|e| map_db_error(&ctx, e))?;
    let data = serde_json::to_value(result).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/ddns/entries", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn create_ddns_entry(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Json(payload): Json<DdnsEntryPayload>,
) -> Result<impl IntoResponse, AppError> {
    let total = domain_ddns_entry::Entity::find()
        .count(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    if total >= 100 {
        return Err(invalid_parameter(
            &ctx,
            "ddns entries limit reached (max=100)",
        ));
    }

    let (name, provider_account_id, zone, host, fqdn, ipv4_source_json, ipv6_source_json) =
        validate_ddns_payload(db.as_ref(), &payload, &ctx).await?;
    ensure_ddns_unique(db.as_ref(), &provider_account_id, &fqdn, None, &ctx).await?;
    let webhook_json = payload.webhook_json.trim().to_string();
    let now = Utc::now();
    let model = domain_ddns_entry::ActiveModel {
        id: Set(uuid::Uuid::now_v7().to_string()),
        name: Set(name),
        enabled: Set(payload.enabled),
        provider_account_id: Set(provider_account_id),
        zone: Set(zone),
        host: Set(host),
        fqdn: Set(fqdn),
        ttl: Set(payload.ttl),
        proxied: Set(payload.proxied),
        ipv4_enabled: Set(payload.ipv4_enabled),
        ipv6_enabled: Set(payload.ipv6_enabled),
        ipv4_source_json: Set(ipv4_source_json),
        ipv6_source_json: Set(ipv6_source_json),
        webhook_json: Set(webhook_json),
        force_update: Set(payload.force_update),
        last_ipv4: Set(None),
        last_ipv6: Set(None),
        last_status: Set(None),
        last_error: Set(None),
        last_run_at: Set(None),
        created_at: Set(now),
        updated_at: Set(now),
    }
    .insert(db.as_ref())
    .await
    .map_err(|e| map_db_error(&ctx, e))?;


    let data = serde_json::to_value(model).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(put, path = "/api/v1/admin/externalize-net/ddns/entries/{id}", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn update_ddns_entry(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
    Json(payload): Json<DdnsEntryPayload>,
) -> Result<impl IntoResponse, AppError> {
    let (name, provider_account_id, zone, host, fqdn, ipv4_source_json, ipv6_source_json) =
        validate_ddns_payload(db.as_ref(), &payload, &ctx).await?;
    ensure_ddns_unique(db.as_ref(), &provider_account_id, &fqdn, Some(&id), &ctx).await?;
    let webhook_json = payload.webhook_json.trim().to_string();
    let model = domain_ddns_entry::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .ok_or_else(|| map_db_error(&ctx, "ddns entry not found"))?;
    let mut active: domain_ddns_entry::ActiveModel = model.into();
    active.name = Set(name);
    active.enabled = Set(payload.enabled);
    active.provider_account_id = Set(provider_account_id);
    active.zone = Set(zone);
    active.host = Set(host);
    active.fqdn = Set(fqdn);
    active.ttl = Set(payload.ttl);
    active.proxied = Set(payload.proxied);
    active.ipv4_enabled = Set(payload.ipv4_enabled);
    active.ipv6_enabled = Set(payload.ipv6_enabled);
    active.ipv4_source_json = Set(ipv4_source_json);
    active.ipv6_source_json = Set(ipv6_source_json);
    active.webhook_json = Set(webhook_json);
    active.force_update = Set(payload.force_update);
    active.updated_at = Set(Utc::now());
    let updated = active
        .update(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let data = serde_json::to_value(updated).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(delete, path = "/api/v1/admin/externalize-net/ddns/entries/{id}", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn delete_ddns_entry(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let model = domain_ddns_entry::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .ok_or_else(|| map_db_error(&ctx, "ddns entry not found"))?;
    let active: domain_ddns_entry::ActiveModel = model.into();
    active
        .delete(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(
        ctx.request_id,
        ctx.client_ip,
        serde_json::json!(true),
    ))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/ddns/entries/{id}/run", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn run_ddns_entry_now(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let result = ddns_service::run_entry_now(db.as_ref(), &id)
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let data = serde_json::to_value(result).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/ddns/run-all", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn run_ddns_all_now(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
) -> Result<impl IntoResponse, AppError> {
    let result = ddns_service::run_all_now(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let data = serde_json::to_value(result).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/externalize-net/certs",
    params(PageQuery),
    security(("jwt" = [])),
    tag = "ExternalizeNetAutomation"
)]
pub async fn list_certs(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Query(q): Query<PageQuery>,
) -> Result<impl IntoResponse, AppError> {
    let page = q.page.unwrap_or(1).max(1);
    let page_size = q.page_size.unwrap_or(20).clamp(1, 100);

    let total = domain_certificate::Entity::find()
        .count(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;

    let paginator = domain_certificate::Entity::find()
        .order_by_desc(domain_certificate::Column::UpdatedAt)
        .paginate(db.as_ref(), page_size);
    let rows = paginator
        .fetch_page(page.saturating_sub(1))
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let views = rows.into_iter().map(cert_view).collect::<Vec<_>>();
    let data = serde_json::to_value(PageResp {
        items: views,
        total,
        page,
        page_size,
    })
    .map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/externalize-net/certs/{id}/logs",
    params(("id" = String, Path, description = "Certificate ID"), PageQuery),
    security(("jwt" = [])),
    tag = "ExternalizeNetAutomation"
)]
pub async fn list_cert_logs(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
    Query(q): Query<PageQuery>,
) -> Result<impl IntoResponse, AppError> {
    let page = q.page.unwrap_or(1).max(1);
    let page_size = q.page_size.unwrap_or(20).clamp(1, 100);

    let total = domain_cert_run_log::Entity::find()
        .filter(domain_cert_run_log::Column::CertId.eq(id.as_str()))
        .count(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let paginator = domain_cert_run_log::Entity::find()
        .filter(domain_cert_run_log::Column::CertId.eq(id.as_str()))
        .order_by_desc(domain_cert_run_log::Column::RunAt)
        .paginate(db.as_ref(), page_size);
    let rows = paginator
        .fetch_page(page.saturating_sub(1))
        .await
        .map_err(|e| map_db_error(&ctx, e))?;

    let data = serde_json::to_value(PageResp {
        items: rows,
        total,
        page,
        page_size,
    })
    .map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/certs", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn create_cert(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Json(payload): Json<CertificatePayload>,
) -> Result<impl IntoResponse, AppError> {
    let (
        name,
        ca_provider,
        challenge_type,
        domains_json,
        dns_config_json,
        provider_account_id,
        account_email,
        export_path,
    ) = validate_cert_payload(db.as_ref(), &payload, &ctx).await?;
    ensure_cert_unique(db.as_ref(), &name, &domains_json, None, &ctx).await?;
    let now = Utc::now();
    let model = domain_certificate::ActiveModel {
        id: Set(uuid::Uuid::now_v7().to_string()),
        name: Set(name),
        enabled: Set(payload.enabled),
        auto_renew: Set(payload.auto_renew),
        ca_provider: Set(ca_provider),
        challenge_type: Set(challenge_type),
        domains_json: Set(domains_json),
        provider_account_id: Set(provider_account_id),
        dns_config_json: Set(dns_config_json),
        account_email: Set(account_email),
        account_key_pem_enc: Set(None),
        cert_key_pem_enc: Set(None),
        cert_pem: Set(None),
        fullchain_pem: Set(None),
        export_path: Set(export_path),
        expires_at: Set(None),
        last_issue_at: Set(None),
        last_renew_at: Set(None),
        last_status: Set(None),
        last_error: Set(None),
        created_at: Set(now),
        updated_at: Set(now),
    }
    .insert(db.as_ref())
    .await
    .map_err(|e| map_db_error(&ctx, e))?;
    let data = serde_json::to_value(cert_view(model)).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(put, path = "/api/v1/admin/externalize-net/certs/{id}", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn update_cert(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
    Json(payload): Json<CertificatePayload>,
) -> Result<impl IntoResponse, AppError> {
    let (
        name,
        ca_provider,
        challenge_type,
        domains_json,
        dns_config_json,
        provider_account_id,
        account_email,
        export_path,
    ) = validate_cert_payload(db.as_ref(), &payload, &ctx).await?;
    ensure_cert_unique(db.as_ref(), &name, &domains_json, Some(&id), &ctx).await?;
    let model = domain_certificate::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .ok_or_else(|| map_db_error(&ctx, "certificate not found"))?;
    let mut active: domain_certificate::ActiveModel = model.into();
    active.name = Set(name);
    active.enabled = Set(payload.enabled);
    active.auto_renew = Set(payload.auto_renew);
    active.ca_provider = Set(ca_provider);
    active.challenge_type = Set(challenge_type);
    active.domains_json = Set(domains_json);
    active.provider_account_id = Set(provider_account_id);
    active.dns_config_json = Set(dns_config_json);
    active.account_email = Set(account_email);
    active.export_path = Set(export_path);
    active.updated_at = Set(Utc::now());
    let updated = active
        .update(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let data = serde_json::to_value(cert_view(updated)).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(delete, path = "/api/v1/admin/externalize-net/certs/{id}", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn delete_cert(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let model = domain_certificate::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .ok_or_else(|| map_db_error(&ctx, "certificate not found"))?;
    let active: domain_certificate::ActiveModel = model.into();
    active
        .delete(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(
        ctx.request_id,
        ctx.client_ip,
        serde_json::json!(true),
    ))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/certs/{id}/run", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn run_cert_now(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let result = acme_service::run_cert_now(db.as_ref(), &id)
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let data = serde_json::to_value(result).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/certs/run-all-check", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn run_certs_check_now(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Json(payload): Json<CertRunAllCheckPayload>,
) -> Result<impl IntoResponse, AppError> {
    let cfg_arc = crate::config::get_externalize_net_config()
        .ok_or_else(|| map_db_error(&ctx, "externalize_net config manager is not initialized"))?;
    let guard = cfg_arc.read().await;
    let renew_before_days = yh_config_infra::config_require_clone!(
        guard.externalize_net.acme_renew_before_days,
        "externalize_net",
        "acme_renew_before_days"
    );

    let result =
        acme_service::run_renewal_check_now(db.as_ref(), renew_before_days, payload.force_update)
            .await
            .map_err(|e| map_db_error(&ctx, e))?;
    let data = serde_json::json!({
        "renew_before_days": renew_before_days,
        "force_update": payload.force_update,
        "results": result,
    });
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/certs/plan", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn plan_certs(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Json(payload): Json<CertPlanPayload>,
) -> Result<impl IntoResponse, AppError> {
    let cfg_arc = crate::config::get_externalize_net_config()
        .ok_or_else(|| map_db_error(&ctx, "externalize_net config manager is not initialized"))?;
    let cfg = cfg_arc.read().await;
    let renew_before_days = yh_config_infra::config_require_clone!(
        cfg.externalize_net.acme_renew_before_days,
        "externalize_net",
        "acme_renew_before_days"
    );

    let result = crate::acme_service::plan_renewal_check_now(
        db.as_ref(),
        renew_before_days,
        payload.force_update,
    )
    .await
    .map_err(|e| map_db_error(&ctx, e))?;
    let data = serde_json::to_value(result).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(get, path = "/api/v1/admin/externalize-net/certs/{id}/download", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn download_cert(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let model = domain_certificate::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .ok_or_else(|| map_db_error(&ctx, "certificate not found"))?;
    let data = serde_json::json!({
        "cert_pem": model.cert_pem,
        "fullchain_pem": model.fullchain_pem,
        "has_private_key": model.cert_key_pem_enc.as_ref().is_some_and(|v| !v.trim().is_empty()),
    });
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/certs/{id}/export", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn export_cert(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let model = domain_certificate::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .ok_or_else(|| map_db_error(&ctx, "certificate not found"))?;
    let export_result = export_certificate_files(&model)
        .await
        .map_err(|e| map_db_error(&ctx, e))?;

    let mut active: domain_certificate::ActiveModel = model.into();
    active.last_status = Set(Some("success".to_string()));
    active.last_error = Set(None);
    active.updated_at = Set(Utc::now());
    let updated = active
        .update(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;

    let data = serde_json::json!({
        "id": updated.id,
        "export_path": updated.export_path,
        "result": export_result,
    });
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/certs/{id}/check", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn check_cert_now(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let cert = domain_certificate::Entity::find_by_id(id.clone())
        .one(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .ok_or_else(|| invalid_parameter(&ctx, "certificate not found"))?;

    let mut items: Vec<CertPreflightItem> = Vec::new();


    if cert.account_email.trim().is_empty() {
        preflight_push(
            &mut items,
            "account_email",
            "fail",
            "account_email is required",
        );
    } else {
        preflight_push(&mut items, "account_email", "ok", "account_email is set");
    }

    let ca_provider = cert.ca_provider.trim().to_ascii_lowercase();
    match ca_provider.as_str() {
        "letsencrypt" | "letsencrypt_staging" | "zerossl" => {
            preflight_push(
                &mut items,
                "ca_provider",
                "ok",
                format!("ca_provider={}", ca_provider),
            );
        }
        other => {
            preflight_push(
                &mut items,
                "ca_provider",
                "fail",
                format!("unsupported ca_provider={}", other),
            );
        }
    }


    let domains: Result<Vec<String>, _> = serde_json::from_str(&cert.domains_json);
    let domains = match domains {
        Ok(v) if !v.is_empty() => v,
        Ok(_) => {
            preflight_push(
                &mut items,
                "domains",
                "fail",
                "domains_json must be non-empty array",
            );
            Vec::new()
        }
        Err(e) => {
            preflight_push(
                &mut items,
                "domains",
                "fail",
                format!("domains_json invalid: {}", e),
            );
            Vec::new()
        }
    };
    for d in &domains {
        let dn = d.trim();
        if dn.is_empty() {
            preflight_push(
                &mut items,
                "domains",
                "fail",
                "domain contains empty string",
            );
            continue;
        }
        let dn_norm = dn.trim_start_matches("*.");
        if let Err(e) = validate_domain_name_like(dn_norm, "domain", &ctx) {
            preflight_push(&mut items, "domains", "fail", e.message);
        }
    }
    if !domains.is_empty() {
        preflight_push(
            &mut items,
            "domains",
            "ok",
            format!("domains_count={}", domains.len()),
        );
    }


    let dns_cfg_val: serde_json::Value = match serde_json::from_str(&cert.dns_config_json) {
        Ok(v) => v,
        Err(e) => {
            preflight_push(
                &mut items,
                "dns_config_json",
                "fail",
                format!("dns_config_json invalid: {}", e),
            );
            serde_json::json!({})
        }
    };
    let dns_cfg_obj = dns_cfg_val.as_object();
    if dns_cfg_obj.is_none() {
        preflight_push(
            &mut items,
            "dns_config_json",
            "fail",
            "dns_config_json must be json object",
        );
    }

    let challenge = cert.challenge_type.trim().to_ascii_lowercase();
    match challenge.as_str() {
        "dns01" | "http01" => {
            preflight_push(
                &mut items,
                "challenge_type",
                "ok",
                format!("challenge_type={}", challenge),
            );
        }
        other => {
            preflight_push(
                &mut items,
                "challenge_type",
                "fail",
                format!("unsupported challenge_type={}", other),
            );
        }
    }


    if challenge == "http01" && domains.iter().any(|d| d.trim_start().starts_with("*.")) {
        preflight_push(
            &mut items,
            "wildcard",
            "fail",
            "wildcard domains require dns01 (http01 cannot validate wildcard)",
        );
    }

    if challenge == "dns01" && !domains.is_empty() {
        let names = domains
            .iter()
            .map(|d| {
                let base = d.trim().trim_start_matches("*.").to_ascii_lowercase();
                format!("_acme-challenge.{}", base)
            })
            .collect::<Vec<_>>();
        preflight_push(
            &mut items,
            "dns01_record_names",
            "ok",
            format!("will upsert TXT at: {}", names.join(", ")),
        );
    }

    if challenge == "dns01" {

        let Some(provider_account_id) = cert
            .provider_account_id
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        else {
            preflight_push(
                &mut items,
                "provider_account_id",
                "fail",
                "provider_account_id is required for dns01",
            );
            let data = serde_json::to_value(CertPreflightResult {
                cert_id: cert.id,
                name: cert.name,
                overall_status: preflight_overall(&items),
                items,
            })
            .map_err(|e| map_db_error(&ctx, e))?;
            return Ok(Resp::ok(ctx.request_id, ctx.client_ip, data));
        };
        let provider = domain_provider_account::Entity::find_by_id(provider_account_id.to_string())
            .one(db.as_ref())
            .await
            .map_err(|e| map_db_error(&ctx, e))?
            .ok_or_else(|| invalid_parameter(&ctx, "provider_account_id does not exist"))?;

        if !provider.enabled {
            preflight_push(
                &mut items,
                "provider_account",
                "fail",
                "provider account is disabled",
            );
        }

        let normalized = crate::provider_executor::normalize_provider_key(&provider.provider_key);
        let profiles = crate::provider_catalog::builtin_provider_profiles();
        if let Some(profile) = profiles.iter().find(|p| p.key == normalized) {
            if !crate::provider_executor::provider_supported_for_acme(profile) {
                preflight_push(
                    &mut items,
                    "provider_account",
                    "fail",
                    "provider does not support acme dns01",
                );
            } else {
                preflight_push(
                    &mut items,
                    "provider_account",
                    "ok",
                    format!("provider={}", profile.name),
                );
            }
        } else {
            preflight_push(
                &mut items,
                "provider_account",
                "fail",
                "provider key is not supported",
            );
        }


        match crate::secret_crypto::decrypt_for_runtime(&provider.credential_json_enc).await {
            Ok(raw) => {
                if let Err(e) = crate::provider_executor::validate_provider_auth(
                    provider.provider_key.as_str(),
                    raw.as_str(),
                    provider.config_json.as_str(),
                ) {
                    preflight_push(&mut items, "provider_auth", "fail", e);
                } else {
                    preflight_push(
                        &mut items,
                        "provider_auth",
                        "ok",
                        "provider auth looks valid",
                    );
                }
            }
            Err(e) => preflight_push(
                &mut items,
                "provider_auth",
                "fail",
                format!("decrypt credential failed: {}", e),
            ),
        }


        let dns_zone = dns_cfg_obj
            .and_then(|o| o.get("dns_zone").or_else(|| o.get("zone")))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("");
        if dns_zone.is_empty() {
            preflight_push(
                &mut items,
                "dns_zone",
                "fail",
                "dns01 requires dns_config_json.dns_zone",
            );
        } else {
            preflight_push(
                &mut items,
                "dns_zone",
                "ok",
                format!("dns_zone={}", dns_zone),
            );


            let zone_norm = dns_zone.trim().trim_end_matches('.').to_ascii_lowercase();
            for d in &domains {
                let base = d
                    .trim()
                    .trim_end_matches('.')
                    .trim_start_matches("*.")
                    .to_ascii_lowercase();
                if base.is_empty() {
                    continue;
                }
                if base != zone_norm && !base.ends_with(&format!(".{}", zone_norm)) {
                    preflight_push(
                        &mut items,
                        "dns_zone",
                        "fail",
                        format!("dns_zone '{}' does not match domain '{}'", zone_norm, base),
                    );
                }
            }
        }


        if ca_provider == "zerossl" {
            if let Err(e) = validate_zerossl_eab_required(
                db.as_ref(),
                &cert.dns_config_json,
                cert.provider_account_id.as_deref(),
                &ctx,
            )
            .await
            {
                preflight_push(&mut items, "zerossl_eab", "fail", e.message);
            } else {
                preflight_push(&mut items, "zerossl_eab", "ok", "zerossl eab is configured");
            }
        }
    }

    if challenge == "http01" {
        let webroot = dns_cfg_obj
            .and_then(|o| o.get("http_webroot").or_else(|| o.get("webroot")))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("");
        if webroot.is_empty() {
            preflight_push(
                &mut items,
                "webroot",
                "fail",
                "http01 requires dns_config_json.webroot (or http_webroot)",
            );
        } else {

            match fs::metadata(webroot).await {
                Ok(meta) => {
                    if meta.is_dir() {
                        preflight_push(&mut items, "webroot", "ok", format!("webroot={}", webroot));
                    } else {
                        preflight_push(&mut items, "webroot", "fail", "webroot is not a directory");
                    }
                }
                Err(e) => {
                    preflight_push(
                        &mut items,
                        "webroot",
                        "warn",
                        format!("webroot cannot be accessed: {}", e),
                    );
                }
            }
        }
    }


    if let Some(p) = cert
        .export_path
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        match fs::metadata(p).await {
            Ok(meta) => {
                if meta.is_dir() {
                    preflight_push(
                        &mut items,
                        "export_path",
                        "ok",
                        format!("export_path={}", p),
                    );
                } else {
                    preflight_push(
                        &mut items,
                        "export_path",
                        "warn",
                        "export_path is not a directory",
                    );
                }
            }
            Err(e) => preflight_push(
                &mut items,
                "export_path",
                "warn",
                format!("export_path cannot be accessed: {}", e),
            ),
        }
    } else {
        preflight_push(
            &mut items,
            "export_path",
            "ok",
            "export_path is empty (skip export)",
        );
    }

    let overall_status = preflight_overall(&items);
    let data = serde_json::to_value(CertPreflightResult {
        cert_id: cert.id,
        name: cert.name,
        overall_status,
        items,
    })
    .map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(post, path = "/api/v1/admin/externalize-net/certs/{id}/test-dns01", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn test_cert_dns01(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let cert = domain_certificate::Entity::find_by_id(id.clone())
        .one(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .ok_or_else(|| invalid_parameter(&ctx, "certificate not found"))?;

    let challenge = cert.challenge_type.trim().to_ascii_lowercase();
    if challenge != "dns01" {
        return Err(invalid_parameter(
            &ctx,
            "only dns01 certificate can run test-dns01",
        ));
    }

    let domains: Vec<String> = serde_json::from_str(&cert.domains_json)
        .map_err(|e| invalid_parameter(&ctx, format!("domains_json invalid: {}", e)))?;
    let first = domains
        .iter()
        .map(|v| v.trim())
        .find(|v| !v.is_empty())
        .ok_or_else(|| invalid_parameter(&ctx, "domains_json must be non-empty array"))?;
    let base = first.trim_start_matches("*.");
    validate_domain_name_like(base, "domain", &ctx)?;

    let provider_account_id = cert
        .provider_account_id
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| invalid_parameter(&ctx, "provider_account_id is required for dns01"))?;
    let provider = domain_provider_account::Entity::find_by_id(provider_account_id.to_string())
        .one(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?
        .ok_or_else(|| invalid_parameter(&ctx, "provider_account_id does not exist"))?;

    if !provider.enabled {
        return Err(invalid_parameter(&ctx, "provider account is disabled"));
    }


    let dns_cfg_val: serde_json::Value = serde_json::from_str(&cert.dns_config_json)
        .map_err(|e| invalid_parameter(&ctx, format!("dns_config_json invalid: {}", e)))?;
    let dns_zone = dns_cfg_val
        .as_object()
        .and_then(|o| o.get("dns_zone").or_else(|| o.get("zone")))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");
    if dns_zone.is_empty() {
        return Err(invalid_parameter(
            &ctx,
            "dns01 requires dns_config_json.dns_zone",
        ));
    }

    let fqdn = format!(
        "_acme-challenge.{}",
        base.trim_end_matches('.').to_ascii_lowercase()
    );
    let token = format!("fileuni-{}", uuid::Uuid::now_v7());
    let ttl = 120;

    let upsert = crate::provider_executor::upsert_dns_record(
        crate::provider_executor::UpsertDnsRecordRequest {
            provider_key: provider.provider_key.as_str(),
            credential_json_enc: provider.credential_json_enc.as_str(),
            config_json: provider.config_json.as_str(),
            zone: dns_zone,
            fqdn: fqdn.as_str(),
            kind: crate::provider_executor::DnsRecordKind::Txt,
            content: token.as_str(),
            ttl,
            proxied: false,
        },
    )
    .await
    .map_err(|e| invalid_parameter(&ctx, e))?;

    let cfg_arc = crate::config::get_externalize_net_config()
        .ok_or_else(|| map_db_error(&ctx, "externalize_net config manager is not initialized"))?;
    let guard = cfg_arc.read().await;
    let allow_insecure_tls = yh_config_infra::config_require_clone!(
        guard.externalize_net.allow_insecure_tls,
        "externalize_net",
        "allow_insecure_tls"
    );
    let timeout_sec = yh_config_infra::config_require_clone!(
        guard.externalize_net.request_timeout_sec,
        "externalize_net",
        "request_timeout_sec"
    );
    let dns_servers = yh_config_infra::config_require_slice!(
        guard.externalize_net.dns_servers,
        "externalize_net",
        "dns_servers"
    )
    .to_vec();
    let wait_sec = yh_config_infra::config_require_clone!(
        guard.externalize_net.dns_propagation_wait_sec,
        "externalize_net",
        "dns_propagation_wait_sec"
    )
    .min(120);
    let poll_interval_sec = yh_config_infra::config_require_clone!(
        guard.externalize_net.challenge_poll_interval_sec,
        "externalize_net",
        "challenge_poll_interval_sec"
    );

    let client = crate::dns_probe::build_http_client(&crate::dns_probe::DnsProbeConfig {
        allow_insecure_tls,
        timeout_sec,
    })
    .await
    .map_err(|e| map_db_error(&ctx, e))?;

    let observed = crate::dns_probe::wait_for_txt_value(
        &client,
        &dns_servers,
        fqdn.as_str(),
        token.as_str(),
        wait_sec,
        poll_interval_sec,
    )
    .await
    .unwrap_or(false);


    let _ = crate::provider_executor::delete_dns_record(
        crate::provider_executor::DeleteDnsRecordRequest {
            provider_key: provider.provider_key.as_str(),
            credential_json_enc: provider.credential_json_enc.as_str(),
            config_json: provider.config_json.as_str(),
            zone: dns_zone,
            fqdn: fqdn.as_str(),
            kind: crate::provider_executor::DnsRecordKind::Txt,
            content: Some(token.as_str()),
            ttl: Some(ttl),
        },
    )
    .await;

    let message = if observed {
        format!("ok: {} (propagation observed)", upsert.message)
    } else {
        format!("ok: {} (propagation not observed yet)", upsert.message)
    };
    let data = serde_json::to_value(CertTestDns01Result {
        fqdn,
        status: "success".to_string(),
        message,
        observed,
    })
    .map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(get, path = "/api/v1/admin/externalize-net/assets/domains", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn list_domain_assets(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
) -> Result<impl IntoResponse, AppError> {
    let items = asset_service::list_domains(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let data = serde_json::to_value(items).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[utoipa::path(get, path = "/api/v1/admin/externalize-net/assets/certs", security(("jwt" = [])), tag = "ExternalizeNetAutomation")]
pub async fn list_cert_assets(
    Extension(db): Extension<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
) -> Result<impl IntoResponse, AppError> {
    let items = asset_service::list_certs(db.as_ref())
        .await
        .map_err(|e| map_db_error(&ctx, e))?;
    let data = serde_json::to_value(items).map_err(|e| map_db_error(&ctx, e))?;
    Ok(Resp::ok(ctx.request_id, ctx.client_ip, data))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use sea_orm::{ActiveModelTrait, ActiveValue::Set, Database};
    use yh_api_middlewares::RequestContext;

    fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
        match result {
            Ok(v) => v,
            Err(e) => panic!("{}: {}", context, e),
        }
    }

    #[tokio::test]
    async fn export_certificate_files_writes_expected_outputs() {
        let root =
            std::env::temp_dir().join(format!("fileuni-domain-export-{}", uuid::Uuid::now_v7()));
        let model = domain_certificate::Model {
            id: "cert-export-test".to_string(),
            name: "cert-export-test".to_string(),
            enabled: true,
            auto_renew: true,
            ca_provider: "letsencrypt".to_string(),
            challenge_type: "dns01".to_string(),
            domains_json: "[\"example.com\"]".to_string(),
            provider_account_id: Some("provider-1".to_string()),
            dns_config_json: "{}".to_string(),
            account_email: "admin@example.com".to_string(),
            account_key_pem_enc: None,
            cert_key_pem_enc: Some("TEST-KEY".to_string()),
            cert_pem: Some("TEST-CERT".to_string()),
            fullchain_pem: Some("TEST-FULLCHAIN".to_string()),
            export_path: Some(root.to_string_lossy().to_string()),
            expires_at: None,
            last_issue_at: None,
            last_renew_at: None,
            last_status: None,
            last_error: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        let result = must_ok(
            export_certificate_files(&model).await,
            "export should succeed",
        );
        let cert_path = match result.get("cert_path").and_then(|v| v.as_str()) {
            Some(v) => v,
            None => panic!("cert_path should exist"),
        };
        let fullchain_path = match result.get("fullchain_path").and_then(|v| v.as_str()) {
            Some(v) => v,
            None => panic!("fullchain_path should exist"),
        };
        let key_path = match result.get("key_path").and_then(|v| v.as_str()) {
            Some(v) => v,
            None => panic!("key_path should exist"),
        };

        let cert_content = must_ok(
            fs::read_to_string(cert_path).await,
            "cert file should be readable",
        );
        let fullchain_content = must_ok(
            fs::read_to_string(fullchain_path).await,
            "fullchain file should be readable",
        );
        let key_content = must_ok(
            fs::read_to_string(key_path).await,
            "key file should be readable",
        );

        assert_eq!(cert_content, "TEST-CERT");
        assert_eq!(fullchain_content, "TEST-FULLCHAIN");
        assert_eq!(key_content, "TEST-KEY");

        let _ = fs::remove_dir_all(root).await;
    }

    fn sample_ctx() -> RequestContext {
        RequestContext::new("req-test", None, "127.0.0.1", None)
    }

    #[tokio::test]
    async fn provider_view_redacts_credential_content() {
        let model = domain_provider_account::Model {
            id: "provider-1".to_string(),
            name: "Provider 1".to_string(),
            provider_key: "cloudflare".to_string(),
            credential_json_enc: "{\"api_key\":\"secret\"}".to_string(),
            config_json: "{}".to_string(),
            enabled: true,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        let view = provider_view(model).await;
        assert!(view.has_credential);

        let serialized = must_ok(serde_json::to_string(&view), "view should serialize");
        assert!(!serialized.contains("credential_json_enc"));
        assert!(!serialized.contains("secret"));
    }

    #[test]
    fn cert_view_redacts_sensitive_pem_content() {
        let model = domain_certificate::Model {
            id: "cert-1".to_string(),
            name: "cert-1".to_string(),
            enabled: true,
            auto_renew: true,
            ca_provider: "letsencrypt".to_string(),
            challenge_type: "dns01".to_string(),
            domains_json: "[\"example.com\"]".to_string(),
            provider_account_id: Some("provider-1".to_string()),
            dns_config_json: "{}".to_string(),
            account_email: "admin@example.com".to_string(),
            account_key_pem_enc: Some("ACCOUNT-KEY".to_string()),
            cert_key_pem_enc: Some("CERT-KEY".to_string()),
            cert_pem: Some("CERT-PEM".to_string()),
            fullchain_pem: Some("FULLCHAIN-PEM".to_string()),
            export_path: None,
            expires_at: None,
            last_issue_at: None,
            last_renew_at: None,
            last_status: None,
            last_error: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        let view = cert_view(model);
        assert!(view.has_account_key);
        assert!(view.has_cert_key);
        assert!(view.has_cert_pem);
        assert!(view.has_fullchain_pem);

        let serialized = must_ok(serde_json::to_string(&view), "view should serialize");
        assert!(!serialized.contains("account_key_pem_enc"));
        assert!(!serialized.contains("cert_key_pem_enc"));
        assert!(!serialized.contains("ACCOUNT-KEY"));
        assert!(!serialized.contains("CERT-KEY"));
    }

    #[tokio::test]
    async fn validate_ddns_payload_rejects_invalid_ttl() {
        let db = must_ok(
            Database::connect("sqlite::memory:").await,
            "in-memory sqlite should connect",
        );
        must_ok(crate::init_db(&db).await, "init tables should succeed");
        let ctx = sample_ctx();

        let payload = DdnsEntryPayload {
            name: "entry".to_string(),
            enabled: true,
            provider_account_id: "missing-provider".to_string(),
            zone: "example.com".to_string(),
            host: "@".to_string(),
            fqdn: "example.com".to_string(),
            ttl: 30,
            proxied: false,
            ipv4_enabled: true,
            ipv6_enabled: false,
            ipv4_source_json: "{}".to_string(),
            ipv6_source_json: "{}".to_string(),
            webhook_json: "{}".to_string(),
            force_update: false,
        };

        let result = validate_ddns_payload(&db, &payload, &ctx).await;
        let err = result.expect_err("ttl below threshold should fail");
        assert!(err.message.contains("ttl"));
    }

    #[test]
    fn validate_provider_payload_rejects_unknown_provider_key() {
        let ctx = sample_ctx();
        let payload = ProviderAccountPayload {
            name: "provider".to_string(),
            provider_key: "unknown_provider".to_string(),
            credential_json_enc: "{}".to_string(),
            config_json: "{}".to_string(),
            enabled: true,
        };

        let result = validate_provider_payload(&payload, &ctx);
        let err = result.expect_err("unknown provider key should fail");
        assert!(err.message.contains("provider_key"));
    }

    #[tokio::test]
    async fn ensure_ddns_unique_detects_duplicate_provider_and_fqdn() {
        let db = must_ok(
            Database::connect("sqlite::memory:").await,
            "in-memory sqlite should connect",
        );
        must_ok(crate::init_db(&db).await, "init tables should succeed");
        let ctx = sample_ctx();

        let now = Utc::now();
        let _ = must_ok(
            domain_ddns_entry::ActiveModel {
                id: Set("ddns-1".to_string()),
                name: Set("ddns-1".to_string()),
                enabled: Set(true),
                provider_account_id: Set("provider-1".to_string()),
                zone: Set("example.com".to_string()),
                host: Set("@".to_string()),
                fqdn: Set("example.com".to_string()),
                ttl: Set(120),
                proxied: Set(false),
                ipv4_enabled: Set(true),
                ipv6_enabled: Set(false),
                ipv4_source_json: Set("{}".to_string()),
                ipv6_source_json: Set("{}".to_string()),
                webhook_json: Set("{}".to_string()),
                force_update: Set(false),
                last_ipv4: Set(None),
                last_ipv6: Set(None),
                last_status: Set(None),
                last_error: Set(None),
                last_run_at: Set(None),
                created_at: Set(now),
                updated_at: Set(now),
            }
            .insert(&db)
            .await,
            "insert ddns should succeed",
        );

        let result = ensure_ddns_unique(&db, "provider-1", "example.com", None, &ctx).await;
        let err = result.expect_err("duplicate ddns should fail");
        assert!(
            err.message.contains("example.com")
                || err.message.to_ascii_lowercase().contains("ddns")
        );
    }

    #[tokio::test]
    async fn ensure_cert_name_unique_detects_duplicate_name() {
        let db = must_ok(
            Database::connect("sqlite::memory:").await,
            "in-memory sqlite should connect",
        );
        must_ok(crate::init_db(&db).await, "init tables should succeed");
        let ctx = sample_ctx();

        let now = Utc::now();
        let _ = must_ok(
            domain_certificate::ActiveModel {
                id: Set("cert-1".to_string()),
                name: Set("shared-name".to_string()),
                enabled: Set(true),
                auto_renew: Set(true),
                ca_provider: Set("letsencrypt".to_string()),
                challenge_type: Set("dns01".to_string()),
                domains_json: Set("[\"example.com\"]".to_string()),
                provider_account_id: Set(None),
                dns_config_json: Set("{}".to_string()),
                account_email: Set("admin@example.com".to_string()),
                account_key_pem_enc: Set(None),
                cert_key_pem_enc: Set(None),
                cert_pem: Set(None),
                fullchain_pem: Set(None),
                export_path: Set(None),
                expires_at: Set(None),
                last_issue_at: Set(None),
                last_renew_at: Set(None),
                last_status: Set(None),
                last_error: Set(None),
                created_at: Set(now),
                updated_at: Set(now),
            }
            .insert(&db)
            .await,
            "insert cert should succeed",
        );

        let result = ensure_cert_unique(&db, "shared-name", "[]", None, &ctx).await;
        let err = result.expect_err("duplicate cert name should fail");
        assert!(err.message.contains("already exists"));
    }

    #[tokio::test]
    async fn validate_cert_payload_accepts_http01_without_provider_when_webroot_present() {
        let db = must_ok(
            Database::connect("sqlite::memory:").await,
            "in-memory sqlite should connect",
        );
        must_ok(crate::init_db(&db).await, "init tables should succeed");
        let ctx = sample_ctx();

        let payload = CertificatePayload {
            name: "cert-http01".to_string(),
            enabled: true,
            auto_renew: true,
            ca_provider: "letsencrypt".to_string(),
            challenge_type: "http01".to_string(),
            domains_json: "[\"example.com\"]".to_string(),
            provider_account_id: None,
            dns_config_json: "{\"webroot\":\"/var/www/acme\"}".to_string(),
            account_email: "admin@example.com".to_string(),
            export_path: None,
        };

        let result = validate_cert_payload(&db, &payload, &ctx).await;
        assert!(
            result.is_ok(),
            "http01 payload with webroot should pass validation"
        );
    }
}
