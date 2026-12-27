use crate::provider_catalog::ProviderProfile;
use base64::Engine;
use hmac::{Hmac, Mac};
use serde_json::{Map, Value, json};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::time::Duration;

#[derive(Debug, Clone, Copy)]
pub struct DdnsUpdateRequest<'a> {
    pub zone: &'a str,
    pub host: &'a str,
    pub fqdn: &'a str,
    pub ttl: i32,
    pub proxied: bool,
    pub ipv4: Option<&'a str>,
    pub ipv6: Option<&'a str>,
    pub webhook_json: &'a str,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct ProviderExecutionResult {
    pub provider: String,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy)]
pub enum DnsRecordKind {
    A,
    Aaaa,
    Txt,
}

impl DnsRecordKind {
    fn as_provider_value(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::Aaaa => "AAAA",
            Self::Txt => "TXT",
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ProviderRecordRequest<'a> {
    zone: &'a str,
    fqdn: &'a str,
    kind: DnsRecordKind,
    content: &'a str,
    ttl: i32,
}

#[derive(Debug, Clone, Copy)]
struct CloudflareRecordRequest<'a> {
    zone_id: &'a str,
    fqdn: &'a str,
    record_type: &'a str,
    content: &'a str,
    ttl: i32,
    proxied: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct UpsertDnsRecordRequest<'a> {
    pub provider_key: &'a str,
    pub credential_json_enc: &'a str,
    pub config_json: &'a str,
    pub zone: &'a str,
    pub fqdn: &'a str,
    pub kind: DnsRecordKind,
    pub content: &'a str,
    pub ttl: i32,
    pub proxied: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct DeleteDnsRecordRequest<'a> {
    pub provider_key: &'a str,
    pub credential_json_enc: &'a str,
    pub config_json: &'a str,
    pub zone: &'a str,
    pub fqdn: &'a str,
    pub kind: DnsRecordKind,
    pub content: Option<&'a str>,
    pub ttl: Option<i32>,
}

#[derive(Debug, Clone, Copy)]
pub struct TestProviderAuthRequest<'a> {
    pub provider_key: &'a str,
    pub credential_json_enc: &'a str,
    pub config_json: &'a str,
}

#[derive(Debug, Clone, Copy)]
struct UpsertDnsRecordDecodedRequest<'a> {
    normalized_provider_key: &'a str,
    credential_json: &'a str,
    config_json: &'a str,
    client: &'a reqwest::Client,
    provider_record: ProviderRecordRequest<'a>,
    proxied: bool,
}

#[derive(Debug, Clone)]
struct CallbackEndpoint {
    url: String,
    method: String,
    headers: Map<String, Value>,
}

#[derive(Debug, Clone)]
struct CloudflareAuth {
    api_token: Option<String>,
    email: Option<String>,
    api_key: Option<String>,
}

#[derive(Debug, Clone)]
struct AliyunAuth {
    access_key_id: String,
    access_key_secret: String,
    security_token: Option<String>,
}

#[derive(Debug, Clone)]
struct TencentCloudAuth {
    secret_id: String,
    secret_key: String,
}

#[derive(Debug, Clone)]
struct DnspodAuth {
    token_id: String,
    token_key: String,
}

#[derive(Debug, Clone)]
struct DigitalOceanAuth {
    api_token: String,
}

#[derive(Debug, Clone)]
struct GoDaddyAuth {
    key: String,
    secret: String,
}

#[derive(Debug, Clone)]
struct DuckDnsAuth {
    token: String,
    domain: Option<String>,
}

#[derive(Debug, Clone)]
struct VultrAuth {
    api_key: String,
}

#[derive(Debug, Clone)]
struct LinodeAuth {
    api_token: String,
}

#[derive(Debug, Clone)]
struct GandiAuth {
    api_key: Option<String>,
    bearer_token: Option<String>,
}

#[derive(Debug, Clone)]
struct AwsRoute53Auth {
    access_key_id: String,
    secret_access_key: String,
    hosted_zone_id: Option<String>,
    session_token: Option<String>,
    private_zone: bool,
}

#[derive(Debug, Clone)]
struct HuaweiCloudAuth {
    token: Option<String>,
    zone_id: Option<String>,
    username: Option<String>,
    password: Option<String>,
    domain_name: Option<String>,
    access_key_id: Option<String>,
    secret_access_key: Option<String>,
    iam_endpoint: String,
    dns_endpoint: String,
}

#[derive(Debug, Clone)]
struct VolcengineAuth {
    access_key_id: String,
    secret_access_key: String,
}

#[derive(Debug, Clone)]
struct GoogleCloudAuth {
    access_token: String,
    project_id: String,
    managed_zone: String,
}

#[derive(Debug, Clone)]
struct AzureAuth {
    subscription_id: String,
    tenant_id: Option<String>,
    client_id: Option<String>,
    client_secret: Option<String>,
    access_token: Option<String>,
    auth_method: Option<String>,
    oidc_token: Option<String>,
    oidc_token_file_path: Option<String>,
    oidc_request_url: Option<String>,
    oidc_request_token: Option<String>,
    resource_group: Option<String>,
    zone_name: Option<String>,
}

pub fn normalize_provider_key(input: &str) -> String {
    let normalized = input.trim().to_ascii_lowercase().replace('-', "_");
    match normalized.as_str() {
        "alidns" | "ali" => "aliyun".to_string(),
        "tencent" | "tencent_dns" => "tencentcloud".to_string(),
        "aws_route53" | "route53" => "aws".to_string(),
        "amazon" | "amazonaws" => "aws".to_string(),
        "gcloud" | "googlecloud" => "google".to_string(),
        "cloud_flare" => "cloudflare".to_string(),
        "azure_dns" | "azue" => "azure".to_string(),
        "huawei" | "huaweiyun" => "huaweicloud".to_string(),
        "volc" | "volc_engine" | "bytedance" => "volcengine".to_string(),
        "trafficroute" => "volcengine".to_string(),
        "gandi_livedns" => "gandi".to_string(),
        "name_silo" => "namesilo".to_string(),
        other => other.to_string(),
    }
}

pub fn provider_supported_for_acme(profile: &ProviderProfile) -> bool {
    profile.supports_acme_dns01
}

pub fn provider_supported_for_ddns(profile: &ProviderProfile) -> bool {
    profile.supports_ddns
}

pub async fn execute_ddns_update(
    provider_key: &str,
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    let credential_json = crate::secret_crypto::decrypt_for_runtime(credential_json_enc).await?;
    let normalized = normalize_provider_key(provider_key);
    match normalized.as_str() {
        "cloudflare" => execute_cloudflare_update(&credential_json, config_json, request).await,
        "dnspod" => execute_dnspod_update(&credential_json, config_json, request).await,
        "aliyun" => execute_aliyun_update(&credential_json, config_json, request).await,
        "tencentcloud" => execute_tencentcloud_update(&credential_json, config_json, request).await,
        "vultr" => execute_vultr_update(&credential_json, config_json, request).await,
        "linode" => execute_linode_update(&credential_json, config_json, request).await,
        "duckdns" => execute_duckdns_update(&credential_json, config_json, request).await,
        "digitalocean" => execute_digitalocean_update(&credential_json, config_json, request).await,
        "godaddy" => execute_godaddy_update(&credential_json, config_json, request).await,
        "gandi" => execute_gandi_update(&credential_json, config_json, request).await,
        "aws" => execute_aws_route53_update(&credential_json, config_json, request).await,
        "huaweicloud" => execute_huaweicloud_update(&credential_json, config_json, request).await,
        "volcengine" => execute_volcengine_update(&credential_json, config_json, request).await,
        "google" => execute_googlecloud_update(&credential_json, config_json, request).await,
        "azure" => execute_azure_update(&credential_json, config_json, request).await,
        "callback" => execute_callback_update(&credential_json, config_json, request).await,
        _ => Err(format!(
            "ddns provider '{}' is not implemented yet",
            normalized
        )),
    }
}

async fn resolve_request_timeout_sec() -> Result<u64, String> {
    let cfg_arc = crate::config::get_externalize_net_config()
        .ok_or_else(|| "externalize_net config manager is not initialized".to_string())?;
    let cfg = cfg_arc.read().await;
    cfg.externalize_net
        .request_timeout_sec
        .ok_or_else(|| "externalize_net.request_timeout_sec is missing".to_string())
}

async fn resolve_webhook_timeout_sec() -> Result<u64, String> {
    let cfg_arc = crate::config::get_externalize_net_config()
        .ok_or_else(|| "externalize_net config manager is not initialized".to_string())?;
    let cfg = cfg_arc.read().await;
    cfg.externalize_net
        .webhook_timeout_sec
        .ok_or_else(|| "externalize_net.webhook_timeout_sec is missing".to_string())
}

async fn execute_ip_update_via_upsert(
    provider_key: &str,
    credential_json: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
    use_proxied: bool,
) -> Result<ProviderExecutionResult, String> {
    if request.ipv4.is_none() && request.ipv6.is_none() {
        return Ok(ProviderExecutionResult {
            provider: provider_key.to_string(),
            status: "noop".to_string(),
            message: "no ip payload".to_string(),
        });
    }

    let timeout_sec = resolve_request_timeout_sec().await?;
    let client = build_http_client(timeout_sec).await?;
    let proxied = if use_proxied { request.proxied } else { false };

    if let Some(ipv4) = request.ipv4 {
        upsert_dns_record_decoded(UpsertDnsRecordDecodedRequest {
            normalized_provider_key: provider_key,
            credential_json,
            config_json,
            client: &client,
            provider_record: ProviderRecordRequest {
                zone: request.zone,
                fqdn: request.fqdn,
                kind: DnsRecordKind::A,
                content: ipv4,
                ttl: request.ttl,
            },
            proxied,
        })
        .await?;
    }
    if let Some(ipv6) = request.ipv6 {
        upsert_dns_record_decoded(UpsertDnsRecordDecodedRequest {
            normalized_provider_key: provider_key,
            credential_json,
            config_json,
            client: &client,
            provider_record: ProviderRecordRequest {
                zone: request.zone,
                fqdn: request.fqdn,
                kind: DnsRecordKind::Aaaa,
                content: ipv6,
                ttl: request.ttl,
            },
            proxied,
        })
        .await?;
    }

    Ok(ProviderExecutionResult {
        provider: provider_key.to_string(),
        status: "success".to_string(),
        message: format!("{} records updated", provider_key),
    })
}

pub async fn upsert_dns_record(
    input: UpsertDnsRecordRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    let credential_json =
        crate::secret_crypto::decrypt_for_runtime(input.credential_json_enc).await?;
    let normalized = normalize_provider_key(input.provider_key);
    let timeout_sec = resolve_request_timeout_sec().await?;
    let client = build_http_client(timeout_sec).await?;
    let result = upsert_dns_record_decoded(UpsertDnsRecordDecodedRequest {
        normalized_provider_key: &normalized,
        credential_json: &credential_json,
        config_json: input.config_json,
        client: &client,
        provider_record: ProviderRecordRequest {
            zone: input.zone,
            fqdn: input.fqdn,
            kind: input.kind,
            content: input.content,
            ttl: input.ttl,
        },
        proxied: input.proxied,
    })
    .await;
    match result {
        Ok(()) => Ok(ProviderExecutionResult {
            provider: normalized,
            status: "success".to_string(),
            message: format!("{} record upserted", input.kind.as_provider_value()),
        }),
        Err(err) => Err(err),
    }
}

pub async fn delete_dns_record(
    input: DeleteDnsRecordRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    let credential_json =
        crate::secret_crypto::decrypt_for_runtime(input.credential_json_enc).await?;
    let normalized = normalize_provider_key(input.provider_key);
    let timeout_sec = resolve_request_timeout_sec().await?;
    let client = build_http_client(timeout_sec).await?;

    let result = delete_dns_record_decoded(
        &client,
        normalized.as_str(),
        credential_json.as_str(),
        input.config_json,
        ProviderRecordRequest {
            zone: input.zone,
            fqdn: input.fqdn,
            kind: input.kind,
            content: input.content.unwrap_or(""),
            ttl: input.ttl.unwrap_or(0),
        },
        input.content,
    )
    .await;

    match result {
        Ok(found) => Ok(ProviderExecutionResult {
            provider: normalized,
            status: if found {
                "success".to_string()
            } else {
                "skipped".to_string()
            },
            message: if found {
                format!("{} record deleted", input.kind.as_provider_value())
            } else {
                "record not found".to_string()
            },
        }),
        Err(err) => Ok(ProviderExecutionResult {
            provider: normalized,
            status: "skipped".to_string(),
            message: format!("delete dns record skipped: {}", err),
        }),
    }
}

pub async fn test_provider_auth(
    input: TestProviderAuthRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    let credential_json =
        crate::secret_crypto::decrypt_for_runtime(input.credential_json_enc).await?;
    let normalized = normalize_provider_key(input.provider_key);
    let timeout_sec = resolve_request_timeout_sec().await?;
    let client = build_http_client(timeout_sec).await?;

    let res = test_provider_auth_decoded(
        &client,
        normalized.as_str(),
        credential_json.as_str(),
        input.config_json,
    )
    .await;

    match res {
        Ok(message) => Ok(ProviderExecutionResult {
            provider: normalized,
            status: "success".to_string(),
            message,
        }),
        Err(err) => Ok(ProviderExecutionResult {
            provider: normalized,
            status: "failed".to_string(),
            message: err,
        }),
    }
}

pub fn validate_provider_auth(
    provider_key: &str,
    credential_json_enc: &str,
    config_json: &str,
) -> Result<(), String> {
    let normalized = normalize_provider_key(provider_key);
    match normalized.as_str() {
        "cloudflare" => {
            let _ = parse_cloudflare_auth(credential_json_enc, config_json)?;
            Ok(())
        }
        "dnspod" => {
            let _ = parse_dnspod_auth(credential_json_enc, config_json)?;
            Ok(())
        }
        "aliyun" => {
            let _ = parse_aliyun_auth(credential_json_enc, config_json)?;
            Ok(())
        }
        "tencentcloud" => {
            let _ = parse_tencentcloud_auth(credential_json_enc, config_json)?;
            Ok(())
        }
        "aws" => {
            let _ = parse_aws_route53_auth(credential_json_enc, config_json)?;
            Ok(())
        }
        "azure" => {
            let _ = parse_azure_auth(credential_json_enc, config_json)?;
            Ok(())
        }
        "google" => {
            let _ = parse_googlecloud_auth(credential_json_enc, config_json)?;
            Ok(())
        }
        "huaweicloud" => {
            let _ = parse_huaweicloud_auth(credential_json_enc, config_json)?;
            Ok(())
        }
        "volcengine" => {
            let _ = parse_volcengine_auth(credential_json_enc, config_json)?;
            Ok(())
        }
        "vultr" => {
            let _ = parse_vultr_auth(credential_json_enc, config_json)?;
            Ok(())
        }
        "linode" => {
            let _ = parse_linode_auth(credential_json_enc, config_json)?;
            Ok(())
        }
        "gandi" => {
            let _ = parse_gandi_auth(credential_json_enc, config_json)?;
            Ok(())
        }
        "callback" => {
            let _ = extract_endpoint(credential_json_enc, config_json)?;
            Ok(())
        }

        _ => Ok(()),
    }
}

async fn upsert_dns_record_decoded(input: UpsertDnsRecordDecodedRequest<'_>) -> Result<(), String> {
    let provider_record = input.provider_record;
    match input.normalized_provider_key {
        "cloudflare" => {
            let (auth, zone_id_cfg) =
                parse_cloudflare_auth(input.credential_json, input.config_json)?;
            let zone_id = match zone_id_cfg {
                Some(v) if !v.trim().is_empty() => v,
                _ => cloudflare_resolve_zone_id(input.client, &auth, provider_record.zone).await?,
            };
            cloudflare_upsert_record(
                input.client,
                &auth,
                CloudflareRecordRequest {
                    zone_id: &zone_id,
                    fqdn: provider_record.fqdn,
                    record_type: provider_record.kind.as_provider_value(),
                    content: provider_record.content,
                    ttl: provider_record.ttl,
                    proxied: input.proxied,
                },
            )
            .await?;
            Ok(())
        }
        "dnspod" => {
            let auth = parse_dnspod_auth(input.credential_json, input.config_json)?;
            dnspod_upsert_record(input.client, &auth, input.config_json, provider_record).await?;
            Ok(())
        }
        "aliyun" => {
            let auth = parse_aliyun_auth(input.credential_json, input.config_json)?;
            aliyun_upsert_record(
                input.client,
                &auth,
                provider_record.zone,
                provider_record.fqdn,
                provider_record.kind,
                provider_record.content,
                provider_record.ttl,
            )
            .await?;
            Ok(())
        }
        "tencentcloud" => {
            let auth = parse_tencentcloud_auth(input.credential_json, input.config_json)?;
            tencentcloud_upsert_record(
                input.client,
                &auth,
                provider_record.zone,
                provider_record.fqdn,
                provider_record.kind,
                provider_record.content,
                provider_record.ttl,
            )
            .await?;
            Ok(())
        }
        "vultr" => {
            let auth = parse_vultr_auth(input.credential_json, input.config_json)?;
            vultr_upsert_record(
                input.client,
                &auth,
                provider_record.zone,
                provider_record.fqdn,
                provider_record.kind,
                provider_record.content,
                provider_record.ttl,
            )
            .await?;
            Ok(())
        }
        "linode" => {
            let auth = parse_linode_auth(input.credential_json, input.config_json)?;
            linode_upsert_record(
                input.client,
                &auth,
                provider_record.zone,
                provider_record.fqdn,
                provider_record.kind,
                provider_record.content,
                provider_record.ttl,
            )
            .await?;
            Ok(())
        }
        "gandi" => {
            let auth = parse_gandi_auth(input.credential_json, input.config_json)?;
            gandi_upsert_record(
                input.client,
                &auth,
                provider_record.zone,
                provider_record.fqdn,
                provider_record.kind,
                provider_record.content,
                provider_record.ttl,
            )
            .await?;
            Ok(())
        }
        "aws" => {
            let auth = parse_aws_route53_auth(input.credential_json, input.config_json)?;
            aws_route53_upsert_record(
                input.client,
                &auth,
                provider_record.zone,
                provider_record.fqdn,
                provider_record.kind,
                provider_record.content,
                provider_record.ttl,
            )
            .await?;
            Ok(())
        }
        "huaweicloud" => {
            let auth = parse_huaweicloud_auth(input.credential_json, input.config_json)?;
            huaweicloud_upsert_record(
                input.client,
                &auth,
                provider_record.zone,
                provider_record.fqdn,
                provider_record.kind,
                provider_record.content,
                provider_record.ttl,
            )
            .await?;
            Ok(())
        }
        "volcengine" => {
            let auth = parse_volcengine_auth(input.credential_json, input.config_json)?;
            volcengine_upsert_record(
                input.client,
                &auth,
                provider_record.zone,
                provider_record.fqdn,
                provider_record.kind,
                provider_record.content,
                provider_record.ttl,
            )
            .await?;
            Ok(())
        }
        "google" => {
            let auth = parse_googlecloud_auth(input.credential_json, input.config_json)?;
            googlecloud_upsert_record(
                input.client,
                &auth,
                provider_record.fqdn,
                provider_record.kind,
                provider_record.content,
                provider_record.ttl,
            )
            .await?;
            Ok(())
        }
        "azure" => {
            let auth = parse_azure_auth(input.credential_json, input.config_json)?;
            azure_upsert_record(
                input.client,
                &auth,
                provider_record.zone,
                provider_record.fqdn,
                provider_record.kind,
                provider_record.content,
                provider_record.ttl,
            )
            .await?;
            Ok(())
        }
        "callback" => {
            execute_callback_dns_upsert(
                input.client,
                input.credential_json,
                input.config_json,
                provider_record,
                input.proxied,
            )
            .await
        }
        _ => Err(format!(
            "provider '{}' record upsert is not implemented yet",
            input.normalized_provider_key
        )),
    }
}


async fn delete_dns_record_decoded(
    client: &reqwest::Client,
    normalized_provider_key: &str,
    credential_json: &str,
    config_json: &str,
    record: ProviderRecordRequest<'_>,
    content_filter: Option<&str>,
) -> Result<bool, String> {
    match normalized_provider_key {
        "cloudflare" => {
            let (auth, zone_id_cfg) = parse_cloudflare_auth(credential_json, config_json)?;
            let zone_id = match zone_id_cfg {
                Some(v) if !v.trim().is_empty() => v,
                _ => cloudflare_resolve_zone_id(client, &auth, record.zone).await?,
            };
            cloudflare_delete_record(client, &auth, zone_id.as_str(), record, content_filter).await
        }
        "dnspod" => {
            let auth = parse_dnspod_auth(credential_json, config_json)?;
            dnspod_delete_record(client, &auth, record, content_filter).await
        }
        "aliyun" => {
            let auth = parse_aliyun_auth(credential_json, config_json)?;
            aliyun_delete_record(client, &auth, record, content_filter).await
        }
        "tencentcloud" => {
            let auth = parse_tencentcloud_auth(credential_json, config_json)?;
            tencentcloud_delete_record(client, &auth, record, content_filter).await
        }
        "godaddy" => {
            let auth = parse_godaddy_auth(credential_json, config_json)?;
            godaddy_delete_record(client, &auth, record).await
        }
        "digitalocean" => {
            let auth = parse_digitalocean_auth(credential_json, config_json)?;
            digitalocean_delete_record(client, &auth, record, content_filter).await
        }
        "vultr" => {
            let auth = parse_vultr_auth(credential_json, config_json)?;
            vultr_delete_record(client, &auth, record, content_filter).await
        }
        "linode" => {
            let auth = parse_linode_auth(credential_json, config_json)?;
            linode_delete_record(client, &auth, record, content_filter).await
        }
        "gandi" => {
            let auth = parse_gandi_auth(credential_json, config_json)?;
            gandi_delete_record(client, &auth, record).await
        }
        "aws" => {
            let auth = parse_aws_route53_auth(credential_json, config_json)?;
            aws_route53_delete_record(client, &auth, record, content_filter).await
        }
        "google" => {
            let auth = parse_googlecloud_auth(credential_json, config_json)?;
            googlecloud_delete_record(client, &auth, record, content_filter).await
        }
        "azure" => {
            let auth = parse_azure_auth(credential_json, config_json)?;
            azure_delete_record(client, &auth, record).await
        }
        "huaweicloud" => {
            let auth = parse_huaweicloud_auth(credential_json, config_json)?;
            huaweicloud_delete_record(client, &auth, record, content_filter).await
        }
        "volcengine" => {
            let auth = parse_volcengine_auth(credential_json, config_json)?;
            volcengine_delete_record(client, &auth, record, content_filter).await
        }
        "callback" => {
            execute_callback_dns_delete(
                client,
                credential_json,
                config_json,
                record,
                content_filter,
            )
            .await?;
            Ok(true)
        }
        _ => Err(format!(
            "provider '{}' record delete is not implemented yet",
            normalized_provider_key
        )),
    }
}

async fn test_provider_auth_decoded(
    client: &reqwest::Client,
    normalized_provider_key: &str,
    credential_json: &str,
    config_json: &str,
) -> Result<String, String> {
    match normalized_provider_key {
        "cloudflare" => {
            let (auth, _) = parse_cloudflare_auth(credential_json, config_json)?;
            if auth.api_token.is_some() {
                let body = cloudflare_api_json(
                    client.get("https://api.cloudflare.com/client/v4/user/tokens/verify"),
                    &auth,
                )
                .await?;
                let status = body
                    .get("result")
                    .and_then(|v| v.get("status"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown");
                Ok(format!("token verify: {}", status))
            } else {
                let _ = cloudflare_api_json(
                    client.get("https://api.cloudflare.com/client/v4/user"),
                    &auth,
                )
                .await?;
                Ok("user query ok".to_string())
            }
        }
        "dnspod" => {
            let auth = parse_dnspod_auth(credential_json, config_json)?;
            let body = dnspod_api_form(
                client,
                &auth,
                "https://dnsapi.cn/Domain.List",
                vec![
                    ("offset".to_string(), "0".to_string()),
                    ("length".to_string(), "1".to_string()),
                ],
            )
            .await?;
            let info = body
                .get("info")
                .and_then(|v| v.get("code"))
                .and_then(|v| v.as_str())
                .unwrap_or("unknown");
            Ok(format!("domain list ok (code={})", info))
        }
        "aliyun" => {
            let auth = parse_aliyun_auth(credential_json, config_json)?;
            let _ = aliyun_api_json(
                client,
                &auth,
                "DescribeDomains",
                vec![
                    ("PageNumber".to_string(), "1".to_string()),
                    ("PageSize".to_string(), "1".to_string()),
                ],
            )
            .await?;
            Ok("describe domains ok".to_string())
        }
        "tencentcloud" => {
            let auth = parse_tencentcloud_auth(credential_json, config_json)?;
            let _ = tencentcloud_api_json(
                client,
                &auth,
                "DescribeDomainList",
                json!({"Offset": 0, "Limit": 1}),
            )
            .await?;
            Ok("describe domain list ok".to_string())
        }
        "aws" => {
            let auth = parse_aws_route53_auth(credential_json, config_json)?;
            aws_route53_get_hosted_zone(client, &auth).await?;
            Ok(if auth.hosted_zone_id.is_some() {
                "get hosted zone ok".to_string()
            } else {
                "list hosted zones ok".to_string()
            })
        }
        "google" => {
            let auth = parse_googlecloud_auth(credential_json, config_json)?;
            let url = format!(
                "https://dns.googleapis.com/dns/v1/projects/{}/managedZones/{}",
                auth.project_id, auth.managed_zone
            );
            let resp = client
                .get(url)
                .bearer_auth(&auth.access_token)
                .send()
                .await
                .map_err(|e| format!("googlecloud request failed: {}", e))?;
            if !resp.status().is_success() {
                return Err(format!("googlecloud returned status {}", resp.status()));
            }
            Ok("managed zone query ok".to_string())
        }
        "azure" => {
            let auth = parse_azure_auth(credential_json, config_json)?;
            let token = azure_fetch_access_token(&auth).await?;
            let url = reqwest::Url::parse_with_params(
                &format!(
                    "https://management.azure.com/subscriptions/{}/providers/Microsoft.Network/dnsZones",
                    auth.subscription_id
                ),
                &[("api-version", "2018-05-01"), ("$top", "1")],
            )
            .map_err(|e| format!("azure url build failed: {}", e))?;
            let resp = client
                .get(url)
                .bearer_auth(token)
                .send()
                .await
                .map_err(|e| format!("azure request failed: {}", e))?;
            if !resp.status().is_success() {
                return Err(format!("azure returned status {}", resp.status()));
            }
            Ok("dns zones list ok".to_string())
        }
        "huaweicloud" => {
            let auth = parse_huaweicloud_auth(credential_json, config_json)?;
            let url = reqwest::Url::parse_with_params(
                &format!("{}/v2/zones", auth.dns_endpoint.trim_end_matches('/')),
                &[("limit", "1")],
            )
            .map_err(|e| format!("huaweicloud url build failed: {}", e))?;
            let token = if huaweicloud_access_key_pair(&auth).is_some() {
                None
            } else {
                Some(huaweicloud_fetch_token(client, &auth).await?)
            };
            let resp = huaweicloud_send_request(
                client,
                &auth,
                token.as_deref(),
                reqwest::Method::GET,
                url,
                None,
            )
            .await?;
            if !resp.status().is_success() {
                return Err(format!("huaweicloud returned status {}", resp.status()));
            }
            Ok("zones list ok".to_string())
        }
        "volcengine" => {
            let auth = parse_volcengine_auth(credential_json, config_json)?;
            let _ = volcengine_api_json(
                client,
                &auth,
                "GET",
                "ListZones",
                vec![
                    ("PageNumber".to_string(), "1".to_string()),
                    ("PageSize".to_string(), "1".to_string()),
                ],
                None,
            )
            .await?;
            Ok("list zones ok".to_string())
        }
        "digitalocean" => {
            let auth = parse_digitalocean_auth(credential_json, config_json)?;
            let resp = client
                .get("https://api.digitalocean.com/v2/account")
                .bearer_auth(&auth.api_token)
                .send()
                .await
                .map_err(|e| format!("digitalocean request failed: {}", e))?;
            if !resp.status().is_success() {
                return Err(format!("digitalocean returned status {}", resp.status()));
            }
            Ok("account ok".to_string())
        }
        "vultr" => {
            let auth = parse_vultr_auth(credential_json, config_json)?;
            let resp = client
                .get("https://api.vultr.com/v2/account")
                .bearer_auth(&auth.api_key)
                .send()
                .await
                .map_err(|e| format!("vultr request failed: {}", e))?;
            if !resp.status().is_success() {
                return Err(format!("vultr returned status {}", resp.status()));
            }
            Ok("account ok".to_string())
        }
        "linode" => {
            let auth = parse_linode_auth(credential_json, config_json)?;
            let resp = client
                .get("https://api.linode.com/v4/account")
                .bearer_auth(&auth.api_token)
                .send()
                .await
                .map_err(|e| format!("linode request failed: {}", e))?;
            if !resp.status().is_success() {
                return Err(format!("linode returned status {}", resp.status()));
            }
            Ok("account ok".to_string())
        }
        "godaddy" => {
            let auth = parse_godaddy_auth(credential_json, config_json)?;
            let auth_header = format!("sso-key {}:{}", auth.key, auth.secret);
            let url = reqwest::Url::parse_with_params(
                "https://api.godaddy.com/v1/domains",
                &[("limit", "1")],
            )
            .map_err(|e| format!("godaddy url build failed: {}", e))?;
            let resp = client
                .get(url)
                .header("Authorization", auth_header)
                .send()
                .await
                .map_err(|e| format!("godaddy request failed: {}", e))?;
            if !resp.status().is_success() {
                return Err(format!("godaddy returned status {}", resp.status()));
            }
            Ok("domains query ok".to_string())
        }
        "gandi" => {
            let auth = parse_gandi_auth(credential_json, config_json)?;
            let auth_header = if let Some(token) = auth.bearer_token.as_ref() {
                format!("Bearer {}", token)
            } else if let Some(api_key) = auth.api_key.as_ref() {
                format!("Apikey {}", api_key)
            } else {
                return Err("gandi auth is empty".to_string());
            };
            let url = reqwest::Url::parse_with_params(
                "https://api.gandi.net/v5/livedns/domains",
                &[("per_page", "1")],
            )
            .map_err(|e| format!("gandi url build failed: {}", e))?;
            let resp = client
                .get(url)
                .header("Authorization", auth_header)
                .send()
                .await
                .map_err(|e| format!("gandi request failed: {}", e))?;
            if !resp.status().is_success() {
                return Err(format!("gandi returned status {}", resp.status()));
            }
            Ok("domains query ok".to_string())
        }
        "duckdns" | "callback" => Ok("skipped".to_string()),
        other => Err(format!("provider '{}' auth test not implemented", other)),
    }
}

fn parse_dnspod_auth(credential_json_enc: &str, config_json: &str) -> Result<DnspodAuth, String> {
    let credential_obj = parse_json_map(credential_json_enc, "credential_json_enc")?;
    let config_obj = parse_json_map(config_json, "config_json")?;

    let login_token = get_string(
        &credential_obj,
        &["api_key", "login_token", "dnspod_api_key"],
    )
    .or_else(|| get_string(&config_obj, &["api_key", "login_token", "dnspod_api_key"]));
    let login_token_pair = login_token.as_deref().and_then(split_login_token);

    let token_id = get_string(&credential_obj, &["token_id", "id"])
        .or_else(|| get_string(&config_obj, &["token_id", "id"]))
        .or_else(|| {
            login_token_pair
                .as_ref()
                .map(|(token_id, _)| token_id.clone())
        })
        .ok_or_else(|| "dnspod credential missing token_id".to_string())?;
    let token_key = get_string(&credential_obj, &["token_key", "key"])
        .or_else(|| get_string(&config_obj, &["token_key", "key"]))
        .or_else(|| {
            login_token_pair
                .as_ref()
                .map(|(_, token_key)| token_key.clone())
        })
        .ok_or_else(|| "dnspod credential missing token_key".to_string())?;

    Ok(DnspodAuth {
        token_id,
        token_key,
    })
}

fn parse_aliyun_auth(credential_json_enc: &str, config_json: &str) -> Result<AliyunAuth, String> {
    let credential_obj = parse_json_map(credential_json_enc, "credential_json_enc")?;
    let config_obj = parse_json_map(config_json, "config_json")?;
    let access_key_id = get_string(
        &credential_obj,
        &[
            "access_key_id",
            "aliyun_ak",
            "alicloud_access_key",
            "ali_key",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "access_key_id",
                "aliyun_ak",
                "alicloud_access_key",
                "ali_key",
            ],
        )
    })
    .ok_or_else(|| "aliyun credential missing access_key_id".to_string())?;
    let access_key_secret = get_string(
        &credential_obj,
        &[
            "access_key_secret",
            "aliyun_sk",
            "alicloud_secret_key",
            "ali_secret",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "access_key_secret",
                "aliyun_sk",
                "alicloud_secret_key",
                "ali_secret",
            ],
        )
    })
    .ok_or_else(|| "aliyun credential missing access_key_secret".to_string())?;
    let security_token = get_string(
        &credential_obj,
        &["security_token", "session_token", "alicloud_security_token"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["security_token", "session_token", "alicloud_security_token"],
        )
    });
    Ok(AliyunAuth {
        access_key_id,
        access_key_secret,
        security_token,
    })
}

fn parse_tencentcloud_auth(
    credential_json_enc: &str,
    config_json: &str,
) -> Result<TencentCloudAuth, String> {
    let credential_obj = parse_json_map(credential_json_enc, "credential_json_enc")?;
    let config_obj = parse_json_map(config_json, "config_json")?;
    let secret_id = get_string(
        &credential_obj,
        &[
            "secret_id",
            "tencentcloud_secret_id",
            "tencent_secret_id",
            "tencent_secretid",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "secret_id",
                "tencentcloud_secret_id",
                "tencent_secret_id",
                "tencent_secretid",
            ],
        )
    })
    .ok_or_else(|| "tencentcloud credential missing secret_id".to_string())?;
    let secret_key = get_string(
        &credential_obj,
        &[
            "secret_key",
            "tencentcloud_secret_key",
            "tencent_secret_key",
            "tencent_secretkey",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "secret_key",
                "tencentcloud_secret_key",
                "tencent_secret_key",
                "tencent_secretkey",
            ],
        )
    })
    .ok_or_else(|| "tencentcloud credential missing secret_key".to_string())?;
    Ok(TencentCloudAuth {
        secret_id,
        secret_key,
    })
}

fn parse_digitalocean_auth(
    credential_json_enc: &str,
    config_json: &str,
) -> Result<DigitalOceanAuth, String> {
    let credential_obj = parse_json_map(credential_json_enc, "credential_json_enc")?;
    let config_obj = parse_json_map(config_json, "config_json")?;
    let api_token = get_string(
        &credential_obj,
        &["api_token", "token", "auth_token", "do_auth_token"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["api_token", "token", "auth_token", "do_auth_token"],
        )
    })
    .ok_or_else(|| "digitalocean credential missing api_token".to_string())?;
    Ok(DigitalOceanAuth { api_token })
}

fn parse_godaddy_auth(credential_json_enc: &str, config_json: &str) -> Result<GoDaddyAuth, String> {
    let credential_obj = parse_json_map(credential_json_enc, "credential_json_enc")?;
    let config_obj = parse_json_map(config_json, "config_json")?;
    let key = get_string(
        &credential_obj,
        &["key", "api_key", "gd_key", "godaddy_api_key"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["key", "api_key", "gd_key", "godaddy_api_key"],
        )
    })
    .ok_or_else(|| "godaddy credential missing key".to_string())?;
    let secret = get_string(
        &credential_obj,
        &["secret", "api_secret", "gd_secret", "godaddy_api_secret"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["secret", "api_secret", "gd_secret", "godaddy_api_secret"],
        )
    })
    .ok_or_else(|| "godaddy credential missing secret".to_string())?;
    Ok(GoDaddyAuth { key, secret })
}

fn parse_duckdns_auth(credential_json_enc: &str, config_json: &str) -> Result<DuckDnsAuth, String> {
    let credential_obj = parse_json_map(credential_json_enc, "credential_json_enc")?;
    let config_obj = parse_json_map(config_json, "config_json")?;
    let token = get_string(&credential_obj, &["token", "duckdns_token"])
        .or_else(|| get_string(&config_obj, &["token", "duckdns_token"]))
        .ok_or_else(|| "duckdns credential missing token".to_string())?;
    let domain = get_string(&credential_obj, &["domain", "domains", "duckdns_domain"])
        .or_else(|| get_string(&config_obj, &["domain", "domains", "duckdns_domain"]));
    Ok(DuckDnsAuth { token, domain })
}

fn parse_vultr_auth(credential_json_enc: &str, config_json: &str) -> Result<VultrAuth, String> {
    let credential_obj = parse_json_map(credential_json_enc, "credential_json_enc")?;
    let config_obj = parse_json_map(config_json, "config_json")?;
    let api_key = get_string(
        &credential_obj,
        &["api_key", "api_token", "token", "vultr_api_key"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["api_key", "api_token", "token", "vultr_api_key"],
        )
    })
    .ok_or_else(|| "vultr credential missing api_key/api_token".to_string())?;
    Ok(VultrAuth { api_key })
}

fn parse_linode_auth(credential_json_enc: &str, config_json: &str) -> Result<LinodeAuth, String> {
    let credential_obj = parse_json_map(credential_json_enc, "credential_json_enc")?;
    let config_obj = parse_json_map(config_json, "config_json")?;
    let api_token = get_string(&credential_obj, &["api_token", "token", "linode_token"])
        .or_else(|| get_string(&config_obj, &["api_token", "token", "linode_token"]))
        .ok_or_else(|| "linode credential missing api_token".to_string())?;
    Ok(LinodeAuth { api_token })
}

fn parse_gandi_auth(credential_json_enc: &str, config_json: &str) -> Result<GandiAuth, String> {
    let credential_obj = parse_json_map(credential_json_enc, "credential_json_enc")?;
    let config_obj = parse_json_map(config_json, "config_json")?;
    let bearer_token = get_string(
        &credential_obj,
        &[
            "bearer_token",
            "access_token",
            "personal_access_token",
            "gandiv5_personal_access_token",
            "gandi_livedns_token",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "bearer_token",
                "access_token",
                "personal_access_token",
                "gandiv5_personal_access_token",
                "gandi_livedns_token",
            ],
        )
    });
    let api_key = get_string(
        &credential_obj,
        &[
            "api_key",
            "token",
            "gandi_api_key",
            "gandiv5_api_key",
            "gandi_livedns_key",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "api_key",
                "token",
                "gandi_api_key",
                "gandiv5_api_key",
                "gandi_livedns_key",
            ],
        )
    });
    if bearer_token.is_none() && api_key.is_none() {
        return Err("gandi credential missing bearer_token or api_key".to_string());
    }
    Ok(GandiAuth {
        api_key,
        bearer_token,
    })
}

fn parse_aws_route53_auth(
    credential_json_enc: &str,
    config_json: &str,
) -> Result<AwsRoute53Auth, String> {
    let credential_obj = parse_json_map(credential_json_enc, "credential_json_enc")?;
    let config_obj = parse_json_map(config_json, "config_json")?;
    let access_key_id = get_string(
        &credential_obj,
        &["access_key_id", "aws_access_key_id", "access_key"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["access_key_id", "aws_access_key_id", "access_key"],
        )
    })
    .ok_or_else(|| "aws credential missing access_key_id".to_string())?;
    let secret_access_key = get_string(
        &credential_obj,
        &["secret_access_key", "aws_secret_access_key", "secret_key"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["secret_access_key", "aws_secret_access_key", "secret_key"],
        )
    })
    .ok_or_else(|| "aws credential missing secret_access_key".to_string())?;
    let hosted_zone_id = get_string(
        &credential_obj,
        &["hosted_zone_id", "zone_id", "aws_hosted_zone_id"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["hosted_zone_id", "zone_id", "aws_hosted_zone_id"],
        )
    })
    .filter(|value| !value.trim().is_empty());
    let session_token = get_string(&credential_obj, &["session_token", "aws_session_token"])
        .or_else(|| get_string(&config_obj, &["session_token", "aws_session_token"]));
    let private_zone = get_bool(&credential_obj, &["private_zone", "aws_private_zone"])
        .or_else(|| get_bool(&config_obj, &["private_zone", "aws_private_zone"]))
        .unwrap_or(false);
    Ok(AwsRoute53Auth {
        access_key_id,
        secret_access_key,
        hosted_zone_id,
        session_token,
        private_zone,
    })
}

fn parse_huaweicloud_auth(
    credential_json_enc: &str,
    config_json: &str,
) -> Result<HuaweiCloudAuth, String> {
    let credential_obj = parse_json_map(credential_json_enc, "credential_json_enc")?;
    let config_obj = parse_json_map(config_json, "config_json")?;
    let token = get_string(&credential_obj, &["token", "x_auth_token"])
        .or_else(|| get_string(&config_obj, &["token", "x_auth_token"]));
    let zone_id = get_string(&credential_obj, &["zone_id", "hosted_zone_id"])
        .or_else(|| get_string(&config_obj, &["zone_id", "hosted_zone_id"]));
    let username = get_string(
        &credential_obj,
        &["username", "huawei_username", "huaweicloud_username"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["username", "huawei_username", "huaweicloud_username"],
        )
    });
    let password = get_string(
        &credential_obj,
        &["password", "huawei_password", "huaweicloud_password"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["password", "huawei_password", "huaweicloud_password"],
        )
    });
    let domain_name = get_string(
        &credential_obj,
        &[
            "domain_name",
            "huawei_domain_name",
            "huaweicloud_domain_name",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "domain_name",
                "huawei_domain_name",
                "huaweicloud_domain_name",
            ],
        )
    });
    let access_key_id = get_string(
        &credential_obj,
        &[
            "access_key_id",
            "huaweicloud_access_key_id",
            "huawei_access_key_id",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "access_key_id",
                "huaweicloud_access_key_id",
                "huawei_access_key_id",
            ],
        )
    });
    let secret_access_key = get_string(
        &credential_obj,
        &[
            "secret_access_key",
            "huaweicloud_secret_access_key",
            "huawei_secret_access_key",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "secret_access_key",
                "huaweicloud_secret_access_key",
                "huawei_secret_access_key",
            ],
        )
    });
    let has_password_mode = username.is_some() && password.is_some() && domain_name.is_some();
    let has_access_key_mode = access_key_id.is_some() && secret_access_key.is_some();
    if token.is_none() && !has_password_mode && !has_access_key_mode {
        return Err(
            "huaweicloud requires token, access_key_id + secret_access_key, or username + password + domain_name"
                .to_string(),
        );
    }
    let iam_endpoint = get_string(
        &credential_obj,
        &["iam_endpoint", "huaweicloud_iam_endpoint"],
    )
    .or_else(|| get_string(&config_obj, &["iam_endpoint", "huaweicloud_iam_endpoint"]))
    .unwrap_or_else(|| "https://iam.myhuaweicloud.com".to_string());
    let dns_endpoint = get_string(
        &credential_obj,
        &["dns_endpoint", "huaweicloud_dns_endpoint"],
    )
    .or_else(|| get_string(&config_obj, &["dns_endpoint", "huaweicloud_dns_endpoint"]))
    .unwrap_or_else(|| "https://dns.myhuaweicloud.com".to_string());
    Ok(HuaweiCloudAuth {
        token,
        zone_id,
        username,
        password,
        domain_name,
        access_key_id,
        secret_access_key,
        iam_endpoint,
        dns_endpoint,
    })
}

fn parse_volcengine_auth(
    credential_json_enc: &str,
    config_json: &str,
) -> Result<VolcengineAuth, String> {
    let credential_obj = parse_json_map(credential_json_enc, "credential_json_enc")?;
    let config_obj = parse_json_map(config_json, "config_json")?;
    let access_key_id = get_string(
        &credential_obj,
        &["access_key_id", "ak", "volc_accesskey", "access_key"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["access_key_id", "ak", "volc_accesskey", "access_key"],
        )
    })
    .ok_or_else(|| "volcengine credential missing access_key_id".to_string())?;
    let secret_access_key = get_string(
        &credential_obj,
        &["secret_access_key", "sk", "volc_secretkey", "secret_key"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["secret_access_key", "sk", "volc_secretkey", "secret_key"],
        )
    })
    .ok_or_else(|| "volcengine credential missing secret_access_key".to_string())?;
    Ok(VolcengineAuth {
        access_key_id,
        secret_access_key,
    })
}

fn parse_googlecloud_auth(
    credential_json_enc: &str,
    config_json: &str,
) -> Result<GoogleCloudAuth, String> {
    let credential_obj = parse_json_map(credential_json_enc, "credential_json_enc")?;
    let config_obj = parse_json_map(config_json, "config_json")?;
    let access_token = get_string(
        &credential_obj,
        &[
            "access_token",
            "token",
            "google_access_token",
            "gcp_access_token",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "access_token",
                "token",
                "google_access_token",
                "gcp_access_token",
            ],
        )
    })
    .ok_or_else(|| "google credential missing access_token".to_string())?;
    let project_id = get_string(
        &credential_obj,
        &["project_id", "google_project_id", "gcp_project_id"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["project_id", "google_project_id", "gcp_project_id"],
        )
    })
    .ok_or_else(|| "google config missing project_id".to_string())?;
    let managed_zone = get_string(
        &credential_obj,
        &[
            "managed_zone",
            "zone_id",
            "google_managed_zone",
            "google_zone_name",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "managed_zone",
                "zone_id",
                "google_managed_zone",
                "google_zone_name",
            ],
        )
    })
    .ok_or_else(|| "google config missing managed_zone/zone_id".to_string())?;
    Ok(GoogleCloudAuth {
        access_token,
        project_id,
        managed_zone,
    })
}

fn parse_azure_auth(credential_json_enc: &str, config_json: &str) -> Result<AzureAuth, String> {
    let credential_obj = parse_json_map(credential_json_enc, "credential_json_enc")?;
    let config_obj = parse_json_map(config_json, "config_json")?;

    let subscription_id = get_string(
        &credential_obj,
        &[
            "subscription_id",
            "azure_subscription_id",
            "azuredns_subscriptionid",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "subscription_id",
                "azure_subscription_id",
                "azuredns_subscriptionid",
            ],
        )
    })
    .ok_or_else(|| "azure config missing subscription_id".to_string())?;
    let access_token = get_string(
        &credential_obj,
        &[
            "access_token",
            "bearer_token",
            "token",
            "azuredns_bearertoken",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "access_token",
                "bearer_token",
                "token",
                "azuredns_bearertoken",
            ],
        )
    });
    let tenant_id = get_string(
        &credential_obj,
        &["tenant_id", "azure_tenant_id", "azuredns_tenantid"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["tenant_id", "azure_tenant_id", "azuredns_tenantid"],
        )
    });
    let client_id = get_string(
        &credential_obj,
        &[
            "client_id",
            "app_id",
            "azure_client_id",
            "azure_appid",
            "azuredns_appid",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "client_id",
                "app_id",
                "azure_client_id",
                "azure_appid",
                "azuredns_appid",
            ],
        )
    });
    let client_secret = get_string(
        &credential_obj,
        &[
            "client_secret",
            "app_secret",
            "azure_client_secret",
            "azuredns_clientsecret",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "client_secret",
                "app_secret",
                "azure_client_secret",
                "azuredns_clientsecret",
            ],
        )
    });
    let auth_method = get_string(
        &credential_obj,
        &["auth_method", "azure_auth_method", "azuredns_auth_method"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["auth_method", "azure_auth_method", "azuredns_auth_method"],
        )
    });
    let oidc_token = get_string(
        &credential_obj,
        &["oidc_token", "azure_oidc_token", "azuredns_oidc_token"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["oidc_token", "azure_oidc_token", "azuredns_oidc_token"],
        )
    });
    let oidc_token_file_path = get_string(
        &credential_obj,
        &[
            "oidc_token_file_path",
            "azure_oidc_token_file_path",
            "azuredns_oidc_token_file_path",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "oidc_token_file_path",
                "azure_oidc_token_file_path",
                "azuredns_oidc_token_file_path",
            ],
        )
    });
    let oidc_request_url = get_string(
        &credential_obj,
        &[
            "oidc_request_url",
            "azure_oidc_request_url",
            "azuredns_oidc_request_url",
            "actions_id_token_request_url",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "oidc_request_url",
                "azure_oidc_request_url",
                "azuredns_oidc_request_url",
                "actions_id_token_request_url",
            ],
        )
    });
    let oidc_request_token = get_string(
        &credential_obj,
        &[
            "oidc_request_token",
            "azure_oidc_request_token",
            "azuredns_oidc_request_token",
            "actions_id_token_request_token",
        ],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &[
                "oidc_request_token",
                "azure_oidc_request_token",
                "azuredns_oidc_request_token",
                "actions_id_token_request_token",
            ],
        )
    });
    let resource_group = get_string(&credential_obj, &["resource_group", "azure_resource_group"])
        .or_else(|| get_string(&config_obj, &["resource_group", "azure_resource_group"]));
    let zone_name = get_string(&credential_obj, &["zone_name", "dns_zone"])
        .or_else(|| get_string(&config_obj, &["zone_name", "dns_zone"]));

    let auth_method_normalized = auth_method
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_ascii_lowercase());
    let has_oidc_inputs = oidc_token
        .as_ref()
        .is_some_and(|value| !value.trim().is_empty())
        || oidc_token_file_path
            .as_ref()
            .is_some_and(|value| !value.trim().is_empty())
        || (oidc_request_url
            .as_ref()
            .is_some_and(|value| !value.trim().is_empty())
            && oidc_request_token
                .as_ref()
                .is_some_and(|value| !value.trim().is_empty()));
    let has_service_principal =
        tenant_id.is_some() && client_id.is_some() && client_secret.is_some();
    let has_oidc_mode = tenant_id.is_some() && client_id.is_some() && has_oidc_inputs;

    match auth_method_normalized.as_deref() {
        Some("oidc") if !has_oidc_mode => {
            return Err(
                "azure auth_method=oidc requires tenant_id + client_id and oidc token input"
                    .to_string(),
            );
        }
        Some("service_principal") if !has_service_principal => return Err(
            "azure auth_method=service_principal requires tenant_id + client_id + client_secret"
                .to_string(),
        ),
        Some("access_token") if access_token.is_none() => {
            return Err("azure auth_method=access_token requires access_token".to_string());
        }
        Some(other)
            if other != "oidc" && other != "service_principal" && other != "access_token" =>
        {
            return Err(
                "azure auth_method must be access_token, service_principal, or oidc".to_string(),
            );
        }
        _ => {}
    }

    if access_token.is_none() && !has_oidc_mode && !has_service_principal {
        return Err(
            "azure requires access_token, tenant_id + client_id + client_secret, or oidc token auth"
                .to_string(),
        );
    }

    Ok(AzureAuth {
        subscription_id,
        tenant_id,
        client_id,
        client_secret,
        access_token,
        auth_method: auth_method_normalized,
        oidc_token,
        oidc_token_file_path,
        oidc_request_url,
        oidc_request_token,
        resource_group,
        zone_name,
    })
}

fn provider_record_name(zone: &str, fqdn: &str) -> String {
    let sub = derive_sub_domain(zone, fqdn);
    if sub == "@" { "".to_string() } else { sub }
}

fn gandi_record_name(zone: &str, fqdn: &str) -> String {
    let name = provider_record_name(zone, fqdn);
    if name.is_empty() {
        "@".to_string()
    } else {
        name
    }
}

fn derive_sub_domain(zone: &str, fqdn: &str) -> String {
    let zone_norm = zone.trim_end_matches('.').to_ascii_lowercase();
    let fqdn_norm = fqdn.trim_end_matches('.').to_ascii_lowercase();
    if fqdn_norm == zone_norm {
        return "@".to_string();
    }
    let suffix = format!(".{}", zone_norm);
    if let Some(prefix) = fqdn_norm.strip_suffix(&suffix)
        && !prefix.is_empty()
    {
        return prefix.to_string();
    }
    fqdn_norm
}

async fn dnspod_api_form(
    client: &reqwest::Client,
    auth: &DnspodAuth,
    endpoint: &str,
    mut form: Vec<(String, String)>,
) -> Result<Value, String> {
    form.push((
        "login_token".to_string(),
        format!("{},{}", auth.token_id, auth.token_key),
    ));
    form.push(("format".to_string(), "json".to_string()));
    form.push(("lang".to_string(), "en".to_string()));

    let response = client
        .post(endpoint)
        .form(&form)
        .send()
        .await
        .map_err(|e| format!("dnspod api request failed: {}", e))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|e| format!("dnspod api parse response failed: {}", e))?;
    if !status.is_success() {
        return Err(format!("dnspod api returned status {}", status));
    }
    let code = body
        .get("status")
        .and_then(|v| v.get("code"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| "dnspod api response missing status.code".to_string())?;
    if code != "1" {
        let message = body
            .get("status")
            .and_then(|v| v.get("message"))
            .and_then(|v| v.as_str())
            .unwrap_or("unknown error");
        return Err(format!("dnspod api error {}: {}", code, message));
    }
    Ok(body)
}

async fn dnspod_upsert_record(
    client: &reqwest::Client,
    auth: &DnspodAuth,
    config_json: &str,
    record: ProviderRecordRequest<'_>,
) -> Result<(), String> {
    let config = parse_json_map(config_json, "config_json")?;
    let record_line = get_string(&config, &["record_line"]).unwrap_or_else(|| "默认".to_string());
    let sub_domain = derive_sub_domain(record.zone, record.fqdn);
    let record_type = record.kind.as_provider_value().to_string();

    let list_body = dnspod_api_form(
        client,
        auth,
        "https://dnsapi.cn/Record.List",
        vec![
            ("domain".to_string(), record.zone.to_string()),
            ("sub_domain".to_string(), sub_domain.to_string()),
            ("record_type".to_string(), record_type.to_string()),
        ],
    )
    .await?;

    let record_id = list_body
        .get("records")
        .and_then(|v| v.as_array())
        .and_then(|rows| rows.first())
        .and_then(|row| row.get("id"))
        .and_then(|v| v.as_str())
        .map(str::to_string);

    if let Some(record_id) = record_id {
        let _ = dnspod_api_form(
            client,
            auth,
            "https://dnsapi.cn/Record.Modify",
            vec![
                ("domain".to_string(), record.zone.to_string()),
                ("record_id".to_string(), record_id),
                ("sub_domain".to_string(), sub_domain),
                ("record_type".to_string(), record_type),
                ("record_line".to_string(), record_line),
                ("value".to_string(), record.content.to_string()),
                ("ttl".to_string(), record.ttl.to_string()),
            ],
        )
        .await?;
    } else {
        let _ = dnspod_api_form(
            client,
            auth,
            "https://dnsapi.cn/Record.Create",
            vec![
                ("domain".to_string(), record.zone.to_string()),
                ("sub_domain".to_string(), sub_domain),
                ("record_type".to_string(), record_type),
                ("record_line".to_string(), record_line),
                ("value".to_string(), record.content.to_string()),
                ("ttl".to_string(), record.ttl.to_string()),
            ],
        )
        .await?;
    }
    Ok(())
}

async fn dnspod_delete_record(
    client: &reqwest::Client,
    auth: &DnspodAuth,
    record: ProviderRecordRequest<'_>,
    content_filter: Option<&str>,
) -> Result<bool, String> {
    let sub_domain = derive_sub_domain(record.zone, record.fqdn);
    let record_type = record.kind.as_provider_value().to_string();

    let list_body = dnspod_api_form(
        client,
        auth,
        "https://dnsapi.cn/Record.List",
        vec![
            ("domain".to_string(), record.zone.to_string()),
            ("sub_domain".to_string(), sub_domain.to_string()),
            ("record_type".to_string(), record_type.to_string()),
        ],
    )
    .await?;

    let rows = list_body
        .get("records")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if rows.is_empty() {
        return Ok(false);
    }

    let wanted = content_filter.map(str::trim).filter(|v| !v.is_empty());
    let pick = if let Some(wanted) = wanted {
        rows.iter().find(|row| {
            row.get("value")
                .and_then(|v| v.as_str())
                .map(|c| c.trim() == wanted)
                .unwrap_or(false)
        })
    } else {
        rows.first()
    };
    let record_id = pick
        .and_then(|row| row.get("id"))
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let Some(record_id) = record_id else {
        return Ok(false);
    };

    let _ = dnspod_api_form(
        client,
        auth,
        "https://dnsapi.cn/Record.Remove",
        vec![
            ("domain".to_string(), record.zone.to_string()),
            ("record_id".to_string(), record_id),
        ],
    )
    .await?;

    Ok(true)
}

fn percent_encode_aliyun(input: &str) -> String {
    input
        .bytes()
        .flat_map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                vec![b as char]
            }
            _ => format!("%{:02X}", b).chars().collect(),
        })
        .collect()
}

fn aliyun_timestamp() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn aliyun_nonce() -> String {
    uuid::Uuid::now_v7().to_string()
}

fn aliyun_signature(
    method: &str,
    params: &[(String, String)],
    access_key_secret: &str,
) -> Result<String, String> {
    let canonicalized = params
        .iter()
        .map(|(k, v)| format!("{}={}", percent_encode_aliyun(k), percent_encode_aliyun(v)))
        .collect::<Vec<_>>()
        .join("&");
    let string_to_sign = format!(
        "{}&%2F&{}",
        method.to_ascii_uppercase(),
        percent_encode_aliyun(&canonicalized)
    );
    let key = format!("{}&", access_key_secret);
    let mut mac = Hmac::<Sha1>::new_from_slice(key.as_bytes())
        .map_err(|e| format!("aliyun signature init failed: {}", e))?;
    mac.update(string_to_sign.as_bytes());
    let sig = mac.finalize().into_bytes();
    Ok(base64::engine::general_purpose::STANDARD.encode(sig))
}

async fn aliyun_api_json(
    client: &reqwest::Client,
    auth: &AliyunAuth,
    action: &str,
    mut specific: Vec<(String, String)>,
) -> Result<Value, String> {
    let mut params = vec![
        ("Format".to_string(), "JSON".to_string()),
        ("Version".to_string(), "2015-01-09".to_string()),
        ("AccessKeyId".to_string(), auth.access_key_id.to_string()),
        ("SignatureMethod".to_string(), "HMAC-SHA1".to_string()),
        ("Timestamp".to_string(), aliyun_timestamp()),
        ("SignatureVersion".to_string(), "1.0".to_string()),
        ("SignatureNonce".to_string(), aliyun_nonce()),
        ("Action".to_string(), action.to_string()),
    ];
    if let Some(security_token) = auth
        .security_token
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        params.push(("SecurityToken".to_string(), security_token.to_string()));
    }
    params.append(&mut specific);
    params.sort_by(|a, b| a.0.cmp(&b.0));
    let signature = aliyun_signature("GET", &params, &auth.access_key_secret)?;
    params.push(("Signature".to_string(), signature));

    let mut url = reqwest::Url::parse("https://alidns.aliyuncs.com/")
        .map_err(|e| format!("aliyun api url parse failed: {}", e))?;
    {
        let mut qp = url.query_pairs_mut();
        for (k, v) in &params {
            qp.append_pair(k, v);
        }
    }

    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("aliyun api request failed: {}", e))?;
    let status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("aliyun api parse response failed: {}", e))?;
    if !status.is_success() {
        return Err(format!("aliyun api returned status {}", status));
    }
    if body.get("Code").and_then(|v| v.as_str()).is_some() {
        let code = body
            .get("Code")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown");
        let message = body
            .get("Message")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        return Err(format!("aliyun api error: {} {}", code, message));
    }
    Ok(body)
}

async fn aliyun_upsert_record(
    client: &reqwest::Client,
    auth: &AliyunAuth,
    zone: &str,
    fqdn: &str,
    kind: DnsRecordKind,
    content: &str,
    ttl: i32,
) -> Result<(), String> {
    let rr = derive_sub_domain(zone, fqdn);
    let record_type = kind.as_provider_value().to_string();
    let list = aliyun_api_json(
        client,
        auth,
        "DescribeSubDomainRecords",
        vec![
            ("SubDomain".to_string(), fqdn.to_string()),
            ("Type".to_string(), record_type.to_string()),
        ],
    )
    .await?;

    let record_id = list
        .get("DomainRecords")
        .and_then(|v| v.get("Record"))
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|row| row.get("RecordId"))
        .and_then(|v| v.as_i64())
        .map(|v| v.to_string());

    if let Some(record_id) = record_id {
        let _ = aliyun_api_json(
            client,
            auth,
            "UpdateDomainRecord",
            vec![
                ("RecordId".to_string(), record_id),
                ("RR".to_string(), rr),
                ("Type".to_string(), record_type),
                ("Value".to_string(), content.to_string()),
                ("TTL".to_string(), ttl.to_string()),
            ],
        )
        .await?;
    } else {
        let _ = aliyun_api_json(
            client,
            auth,
            "AddDomainRecord",
            vec![
                ("DomainName".to_string(), zone.to_string()),
                ("RR".to_string(), rr),
                ("Type".to_string(), record_type),
                ("Value".to_string(), content.to_string()),
                ("TTL".to_string(), ttl.to_string()),
            ],
        )
        .await?;
    }
    Ok(())
}

async fn aliyun_delete_record(
    client: &reqwest::Client,
    auth: &AliyunAuth,
    record: ProviderRecordRequest<'_>,
    content_filter: Option<&str>,
) -> Result<bool, String> {
    let record_type = record.kind.as_provider_value().to_string();
    let list = aliyun_api_json(
        client,
        auth,
        "DescribeSubDomainRecords",
        vec![
            ("SubDomain".to_string(), record.fqdn.to_string()),
            ("Type".to_string(), record_type.to_string()),
        ],
    )
    .await?;

    let rows = list
        .get("DomainRecords")
        .and_then(|v| v.get("Record"))
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if rows.is_empty() {
        return Ok(false);
    }
    let wanted = content_filter.map(str::trim).filter(|v| !v.is_empty());
    let pick = if let Some(wanted) = wanted {
        rows.iter().find(|row| {
            row.get("Value")
                .and_then(|v| v.as_str())
                .map(|c| c.trim() == wanted)
                .unwrap_or(false)
        })
    } else {
        rows.first()
    };

    let record_id = pick.and_then(|row| row.get("RecordId")).and_then(|v| {
        v.as_i64()
            .map(|n| n.to_string())
            .or_else(|| v.as_str().map(str::to_string))
    });
    let Some(record_id) = record_id else {
        return Ok(false);
    };

    let _ = aliyun_api_json(
        client,
        auth,
        "DeleteDomainRecord",
        vec![("RecordId".to_string(), record_id)],
    )
    .await?;
    Ok(true)
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key)
        .map_err(|e| format!("hmac sha256 init failed: {}", e))?;
    mac.update(data);
    Ok(mac.finalize().into_bytes().to_vec())
}

fn to_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect::<String>()
}

async fn tencentcloud_api_json(
    client: &reqwest::Client,
    auth: &TencentCloudAuth,
    action: &str,
    payload: Value,
) -> Result<Value, String> {
    let service = "dnspod";
    let host = "dnspod.tencentcloudapi.com";
    let version = "2021-03-23";
    let timestamp = chrono::Utc::now().timestamp();
    let date = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let payload_raw = payload.to_string();
    let hashed_payload = to_hex(&Sha256::digest(payload_raw.as_bytes()));
    let canonical_request = format!(
        "POST\n/\n\ncontent-type:application/json; charset=utf-8\nhost:{}\n\ncontent-type;host\n{}",
        host, hashed_payload
    );
    let credential_scope = format!("{}/{}/tc3_request", date, service);
    let string_to_sign = format!(
        "TC3-HMAC-SHA256\n{}\n{}\n{}",
        timestamp,
        credential_scope,
        to_hex(&Sha256::digest(canonical_request.as_bytes()))
    );

    let secret_date = hmac_sha256(
        format!("TC3{}", auth.secret_key).as_bytes(),
        date.as_bytes(),
    )?;
    let secret_service = hmac_sha256(&secret_date, service.as_bytes())?;
    let secret_signing = hmac_sha256(&secret_service, b"tc3_request")?;
    let signature = to_hex(&hmac_sha256(&secret_signing, string_to_sign.as_bytes())?);
    let authorization = format!(
        "TC3-HMAC-SHA256 Credential={}/{}, SignedHeaders=content-type;host, Signature={}",
        auth.secret_id, credential_scope, signature
    );

    let response = client
        .post(format!("https://{}", host))
        .header("Authorization", authorization)
        .header("Content-Type", "application/json; charset=utf-8")
        .header("Host", host)
        .header("X-TC-Action", action)
        .header("X-TC-Version", version)
        .header("X-TC-Timestamp", timestamp.to_string())
        .header("X-TC-Language", "en-US")
        .body(payload_raw)
        .send()
        .await
        .map_err(|e| format!("tencentcloud api request failed: {}", e))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|e| format!("tencentcloud api parse response failed: {}", e))?;
    if !status.is_success() {
        return Err(format!("tencentcloud api returned status {}", status));
    }
    if body.get("Response").and_then(|v| v.get("Error")).is_some() {
        let code = body
            .get("Response")
            .and_then(|v| v.get("Error"))
            .and_then(|v| v.get("Code"))
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown");
        let msg = body
            .get("Response")
            .and_then(|v| v.get("Error"))
            .and_then(|v| v.get("Message"))
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        return Err(format!("tencentcloud api error {}: {}", code, msg));
    }
    Ok(body)
}

async fn tencentcloud_upsert_record(
    client: &reqwest::Client,
    auth: &TencentCloudAuth,
    zone: &str,
    fqdn: &str,
    kind: DnsRecordKind,
    content: &str,
    ttl: i32,
) -> Result<(), String> {
    let sub_domain = derive_sub_domain(zone, fqdn);
    let record_type = kind.as_provider_value().to_string();
    let list = tencentcloud_api_json(
        client,
        auth,
        "DescribeRecordList",
        json!({
            "Domain": zone,
            "Subdomain": sub_domain,
            "RecordType": record_type,
            "Offset": 0,
            "Limit": 1
        }),
    )
    .await?;

    let record_id = list
        .get("Response")
        .and_then(|v| v.get("RecordList"))
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|row| row.get("RecordId"))
        .and_then(|v| v.as_u64());

    if let Some(record_id) = record_id {
        let _ = tencentcloud_api_json(
            client,
            auth,
            "ModifyRecord",
            json!({
                "Domain": zone,
                "RecordId": record_id,
                "SubDomain": derive_sub_domain(zone, fqdn),
                "RecordType": kind.as_provider_value(),
                "RecordLine": "默认",
                "Value": content,
                "TTL": ttl
            }),
        )
        .await?;
    } else {
        let _ = tencentcloud_api_json(
            client,
            auth,
            "CreateRecord",
            json!({
                "Domain": zone,
                "SubDomain": derive_sub_domain(zone, fqdn),
                "RecordType": kind.as_provider_value(),
                "RecordLine": "默认",
                "Value": content,
                "TTL": ttl
            }),
        )
        .await?;
    }
    Ok(())
}

async fn tencentcloud_delete_record(
    client: &reqwest::Client,
    auth: &TencentCloudAuth,
    record: ProviderRecordRequest<'_>,
    content_filter: Option<&str>,
) -> Result<bool, String> {
    let sub_domain = derive_sub_domain(record.zone, record.fqdn);
    let record_type = record.kind.as_provider_value().to_string();
    let list = tencentcloud_api_json(
        client,
        auth,
        "DescribeRecordList",
        json!({
            "Domain": record.zone,
            "Subdomain": sub_domain,
            "RecordType": record_type,
            "Offset": 0,
            "Limit": 50
        }),
    )
    .await?;

    let rows = list
        .get("Response")
        .and_then(|v| v.get("RecordList"))
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if rows.is_empty() {
        return Ok(false);
    }

    let wanted = content_filter.map(str::trim).filter(|v| !v.is_empty());
    let pick = if let Some(wanted) = wanted {
        rows.iter().find(|row| {
            row.get("Value")
                .and_then(|v| v.as_str())
                .map(|c| c.trim() == wanted)
                .unwrap_or(false)
        })
    } else {
        rows.first()
    };

    let record_id = pick
        .and_then(|row| row.get("RecordId"))
        .and_then(|v| v.as_u64());
    let Some(record_id) = record_id else {
        return Ok(false);
    };

    let _ = tencentcloud_api_json(
        client,
        auth,
        "DeleteRecord",
        json!({
            "Domain": record.zone,
            "RecordId": record_id
        }),
    )
    .await?;
    Ok(true)
}

async fn build_http_client(timeout_sec: u64) -> Result<reqwest::Client, String> {
    let cfg_arc = crate::config::get_externalize_net_config()
        .ok_or_else(|| "externalize_net config manager is not initialized".to_string())?;
    let cfg = cfg_arc.read().await;
    let allow_insecure_tls = cfg
        .externalize_net
        .allow_insecure_tls
        .ok_or_else(|| "externalize_net.allow_insecure_tls is missing".to_string())?;

    crate::ensure_tls_crypto_provider()?;
    reqwest::Client::builder()
        .danger_accept_invalid_certs(allow_insecure_tls)
        .timeout(Duration::from_secs(timeout_sec))
        .build()
        .map_err(|e| format!("build provider http client failed: {}", e))
}

fn normalize_key(key: &str) -> String {
    key.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn get_string(obj: &Map<String, Value>, keys: &[&str]) -> Option<String> {

    for key in keys {
        if let Some(v) = obj.get(*key).and_then(|v| v.as_str()) {
            return Some(v.to_string());
        }
    }


    let mut normalized_map: HashMap<String, String> = HashMap::new();
    for (k, v) in obj {
        if let Some(s) = v.as_str() {
            normalized_map
                .entry(normalize_key(k))
                .or_insert_with(|| s.to_string());
        }
    }
    for key in keys {
        let norm = normalize_key(key);
        if let Some(v) = normalized_map.get(&norm) {
            return Some(v.to_string());
        }
    }
    None
}

fn parse_json_map(raw: &str, field: &str) -> Result<Map<String, Value>, String> {
    let value: Value =
        serde_json::from_str(raw).map_err(|e| format!("{} is invalid json: {}", field, e))?;
    value
        .as_object()
        .cloned()
        .ok_or_else(|| format!("{} must be a json object", field))
}

fn get_bool(map: &Map<String, Value>, keys: &[&str]) -> Option<bool> {
    keys.iter().find_map(|key| match map.get(*key) {
        Some(Value::Bool(value)) => Some(*value),
        Some(Value::String(value)) => match value.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Some(true),
            "false" | "0" | "no" | "off" => Some(false),
            _ => None,
        },
        Some(Value::Number(value)) => value.as_i64().map(|number| number != 0),
        _ => None,
    })
}

fn split_login_token(value: &str) -> Option<(String, String)> {
    let (left, right) = value.split_once(',')?;
    let token_id = left.trim();
    let token_key = right.trim();
    if token_id.is_empty() || token_key.is_empty() {
        return None;
    }
    Some((token_id.to_string(), token_key.to_string()))
}

fn extract_xml_tag_text(input: &str, tag: &str) -> Option<String> {
    let start_tag = format!("<{}>", tag);
    let end_tag = format!("</{}>", tag);
    let start = input.find(&start_tag)? + start_tag.len();
    let end = input[start..].find(&end_tag)? + start;
    Some(input[start..end].trim().to_string())
}

fn extract_xml_sections<'a>(input: &'a str, tag: &str) -> Vec<&'a str> {
    let start_tag = format!("<{}>", tag);
    let end_tag = format!("</{}>", tag);
    let mut sections = Vec::new();
    let mut cursor = 0;
    while let Some(start_rel) = input[cursor..].find(&start_tag) {
        let start = cursor + start_rel + start_tag.len();
        let Some(end_rel) = input[start..].find(&end_tag) else {
            break;
        };
        let end = start + end_rel;
        sections.push(&input[start..end]);
        cursor = end + end_tag.len();
    }
    sections
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AwsHostedZoneCandidate {
    id: String,
    name: String,
    private_zone: bool,
}

fn aws_extract_hosted_zone_candidates(xml: &str) -> Vec<AwsHostedZoneCandidate> {
    extract_xml_sections(xml, "HostedZone")
        .into_iter()
        .filter_map(|section| {
            let id = extract_xml_tag_text(section, "Id")?;
            let name = extract_xml_tag_text(section, "Name")?;
            let private_zone = extract_xml_tag_text(section, "PrivateZone")
                .is_some_and(|value| value.eq_ignore_ascii_case("true"));
            Some(AwsHostedZoneCandidate {
                id: id.trim().trim_start_matches("/hostedzone/").to_string(),
                name: name.trim().trim_end_matches('.').to_string(),
                private_zone,
            })
        })
        .collect()
}

fn huaweicloud_password_mode_enabled(auth: &HuaweiCloudAuth) -> bool {
    auth.username
        .as_deref()
        .is_some_and(|value| !value.trim().is_empty())
        && auth
            .password
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty())
        && auth
            .domain_name
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty())
}

fn extract_endpoint(
    credential_json_enc: &str,
    config_json: &str,
) -> Result<CallbackEndpoint, String> {
    let mut credential_obj = parse_json_map(credential_json_enc, "credential_json_enc")?;
    let mut config_obj = parse_json_map(config_json, "config_json")?;

    let url = get_string(&credential_obj, &["url", "callback_url"])
        .or_else(|| get_string(&config_obj, &["url", "callback_url"]))
        .ok_or_else(|| "callback provider missing url/callback_url".to_string())?;
    if url.trim().is_empty() {
        return Err("callback provider url must not be empty".to_string());
    }

    let method = get_string(&credential_obj, &["method"])
        .or_else(|| get_string(&config_obj, &["method"]))
        .unwrap_or_else(|| "POST".to_string())
        .trim()
        .to_ascii_uppercase();
    if method != "POST" && method != "GET" {
        return Err("callback provider method must be GET or POST".to_string());
    }

    let headers_value = credential_obj
        .remove("headers")
        .or_else(|| config_obj.remove("headers"));
    let headers = match headers_value {
        None => Map::new(),
        Some(Value::Object(map)) => map,
        Some(_) => return Err("callback provider headers must be a json object".to_string()),
    };

    Ok(CallbackEndpoint {
        url,
        method,
        headers,
    })
}

fn parse_cloudflare_auth(
    credential_json_enc: &str,
    config_json: &str,
) -> Result<(CloudflareAuth, Option<String>), String> {
    let credential_obj = parse_json_map(credential_json_enc, "credential_json_enc")?;
    let config_obj = parse_json_map(config_json, "config_json")?;

    let api_token = get_string(
        &credential_obj,
        &["api_token", "token", "dns_api_token", "cf_token", "secret"],
    )
    .or_else(|| {
        get_string(
            &config_obj,
            &["api_token", "token", "dns_api_token", "cf_token", "secret"],
        )
    });
    let email = get_string(&credential_obj, &["email", "api_email", "cf_email"])
        .or_else(|| get_string(&config_obj, &["email", "api_email", "cf_email"]));
    let api_key = get_string(&credential_obj, &["api_key", "key", "cf_key"])
        .or_else(|| get_string(&config_obj, &["api_key", "key", "cf_key"]));

    if api_token.is_none() && (email.is_none() || api_key.is_none()) {
        return Err("cloudflare credential requires api_token, or email + api_key".to_string());
    }

    let zone_id = get_string(&credential_obj, &["zone_id", "cf_zone_id"])
        .or_else(|| get_string(&config_obj, &["zone_id", "cf_zone_id"]));

    Ok((
        CloudflareAuth {
            api_token,
            email,
            api_key,
        },
        zone_id,
    ))
}

fn apply_cloudflare_auth(
    req: reqwest::RequestBuilder,
    auth: &CloudflareAuth,
) -> Result<reqwest::RequestBuilder, String> {
    if let Some(token) = &auth.api_token {
        return Ok(req.bearer_auth(token));
    }

    let email = auth
        .email
        .as_ref()
        .ok_or_else(|| "cloudflare email missing".to_string())?;
    let api_key = auth
        .api_key
        .as_ref()
        .ok_or_else(|| "cloudflare api_key missing".to_string())?;
    Ok(req
        .header("X-Auth-Email", email)
        .header("X-Auth-Key", api_key))
}

async fn cloudflare_api_json(
    req: reqwest::RequestBuilder,
    auth: &CloudflareAuth,
) -> Result<Value, String> {
    let req = apply_cloudflare_auth(req, auth)?;
    let resp = req
        .send()
        .await
        .map_err(|e| format!("cloudflare api request failed: {}", e))?;
    let status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("cloudflare api response parse failed: {}", e))?;
    if !status.is_success() {
        let errors = body
            .get("errors")
            .cloned()
            .unwrap_or_else(|| Value::String("unknown".to_string()));
        let messages = body
            .get("messages")
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new()));
        return Err(format!(
            "cloudflare api returned status {}: errors={}, messages={}",
            status, errors, messages
        ));
    }
    if body.get("success").and_then(|v| v.as_bool()) != Some(true) {
        let errors = match body.get("errors").cloned() {
            Some(v) => v,
            None => Value::String("unknown".to_string()),
        };
        return Err(format!(
            "cloudflare api returned unsuccessful response: {}",
            errors
        ));
    }
    Ok(body)
}

async fn cloudflare_resolve_zone_id(
    client: &reqwest::Client,
    auth: &CloudflareAuth,
    zone: &str,
) -> Result<String, String> {
    let url = reqwest::Url::parse_with_params(
        "https://api.cloudflare.com/client/v4/zones",
        &[("name", zone), ("status", "active"), ("per_page", "1")],
    )
    .map_err(|e| format!("cloudflare zones url build failed: {}", e))?;
    let body = cloudflare_api_json(client.get(url), auth).await?;
    let zone_id = body
        .get("result")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|row| row.get("id"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("cloudflare zone '{}' not found", zone))?;
    Ok(zone_id.to_string())
}

async fn cloudflare_upsert_record(
    client: &reqwest::Client,
    auth: &CloudflareAuth,
    record: CloudflareRecordRequest<'_>,
) -> Result<(), String> {
    let list_url = reqwest::Url::parse_with_params(
        &format!(
            "https://api.cloudflare.com/client/v4/zones/{}/dns_records",
            record.zone_id
        ),
        &[
            ("type", record.record_type),
            ("name", record.fqdn),
            ("per_page", "1"),
        ],
    )
    .map_err(|e| format!("cloudflare dns_records query url build failed: {}", e))?;

    let list_body = cloudflare_api_json(client.get(list_url), auth).await?;
    let record_id = list_body
        .get("result")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|row| row.get("id"))
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let payload = json!({
        "type": record.record_type,
        "name": record.fqdn,
        "content": record.content,
        "ttl": record.ttl,
        "proxied": record.proxied,
    });

    if let Some(record_id) = record_id {
        let update_url = format!(
            "https://api.cloudflare.com/client/v4/zones/{}/dns_records/{}",
            record.zone_id, record_id
        );
        let _ = cloudflare_api_json(client.put(update_url).json(&payload), auth).await?;
    } else {
        let create_url = format!(
            "https://api.cloudflare.com/client/v4/zones/{}/dns_records",
            record.zone_id
        );
        let _ = cloudflare_api_json(client.post(create_url).json(&payload), auth).await?;
    }

    Ok(())
}

async fn cloudflare_delete_record(
    client: &reqwest::Client,
    auth: &CloudflareAuth,
    zone_id: &str,
    record: ProviderRecordRequest<'_>,
    content_filter: Option<&str>,
) -> Result<bool, String> {
    let list_url = reqwest::Url::parse_with_params(
        &format!(
            "https://api.cloudflare.com/client/v4/zones/{}/dns_records",
            zone_id
        ),
        &[
            ("type", record.kind.as_provider_value()),
            ("name", record.fqdn),
            ("per_page", "100"),
        ],
    )
    .map_err(|e| format!("cloudflare dns_records query url build failed: {}", e))?;

    let list_body = cloudflare_api_json(client.get(list_url), auth).await?;
    let rows = list_body
        .get("result")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if rows.is_empty() {
        return Ok(false);
    }

    let pick_id =
        |r: &Value| -> Option<String> { r.get("id").and_then(|v| v.as_str()).map(str::to_string) };
    let wanted = content_filter.map(str::trim).filter(|v| !v.is_empty());
    let record_id = if let Some(wanted) = wanted {
        rows.iter()
            .find(|row| {
                row.get("content")
                    .and_then(|v| v.as_str())
                    .map(|c| c.trim() == wanted)
                    .unwrap_or(false)
            })
            .and_then(pick_id)
    } else {
        rows.first().and_then(pick_id)
    };

    let Some(record_id) = record_id else {
        return Ok(false);
    };

    let delete_url = format!(
        "https://api.cloudflare.com/client/v4/zones/{}/dns_records/{}",
        zone_id, record_id
    );
    let _ = cloudflare_api_json(client.delete(delete_url), auth).await?;
    Ok(true)
}

async fn digitalocean_upsert_record(
    client: &reqwest::Client,
    auth: &DigitalOceanAuth,
    zone: &str,
    fqdn: &str,
    kind: DnsRecordKind,
    content: &str,
    ttl: i32,
) -> Result<(), String> {
    let name = derive_sub_domain(zone, fqdn);
    let record_type = kind.as_provider_value();
    let list_url = reqwest::Url::parse_with_params(
        &format!("https://api.digitalocean.com/v2/domains/{}/records", zone),
        &[
            ("type", record_type),
            ("name", name.as_str()),
            ("per_page", "1"),
        ],
    )
    .map_err(|e| format!("digitalocean records query url build failed: {}", e))?;

    let list_resp = client
        .get(list_url)
        .bearer_auth(&auth.api_token)
        .send()
        .await
        .map_err(|e| format!("digitalocean api request failed: {}", e))?;
    let status = list_resp.status();
    let body: Value = list_resp
        .json()
        .await
        .map_err(|e| format!("digitalocean api parse response failed: {}", e))?;
    if !status.is_success() {
        return Err(format!("digitalocean api returned status {}", status));
    }

    let record_id = body
        .get("domain_records")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|row| row.get("id"))
        .and_then(|v| v.as_u64());

    let payload = json!({
        "type": record_type,
        "name": name,
        "data": content,
        "ttl": ttl,
    });

    if let Some(record_id) = record_id {
        let update_url = format!(
            "https://api.digitalocean.com/v2/domains/{}/records/{}",
            zone, record_id
        );
        let resp = client
            .put(update_url)
            .bearer_auth(&auth.api_token)
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("digitalocean update request failed: {}", e))?;
        if !resp.status().is_success() {
            return Err(format!(
                "digitalocean update returned status {}",
                resp.status()
            ));
        }
    } else {
        let create_url = format!("https://api.digitalocean.com/v2/domains/{}/records", zone);
        let resp = client
            .post(create_url)
            .bearer_auth(&auth.api_token)
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("digitalocean create request failed: {}", e))?;
        if !resp.status().is_success() {
            return Err(format!(
                "digitalocean create returned status {}",
                resp.status()
            ));
        }
    }

    Ok(())
}

async fn digitalocean_delete_record(
    client: &reqwest::Client,
    auth: &DigitalOceanAuth,
    record: ProviderRecordRequest<'_>,
    content_filter: Option<&str>,
) -> Result<bool, String> {
    let name = derive_sub_domain(record.zone, record.fqdn);
    let record_type = record.kind.as_provider_value();
    let list_url = reqwest::Url::parse_with_params(
        &format!(
            "https://api.digitalocean.com/v2/domains/{}/records",
            record.zone
        ),
        &[
            ("type", record_type),
            ("name", name.as_str()),
            ("per_page", "200"),
        ],
    )
    .map_err(|e| format!("digitalocean records query url build failed: {}", e))?;
    let resp = client
        .get(list_url)
        .bearer_auth(&auth.api_token)
        .send()
        .await
        .map_err(|e| format!("digitalocean api request failed: {}", e))?;
    let status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("digitalocean api parse response failed: {}", e))?;
    if !status.is_success() {
        return Err(format!("digitalocean api returned status {}", status));
    }
    let rows = body
        .get("domain_records")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if rows.is_empty() {
        return Ok(false);
    }
    let wanted = content_filter.map(str::trim).filter(|v| !v.is_empty());
    let pick = if let Some(wanted) = wanted {
        rows.iter().find(|row| {
            row.get("data")
                .and_then(|v| v.as_str())
                .map(|s| s.trim() == wanted)
                .unwrap_or(false)
        })
    } else {
        rows.first()
    };
    let record_id = pick.and_then(|row| row.get("id")).and_then(|v| v.as_u64());
    let Some(record_id) = record_id else {
        return Ok(false);
    };
    let del_url = format!(
        "https://api.digitalocean.com/v2/domains/{}/records/{}",
        record.zone, record_id
    );
    let del = client
        .delete(del_url)
        .bearer_auth(&auth.api_token)
        .send()
        .await
        .map_err(|e| format!("digitalocean delete request failed: {}", e))?;
    if del.status().as_u16() == 404 {
        return Ok(false);
    }
    if !del.status().is_success() {
        return Err(format!(
            "digitalocean delete returned status {}",
            del.status()
        ));
    }
    Ok(true)
}

async fn godaddy_upsert_record(
    client: &reqwest::Client,
    auth: &GoDaddyAuth,
    zone: &str,
    fqdn: &str,
    kind: DnsRecordKind,
    content: &str,
    ttl: i32,
) -> Result<(), String> {
    let name = derive_sub_domain(zone, fqdn);
    let record_type = kind.as_provider_value();
    let auth_header = format!("sso-key {}:{}", auth.key, auth.secret);
    let url = format!(
        "https://api.godaddy.com/v1/domains/{}/records/{}/{}",
        zone, record_type, name
    );
    let payload = json!([
        {
            "data": content,
            "ttl": ttl,
        }
    ]);
    let resp = client
        .put(url)
        .header("Authorization", auth_header)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("godaddy api request failed: {}", e))?;
    if !resp.status().is_success() {
        return Err(format!("godaddy api returned status {}", resp.status()));
    }
    Ok(())
}

async fn godaddy_delete_record(
    client: &reqwest::Client,
    auth: &GoDaddyAuth,
    record: ProviderRecordRequest<'_>,
) -> Result<bool, String> {
    let name = derive_sub_domain(record.zone, record.fqdn);
    let record_type = record.kind.as_provider_value();
    let auth_header = format!("sso-key {}:{}", auth.key, auth.secret);
    let url = format!(
        "https://api.godaddy.com/v1/domains/{}/records/{}/{}",
        record.zone, record_type, name
    );
    let resp = client
        .delete(url)
        .header("Authorization", auth_header)
        .send()
        .await
        .map_err(|e| format!("godaddy api request failed: {}", e))?;
    if resp.status().as_u16() == 404 {
        return Ok(false);
    }
    if !resp.status().is_success() {
        return Err(format!("godaddy api returned status {}", resp.status()));
    }
    Ok(true)
}

async fn vultr_upsert_record(
    client: &reqwest::Client,
    auth: &VultrAuth,
    zone: &str,
    fqdn: &str,
    kind: DnsRecordKind,
    content: &str,
    ttl: i32,
) -> Result<(), String> {
    let name = provider_record_name(zone, fqdn);
    let record_type = kind.as_provider_value();
    let list_url = reqwest::Url::parse_with_params(
        &format!("https://api.vultr.com/v2/domains/{}/records", zone),
        &[
            ("name", name.as_str()),
            ("type", record_type),
            ("per_page", "1"),
        ],
    )
    .map_err(|e| format!("vultr records query url build failed: {}", e))?;
    let list_resp = client
        .get(list_url)
        .bearer_auth(&auth.api_key)
        .send()
        .await
        .map_err(|e| format!("vultr api request failed: {}", e))?;
    let status = list_resp.status();
    let body: Value = list_resp
        .json()
        .await
        .map_err(|e| format!("vultr api parse response failed: {}", e))?;
    if !status.is_success() {
        return Err(format!("vultr api returned status {}", status));
    }

    let record_id = body
        .get("records")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|row| row.get("id"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .or_else(|| {
            body.get("records")
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.first())
                .and_then(|row| row.get("id"))
                .and_then(|v| v.as_u64())
                .map(|v| v.to_string())
        });

    let payload = json!({
        "name": name,
        "type": record_type,
        "data": content,
        "ttl": ttl,
    });
    if let Some(record_id) = record_id {
        let url = format!(
            "https://api.vultr.com/v2/domains/{}/records/{}",
            zone, record_id
        );
        let resp = client
            .patch(url)
            .bearer_auth(&auth.api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("vultr update request failed: {}", e))?;
        if !resp.status().is_success() {
            return Err(format!("vultr update returned status {}", resp.status()));
        }
    } else {
        let url = format!("https://api.vultr.com/v2/domains/{}/records", zone);
        let resp = client
            .post(url)
            .bearer_auth(&auth.api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("vultr create request failed: {}", e))?;
        if !resp.status().is_success() {
            return Err(format!("vultr create returned status {}", resp.status()));
        }
    }
    Ok(())
}

async fn vultr_delete_record(
    client: &reqwest::Client,
    auth: &VultrAuth,
    record: ProviderRecordRequest<'_>,
    content_filter: Option<&str>,
) -> Result<bool, String> {
    let name = provider_record_name(record.zone, record.fqdn);
    let record_type = record.kind.as_provider_value();
    let list_url = reqwest::Url::parse_with_params(
        &format!("https://api.vultr.com/v2/domains/{}/records", record.zone),
        &[
            ("name", name.as_str()),
            ("type", record_type),
            ("per_page", "200"),
        ],
    )
    .map_err(|e| format!("vultr records query url build failed: {}", e))?;
    let resp = client
        .get(list_url)
        .bearer_auth(&auth.api_key)
        .send()
        .await
        .map_err(|e| format!("vultr api request failed: {}", e))?;
    let status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("vultr api parse response failed: {}", e))?;
    if !status.is_success() {
        return Err(format!("vultr api returned status {}", status));
    }
    let rows = body
        .get("records")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if rows.is_empty() {
        return Ok(false);
    }
    let wanted = content_filter.map(str::trim).filter(|v| !v.is_empty());
    let pick = if let Some(wanted) = wanted {
        rows.iter().find(|row| {
            row.get("data")
                .and_then(|v| v.as_str())
                .map(|s| s.trim() == wanted)
                .unwrap_or(false)
        })
    } else {
        rows.first()
    };
    let record_id = pick.and_then(|row| row.get("id")).and_then(|v| {
        v.as_str()
            .map(str::to_string)
            .or_else(|| v.as_u64().map(|n| n.to_string()))
    });
    let Some(record_id) = record_id else {
        return Ok(false);
    };
    let url = format!(
        "https://api.vultr.com/v2/domains/{}/records/{}",
        record.zone, record_id
    );
    let del = client
        .delete(url)
        .bearer_auth(&auth.api_key)
        .send()
        .await
        .map_err(|e| format!("vultr delete request failed: {}", e))?;
    if del.status().as_u16() == 404 {
        return Ok(false);
    }
    if !del.status().is_success() {
        return Err(format!("vultr delete returned status {}", del.status()));
    }
    Ok(true)
}

async fn linode_resolve_domain_id(
    client: &reqwest::Client,
    auth: &LinodeAuth,
    zone: &str,
) -> Result<u64, String> {
    let url = reqwest::Url::parse_with_params(
        "https://api.linode.com/v4/domains",
        &[("domain", zone), ("page", "1"), ("page_size", "1")],
    )
    .map_err(|e| format!("linode domain query url build failed: {}", e))?;
    let resp = client
        .get(url)
        .bearer_auth(&auth.api_token)
        .send()
        .await
        .map_err(|e| format!("linode domain query failed: {}", e))?;
    let status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("linode domain response parse failed: {}", e))?;
    if !status.is_success() {
        return Err(format!("linode domain query returned status {}", status));
    }
    body.get("data")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|row| row.get("id"))
        .and_then(|v| v.as_u64())
        .ok_or_else(|| format!("linode domain '{}' not found", zone))
}

async fn linode_upsert_record(
    client: &reqwest::Client,
    auth: &LinodeAuth,
    zone: &str,
    fqdn: &str,
    kind: DnsRecordKind,
    content: &str,
    ttl: i32,
) -> Result<(), String> {
    let domain_id = linode_resolve_domain_id(client, auth, zone).await?;
    let name = provider_record_name(zone, fqdn);
    let record_type = kind.as_provider_value();
    let list_url = reqwest::Url::parse_with_params(
        &format!("https://api.linode.com/v4/domains/{}/records", domain_id),
        &[("page", "1"), ("page_size", "100")],
    )
    .map_err(|e| format!("linode records query url build failed: {}", e))?;
    let list_resp = client
        .get(list_url)
        .bearer_auth(&auth.api_token)
        .send()
        .await
        .map_err(|e| format!("linode records query failed: {}", e))?;
    let status = list_resp.status();
    let body: Value = list_resp
        .json()
        .await
        .map_err(|e| format!("linode records response parse failed: {}", e))?;
    if !status.is_success() {
        return Err(format!("linode records query returned status {}", status));
    }

    let record_id = body
        .get("data")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter().find(|row| {
                let row_name: &str = match row.get("name").and_then(|v| v.as_str()) {
                    Some(value) => value,
                    None => {
                        yh_console_log::yhlog(
                            "warn",
                            "linode dns record row missing 'name', treat as non-match",
                        );
                        ""
                    }
                };
                let row_type: &str = match row.get("type").and_then(|v| v.as_str()) {
                    Some(value) => value,
                    None => {
                        yh_console_log::yhlog(
                            "warn",
                            "linode dns record row missing 'type', treat as non-match",
                        );
                        ""
                    }
                };
                row_name == name && row_type == record_type
            })
        })
        .and_then(|row| row.get("id"))
        .and_then(|v| v.as_u64());

    let payload = json!({
        "name": name,
        "type": record_type,
        "target": content,
        "ttl_sec": ttl,
    });
    if let Some(record_id) = record_id {
        let url = format!(
            "https://api.linode.com/v4/domains/{}/records/{}",
            domain_id, record_id
        );
        let resp = client
            .put(url)
            .bearer_auth(&auth.api_token)
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("linode update request failed: {}", e))?;
        if !resp.status().is_success() {
            return Err(format!("linode update returned status {}", resp.status()));
        }
    } else {
        let url = format!("https://api.linode.com/v4/domains/{}/records", domain_id);
        let resp = client
            .post(url)
            .bearer_auth(&auth.api_token)
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("linode create request failed: {}", e))?;
        if !resp.status().is_success() {
            return Err(format!("linode create returned status {}", resp.status()));
        }
    }
    Ok(())
}

async fn linode_delete_record(
    client: &reqwest::Client,
    auth: &LinodeAuth,
    record: ProviderRecordRequest<'_>,
    content_filter: Option<&str>,
) -> Result<bool, String> {
    let domain_id = linode_resolve_domain_id(client, auth, record.zone).await?;
    let name = provider_record_name(record.zone, record.fqdn);
    let record_type = record.kind.as_provider_value();
    let list_url = reqwest::Url::parse_with_params(
        &format!("https://api.linode.com/v4/domains/{}/records", domain_id),
        &[("page", "1"), ("page_size", "500")],
    )
    .map_err(|e| format!("linode records query url build failed: {}", e))?;
    let resp = client
        .get(list_url)
        .bearer_auth(&auth.api_token)
        .send()
        .await
        .map_err(|e| format!("linode records query failed: {}", e))?;
    let status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("linode records response parse failed: {}", e))?;
    if !status.is_success() {
        return Err(format!("linode records query returned status {}", status));
    }

    let rows = body
        .get("data")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if rows.is_empty() {
        return Ok(false);
    }
    let wanted = content_filter.map(str::trim).filter(|v| !v.is_empty());
    let pick = if let Some(wanted) = wanted {
        rows.iter().find(|row| {
            let row_name = row.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let row_type = row.get("type").and_then(|v| v.as_str()).unwrap_or("");
            let row_target = row.get("target").and_then(|v| v.as_str()).unwrap_or("");
            row_name == name && row_type == record_type && row_target.trim() == wanted
        })
    } else {
        rows.iter().find(|row| {
            let row_name = row.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let row_type = row.get("type").and_then(|v| v.as_str()).unwrap_or("");
            row_name == name && row_type == record_type
        })
    };
    let record_id = pick.and_then(|row| row.get("id")).and_then(|v| v.as_u64());
    let Some(record_id) = record_id else {
        return Ok(false);
    };
    let url = format!(
        "https://api.linode.com/v4/domains/{}/records/{}",
        domain_id, record_id
    );
    let del = client
        .delete(url)
        .bearer_auth(&auth.api_token)
        .send()
        .await
        .map_err(|e| format!("linode delete request failed: {}", e))?;
    if del.status().as_u16() == 404 {
        return Ok(false);
    }
    if !del.status().is_success() {
        return Err(format!("linode delete returned status {}", del.status()));
    }
    Ok(true)
}

async fn gandi_upsert_record(
    client: &reqwest::Client,
    auth: &GandiAuth,
    zone: &str,
    fqdn: &str,
    kind: DnsRecordKind,
    content: &str,
    ttl: i32,
) -> Result<(), String> {
    let rrset_name = gandi_record_name(zone, fqdn);
    let rrset_type = kind.as_provider_value();
    let url = format!(
        "https://api.gandi.net/v5/livedns/domains/{}/records/{}/{}",
        zone, rrset_name, rrset_type
    );
    let payload = json!({
        "rrset_ttl": ttl,
        "rrset_values": [content],
    });
    let auth_header = if let Some(token) = auth.bearer_token.as_ref() {
        format!("Bearer {}", token)
    } else if let Some(api_key) = auth.api_key.as_ref() {
        format!("Apikey {}", api_key)
    } else {
        return Err("gandi auth is empty".to_string());
    };
    let resp = client
        .put(url)
        .header("Authorization", auth_header)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("gandi api request failed: {}", e))?;
    if !resp.status().is_success() {
        return Err(format!("gandi api returned status {}", resp.status()));
    }
    Ok(())
}

async fn gandi_delete_record(
    client: &reqwest::Client,
    auth: &GandiAuth,
    record: ProviderRecordRequest<'_>,
) -> Result<bool, String> {
    let rrset_name = gandi_record_name(record.zone, record.fqdn);
    let rrset_type = record.kind.as_provider_value();
    let url = format!(
        "https://api.gandi.net/v5/livedns/domains/{}/records/{}/{}",
        record.zone, rrset_name, rrset_type
    );
    let auth_header = if let Some(token) = auth.bearer_token.as_ref() {
        format!("Bearer {}", token)
    } else if let Some(api_key) = auth.api_key.as_ref() {
        format!("Apikey {}", api_key)
    } else {
        return Err("gandi auth is empty".to_string());
    };
    let resp = client
        .delete(url)
        .header("Authorization", auth_header)
        .send()
        .await
        .map_err(|e| format!("gandi api request failed: {}", e))?;
    if resp.status().as_u16() == 404 {
        return Ok(false);
    }
    if !resp.status().is_success() {
        return Err(format!("gandi api returned status {}", resp.status()));
    }
    Ok(true)
}

fn aws_datetime() -> String {
    chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string()
}

fn aws_date(datetime: &str) -> String {
    datetime.chars().take(8).collect::<String>()
}

fn aws_sigv4_signing_key(
    secret_access_key: &str,
    date: &str,
    region: &str,
    service: &str,
) -> Result<Vec<u8>, String> {
    let k_date = hmac_sha256(
        format!("AWS4{}", secret_access_key).as_bytes(),
        date.as_bytes(),
    )?;
    let k_region = hmac_sha256(&k_date, region.as_bytes())?;
    let k_service = hmac_sha256(&k_region, service.as_bytes())?;
    hmac_sha256(&k_service, b"aws4_request")
}

fn aws_route53_build_signed_headers(
    payload_hash: &str,
    amz_datetime: &str,
    session_token: Option<&str>,
) -> (String, &'static str) {
    let mut canonical_headers = format!(
        "host:route53.amazonaws.com\nx-amz-content-sha256:{}\nx-amz-date:{}\n",
        payload_hash, amz_datetime
    );
    let signed_headers = if let Some(token) = session_token {
        canonical_headers.push_str(&format!("x-amz-security-token:{}\n", token));
        "host;x-amz-content-sha256;x-amz-date;x-amz-security-token"
    } else {
        "host;x-amz-content-sha256;x-amz-date"
    };
    (canonical_headers, signed_headers)
}

async fn aws_route53_list_hosted_zones(
    client: &reqwest::Client,
    auth: &AwsRoute53Auth,
    zone: Option<&str>,
    max_items: usize,
) -> Result<Vec<AwsHostedZoneCandidate>, String> {
    let method = "GET";
    let service = "route53";
    let region = "us-east-1";
    let host = "route53.amazonaws.com";
    let canonical_uri = "/2013-04-01/hostedzone";
    let payload_hash = to_hex(&Sha256::digest(b""));
    let amz_datetime = aws_datetime();
    let date = aws_date(&amz_datetime);
    let session_token = auth
        .session_token
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());

    let mut query_params = vec![("maxitems".to_string(), max_items.to_string())];
    if let Some(zone) = zone {
        query_params.push(("dnsname".to_string(), ensure_trailing_dot(zone)));
    }
    query_params.sort_by(|left, right| left.0.cmp(&right.0));
    let canonical_query = query_params
        .iter()
        .map(|(key, value)| {
            format!(
                "{}={}",
                percent_encode_aliyun(key),
                percent_encode_aliyun(value)
            )
        })
        .collect::<Vec<_>>()
        .join("&");

    let (canonical_headers, signed_headers) =
        aws_route53_build_signed_headers(&payload_hash, &amz_datetime, session_token);
    let canonical_request = format!(
        "{}\n{}\n{}\n{}\n{}\n{}",
        method, canonical_uri, canonical_query, canonical_headers, signed_headers, payload_hash
    );
    let credential_scope = format!("{}/{}/{}/aws4_request", date, region, service);
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{}\n{}\n{}",
        amz_datetime,
        credential_scope,
        to_hex(&Sha256::digest(canonical_request.as_bytes()))
    );
    let signing_key = aws_sigv4_signing_key(&auth.secret_access_key, &date, region, service)?;
    let signature = to_hex(&hmac_sha256(&signing_key, string_to_sign.as_bytes())?);
    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders={}, Signature={}",
        auth.access_key_id, credential_scope, signed_headers, signature
    );

    let url = format!("https://{}{}?{}", host, canonical_uri, canonical_query);
    let req = client
        .get(url)
        .header("Host", host)
        .header("X-Amz-Date", amz_datetime)
        .header("X-Amz-Content-Sha256", payload_hash)
        .header("Authorization", authorization);
    let req = if let Some(session_token) = session_token {
        req.header("X-Amz-Security-Token", session_token)
    } else {
        req
    };
    let resp = req
        .send()
        .await
        .map_err(|e| format!("aws route53 list hosted zones request failed: {}", e))?;
    let status = resp.status();
    let body = resp
        .text()
        .await
        .map_err(|e| format!("aws route53 list hosted zones body read failed: {}", e))?;
    if !status.is_success() {
        return Err(format!(
            "aws route53 list hosted zones returned status {}: {}",
            status,
            body.chars().take(256).collect::<String>()
        ));
    }
    Ok(aws_extract_hosted_zone_candidates(&body))
}

async fn aws_route53_resolve_hosted_zone_id(
    client: &reqwest::Client,
    auth: &AwsRoute53Auth,
    zone: &str,
) -> Result<String, String> {
    if let Some(hosted_zone_id) = auth
        .hosted_zone_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return Ok(hosted_zone_id
            .trim_start_matches("/hostedzone/")
            .to_string());
    }

    let zones = aws_route53_list_hosted_zones(client, auth, Some(zone), 100).await?;
    let normalized_zone = zone.trim_end_matches('.');
    if let Some(candidate) = zones.iter().find(|candidate| {
        candidate.name.eq_ignore_ascii_case(normalized_zone)
            && candidate.private_zone == auth.private_zone
    }) {
        return Ok(candidate.id.clone());
    }
    if !auth.private_zone
        && let Some(candidate) = zones.iter().find(|candidate| {
            candidate.name.eq_ignore_ascii_case(normalized_zone) && !candidate.private_zone
        })
    {
        return Ok(candidate.id.clone());
    }
    if let Some(candidate) = zones
        .iter()
        .find(|candidate| candidate.name.eq_ignore_ascii_case(normalized_zone))
    {
        return Ok(candidate.id.clone());
    }
    Err(format!("aws route53 hosted zone '{}' not found", zone))
}

async fn aws_route53_get_hosted_zone(
    client: &reqwest::Client,
    auth: &AwsRoute53Auth,
) -> Result<(), String> {
    if auth.hosted_zone_id.is_none() {
        let zones = aws_route53_list_hosted_zones(client, auth, None, 1).await?;
        if zones.is_empty() {
            return Err("no route53 hosted zones found".to_string());
        }
        return Ok(());
    }

    let method = "GET";
    let service = "route53";
    let region = "us-east-1";
    let host = "route53.amazonaws.com";
    let canonical_uri = format!(
        "/2013-04-01/hostedzone/{}",
        auth.hosted_zone_id
            .as_deref()
            .unwrap_or_default()
            .trim()
            .trim_start_matches("/hostedzone/")
    );
    let payload_hash = to_hex(&Sha256::digest(b""));
    let amz_datetime = aws_datetime();
    let date = aws_date(&amz_datetime);

    let session_token = auth
        .session_token
        .as_deref()
        .filter(|v| !v.trim().is_empty());
    let (canonical_headers, signed_headers) =
        aws_route53_build_signed_headers(&payload_hash, &amz_datetime, session_token);

    let canonical_request = format!(
        "{}\n{}\n\n{}\n{}\n{}",
        method, canonical_uri, canonical_headers, signed_headers, payload_hash
    );
    let credential_scope = format!("{}/{}/{}/aws4_request", date, region, service);
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{}\n{}\n{}",
        amz_datetime,
        credential_scope,
        to_hex(&Sha256::digest(canonical_request.as_bytes()))
    );
    let signing_key = aws_sigv4_signing_key(&auth.secret_access_key, &date, region, service)?;
    let signature = to_hex(&hmac_sha256(&signing_key, string_to_sign.as_bytes())?);
    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders={}, Signature={}",
        auth.access_key_id, credential_scope, signed_headers, signature
    );

    let url = format!("https://{}{}", host, canonical_uri);
    let req = client
        .get(url)
        .header("Host", host)
        .header("X-Amz-Date", amz_datetime)
        .header("X-Amz-Content-Sha256", payload_hash)
        .header("Authorization", authorization);
    let req = if let Some(session_token) = session_token {
        req.header("X-Amz-Security-Token", session_token)
    } else {
        req
    };
    let resp = req
        .send()
        .await
        .map_err(|e| format!("aws route53 request failed: {}", e))?;
    if resp.status().as_u16() == 404 {
        return Err("hosted zone not found".to_string());
    }
    if !resp.status().is_success() {
        return Err(format!("aws route53 returned status {}", resp.status()));
    }
    Ok(())
}

fn aws_route53_change_rrset_xml_action(
    action: &str,
    zone: &str,
    fqdn: &str,
    kind: DnsRecordKind,
    content: &str,
    ttl: i32,
) -> String {
    let record_name = if fqdn.ends_with('.') {
        fqdn.to_string()
    } else {
        format!("{}.", fqdn)
    };
    let _zone_fqdn = if zone.ends_with('.') {
        zone.to_string()
    } else {
        format!("{}.", zone)
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
 <ChangeResourceRecordSetsRequest xmlns=\"https://route53.amazonaws.com/doc/2013-04-01/\">\
   <ChangeBatch>\
     <Comment>fileuni dns record change</Comment>\
     <Changes>\
       <Change>\
         <Action>{}</Action>\
         <ResourceRecordSet>\
           <Name>{}</Name>\
           <Type>{}</Type>\
           <TTL>{}</TTL>\
           <ResourceRecords>\
             <ResourceRecord>\
               <Value>{}</Value>\
             </ResourceRecord>\
           </ResourceRecords>\
         </ResourceRecordSet>\
       </Change>\
     </Changes>\
   </ChangeBatch>\
 </ChangeResourceRecordSetsRequest>",
        action,
        record_name,
        kind.as_provider_value(),
        ttl,
        content
    )
}

async fn aws_route53_upsert_record(
    client: &reqwest::Client,
    auth: &AwsRoute53Auth,
    zone: &str,
    fqdn: &str,
    kind: DnsRecordKind,
    content: &str,
    ttl: i32,
) -> Result<(), String> {
    let method = "POST";
    let service = "route53";
    let region = "us-east-1";
    let host = "route53.amazonaws.com";
    let hosted_zone_id = aws_route53_resolve_hosted_zone_id(client, auth, zone).await?;
    let canonical_uri = format!("/2013-04-01/hostedzone/{}/rrset/", hosted_zone_id);
    let payload = aws_route53_change_rrset_xml_action("UPSERT", zone, fqdn, kind, content, ttl);
    let payload_hash = to_hex(&Sha256::digest(payload.as_bytes()));
    let amz_datetime = aws_datetime();
    let date = aws_date(&amz_datetime);

    let session_token = auth
        .session_token
        .as_deref()
        .filter(|v| !v.trim().is_empty());
    let (canonical_headers, signed_headers) =
        aws_route53_build_signed_headers(&payload_hash, &amz_datetime, session_token);
    let canonical_request = format!(
        "{}\n{}\n\n{}\n{}\n{}",
        method, canonical_uri, canonical_headers, signed_headers, payload_hash
    );
    let credential_scope = format!("{}/{}/{}/aws4_request", date, region, service);
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{}\n{}\n{}",
        amz_datetime,
        credential_scope,
        to_hex(&Sha256::digest(canonical_request.as_bytes()))
    );
    let signing_key = aws_sigv4_signing_key(&auth.secret_access_key, &date, region, service)?;
    let signature = to_hex(&hmac_sha256(&signing_key, string_to_sign.as_bytes())?);
    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders={}, Signature={}",
        auth.access_key_id, credential_scope, signed_headers, signature
    );

    let url = format!("https://{}{}", host, canonical_uri);
    let req = client
        .post(url)
        .header("Host", host)
        .header("X-Amz-Date", amz_datetime)
        .header("X-Amz-Content-Sha256", payload_hash)
        .header("Authorization", authorization)
        .header("Content-Type", "application/xml");
    let req = if let Some(session_token) = session_token {
        req.header("X-Amz-Security-Token", session_token)
    } else {
        req
    };
    let resp = req
        .body(payload)
        .send()
        .await
        .map_err(|e| format!("aws route53 request failed: {}", e))?;
    let status = resp.status();
    if !status.is_success() {
        let body = match resp.text().await {
            Ok(v) => v,
            Err(e) => format!("failed to read response body: {}", e),
        };
        return Err(format!(
            "aws route53 returned status {}: {}",
            status,
            body.chars().take(256).collect::<String>()
        ));
    }
    Ok(())
}

async fn aws_route53_delete_record(
    client: &reqwest::Client,
    auth: &AwsRoute53Auth,
    record: ProviderRecordRequest<'_>,
    content_filter: Option<&str>,
) -> Result<bool, String> {
    let wanted = content_filter
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| "aws route53 delete requires exact content".to_string())?;
    if record.ttl <= 0 {
        return Err("aws route53 delete requires ttl".to_string());
    }

    let method = "POST";
    let service = "route53";
    let region = "us-east-1";
    let host = "route53.amazonaws.com";
    let hosted_zone_id = aws_route53_resolve_hosted_zone_id(client, auth, record.zone).await?;
    let canonical_uri = format!("/2013-04-01/hostedzone/{}/rrset/", hosted_zone_id);
    let payload = aws_route53_change_rrset_xml_action(
        "DELETE",
        record.zone,
        record.fqdn,
        record.kind,
        wanted,
        record.ttl,
    );
    let payload_hash = to_hex(&Sha256::digest(payload.as_bytes()));
    let amz_datetime = aws_datetime();
    let date = aws_date(&amz_datetime);

    let session_token = auth
        .session_token
        .as_deref()
        .filter(|v| !v.trim().is_empty());
    let (canonical_headers, signed_headers) =
        aws_route53_build_signed_headers(&payload_hash, &amz_datetime, session_token);
    let canonical_request = format!(
        "{}\n{}\n\n{}\n{}\n{}",
        method, canonical_uri, canonical_headers, signed_headers, payload_hash
    );
    let credential_scope = format!("{}/{}/{}/aws4_request", date, region, service);
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{}\n{}\n{}",
        amz_datetime,
        credential_scope,
        to_hex(&Sha256::digest(canonical_request.as_bytes()))
    );
    let signing_key = aws_sigv4_signing_key(&auth.secret_access_key, &date, region, service)?;
    let signature = to_hex(&hmac_sha256(&signing_key, string_to_sign.as_bytes())?);
    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders={}, Signature={}",
        auth.access_key_id, credential_scope, signed_headers, signature
    );

    let url = format!("https://{}{}", host, canonical_uri);
    let req = client
        .post(url)
        .header("Host", host)
        .header("X-Amz-Date", amz_datetime)
        .header("X-Amz-Content-Sha256", payload_hash)
        .header("Authorization", authorization)
        .header("Content-Type", "application/xml");
    let req = if let Some(session_token) = session_token {
        req.header("X-Amz-Security-Token", session_token)
    } else {
        req
    };
    let resp = req
        .body(payload)
        .send()
        .await
        .map_err(|e| format!("aws route53 request failed: {}", e))?;
    let status = resp.status();
    if status.as_u16() == 404 {
        return Ok(false);
    }
    if !status.is_success() {
        let body = match resp.text().await {
            Ok(v) => v,
            Err(e) => format!("failed to read response body: {}", e),
        };

        if body.contains("InvalidChangeBatch") {
            return Ok(false);
        }
        return Err(format!(
            "aws route53 returned status {}: {}",
            status,
            body.chars().take(256).collect::<String>()
        ));
    }
    Ok(true)
}

fn huaweicloud_access_key_pair(auth: &HuaweiCloudAuth) -> Option<(&str, &str)> {
    let access_key_id = auth.access_key_id.as_deref().map(str::trim)?;
    let secret_access_key = auth.secret_access_key.as_deref().map(str::trim)?;
    if access_key_id.is_empty() || secret_access_key.is_empty() {
        return None;
    }
    Some((access_key_id, secret_access_key))
}

fn huaweicloud_should_escape(byte: u8) -> bool {
    !matches!(byte, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'~' | b'.')
}

fn huaweicloud_escape(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    for byte in value.bytes() {
        if huaweicloud_should_escape(byte) {
            output.push('%');
            output.push(char::from(b"0123456789ABCDEF"[(byte >> 4) as usize]));
            output.push(char::from(b"0123456789ABCDEF"[(byte & 0x0F) as usize]));
        } else {
            output.push(byte as char);
        }
    }
    output
}

fn huaweicloud_canonical_uri(path: &str) -> String {
    let mut encoded = path
        .split('/')
        .map(huaweicloud_escape)
        .collect::<Vec<_>>()
        .join("/");
    if encoded.is_empty() || !encoded.ends_with('/') {
        encoded.push('/');
    }
    encoded
}

fn huaweicloud_canonical_query(url: &reqwest::Url) -> String {
    let mut pairs = url
        .query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect::<Vec<_>>();
    pairs.sort_by(|left, right| left.0.cmp(&right.0).then(left.1.cmp(&right.1)));
    pairs
        .into_iter()
        .map(|(key, value)| {
            format!(
                "{}={}",
                huaweicloud_escape(&key),
                huaweicloud_escape(&value)
            )
        })
        .collect::<Vec<_>>()
        .join("&")
}

async fn huaweicloud_send_request(
    client: &reqwest::Client,
    auth: &HuaweiCloudAuth,
    token: Option<&str>,
    method: reqwest::Method,
    mut url: reqwest::Url,
    body: Option<&Value>,
) -> Result<reqwest::Response, String> {
    let canonical_query = huaweicloud_canonical_query(&url);
    url.set_query((!canonical_query.is_empty()).then_some(canonical_query.as_str()));

    let content_type = "application/json;charset=utf8";
    let payload_raw = body.map(Value::to_string).unwrap_or_default();
    let payload_hash = to_hex(&Sha256::digest(payload_raw.as_bytes()));
    let host = url
        .host_str()
        .ok_or_else(|| format!("huaweicloud request url missing host: {}", url))?
        .to_string();
    let mut request = client
        .request(method.clone(), url.clone())
        .header("Content-Type", content_type);
    if !payload_raw.is_empty() {
        request = request.body(payload_raw.clone());
    }

    if let Some(token) = token {
        return request
            .header("X-Auth-Token", token)
            .send()
            .await
            .map_err(|e| format!("huaweicloud request failed: {}", e));
    }

    let (access_key_id, secret_access_key) =
        huaweicloud_access_key_pair(auth).ok_or_else(|| {
            "huaweicloud request missing token and access key credentials".to_string()
        })?;
    let x_sdk_date = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    let signed_headers = "content-type;host;x-sdk-date";
    let canonical_headers = format!(
        "content-type:{}\nhost:{}\nx-sdk-date:{}\n",
        content_type, host, x_sdk_date
    );
    let canonical_request = format!(
        "{}\n{}\n{}\n{}\n{}\n{}",
        method.as_str(),
        huaweicloud_canonical_uri(url.path()),
        canonical_query,
        canonical_headers,
        signed_headers,
        payload_hash
    );
    let string_to_sign = format!(
        "SDK-HMAC-SHA256\n{}\n{}",
        x_sdk_date,
        to_hex(&Sha256::digest(canonical_request.as_bytes()))
    );
    let signature = to_hex(&hmac_sha256(
        secret_access_key.as_bytes(),
        string_to_sign.as_bytes(),
    )?);
    let authorization = format!(
        "SDK-HMAC-SHA256 Access={}, SignedHeaders={}, Signature={}",
        access_key_id, signed_headers, signature
    );

    request
        .header("Host", host)
        .header("X-Sdk-Date", x_sdk_date)
        .header("Authorization", authorization)
        .send()
        .await
        .map_err(|e| format!("huaweicloud request failed: {}", e))
}

async fn huaweicloud_upsert_record(
    client: &reqwest::Client,
    auth: &HuaweiCloudAuth,
    zone: &str,
    fqdn: &str,
    kind: DnsRecordKind,
    content: &str,
    ttl: i32,
) -> Result<(), String> {
    let token = if huaweicloud_access_key_pair(auth).is_some() {
        None
    } else {
        Some(huaweicloud_fetch_token(client, auth).await?)
    };
    let zone_id = if let Some(zone_id) = auth.zone_id.as_ref() {
        zone_id.to_string()
    } else {
        let zones_url = reqwest::Url::parse_with_params(
            &format!("{}/v2/zones", auth.dns_endpoint.trim_end_matches('/')),
            &[("name", zone)],
        )
        .map_err(|e| format!("huaweicloud zone query url build failed: {}", e))?;
        let zones_resp = huaweicloud_send_request(
            client,
            auth,
            token.as_deref(),
            reqwest::Method::GET,
            zones_url,
            None,
        )
        .await?;
        let status = zones_resp.status();
        let body: Value = zones_resp
            .json()
            .await
            .map_err(|e| format!("huaweicloud zone query parse response failed: {}", e))?;
        if !status.is_success() {
            return Err(format!("huaweicloud zone query returned status {}", status));
        }
        body.get("zones")
            .and_then(|v| v.as_array())
            .and_then(|arr| {
                arr.iter()
                    .find(|item| match item.get("name").and_then(|v| v.as_str()) {
                        Some(n) => n.trim_end_matches('.').eq_ignore_ascii_case(zone),
                        None => false,
                    })
            })
            .and_then(|v| v.get("id"))
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| format!("huaweicloud zone '{}' not found", zone))?
    };
    let record_name = if fqdn.ends_with('.') {
        fqdn.to_string()
    } else {
        format!("{}.", fqdn)
    };
    let record_type = kind.as_provider_value();
    let base = format!(
        "{}/v2/zones/{}/recordsets",
        auth.dns_endpoint.trim_end_matches('/'),
        zone_id
    );
    let list_url = reqwest::Url::parse_with_params(
        &base,
        &[
            ("name", record_name.as_str()),
            ("type", record_type),
            ("limit", "1"),
        ],
    )
    .map_err(|e| format!("huaweicloud records query url build failed: {}", e))?;
    let list_resp = huaweicloud_send_request(
        client,
        auth,
        token.as_deref(),
        reqwest::Method::GET,
        list_url,
        None,
    )
    .await?;
    let status = list_resp.status();
    let body: Value = list_resp
        .json()
        .await
        .map_err(|e| format!("huaweicloud api parse response failed: {}", e))?;
    if !status.is_success() {
        return Err(format!("huaweicloud api returned status {}", status));
    }
    let recordset_id = body
        .get("recordsets")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|row| row.get("id"))
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let payload = json!({
        "name": record_name,
        "type": record_type,
        "ttl": ttl,
        "records": [content],
    });
    if let Some(recordset_id) = recordset_id {
        let update_url = format!("{}/{}", base, recordset_id);
        let update_url = reqwest::Url::parse(&update_url)
            .map_err(|e| format!("huaweicloud update url parse failed: {}", e))?;
        let resp = huaweicloud_send_request(
            client,
            auth,
            token.as_deref(),
            reqwest::Method::PUT,
            update_url,
            Some(&payload),
        )
        .await?;
        if !resp.status().is_success() {
            return Err(format!(
                "huaweicloud update returned status {}",
                resp.status()
            ));
        }
    } else {
        let create_url = reqwest::Url::parse(&base)
            .map_err(|e| format!("huaweicloud create url parse failed: {}", e))?;
        let resp = huaweicloud_send_request(
            client,
            auth,
            token.as_deref(),
            reqwest::Method::POST,
            create_url,
            Some(&payload),
        )
        .await?;
        if !resp.status().is_success() {
            return Err(format!(
                "huaweicloud create returned status {}",
                resp.status()
            ));
        }
    }
    Ok(())
}

async fn huaweicloud_fetch_token(
    client: &reqwest::Client,
    auth: &HuaweiCloudAuth,
) -> Result<String, String> {
    if let Some(token) = auth
        .token
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        return Ok(token.to_string());
    }
    if huaweicloud_access_key_pair(auth).is_some() {
        return Err(
            "huaweicloud access key mode signs requests directly and does not use X-Auth-Token"
                .to_string(),
        );
    }
    if !huaweicloud_password_mode_enabled(auth) {
        return Err(
            "huaweicloud requires token, access_key_id + secret_access_key, or username + password + domain_name".to_string(),
        );
    }
    let username = auth
        .username
        .as_ref()
        .ok_or_else(|| "huaweicloud username is required when token is absent".to_string())?;
    let password = auth
        .password
        .as_ref()
        .ok_or_else(|| "huaweicloud password is required when token is absent".to_string())?;
    let domain_name = auth
        .domain_name
        .as_ref()
        .ok_or_else(|| "huaweicloud domain_name is required when token is absent".to_string())?;
    let iam_url = format!("{}/v3/auth/tokens", auth.iam_endpoint.trim_end_matches('/'));
    let body = json!({
        "auth": {
            "identity": {
                "methods": ["password"],
                "password": {
                    "user": {
                        "name": username,
                        "password": password,
                        "domain": {"name": domain_name}
                    }
                }
            },
            "scope": {"project": {"name": "ap-southeast-1"}}
        }
    });
    let resp = client
        .post(iam_url)
        .header("Content-Type", "application/json;charset=utf8")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("huaweicloud iam token request failed: {}", e))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("huaweicloud iam token returned status {}", status));
    }
    let headers = resp.headers();
    headers
        .get("X-Subject-Token")
        .or_else(|| headers.get("x-subject-token"))
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        .ok_or_else(|| "huaweicloud iam response missing X-Subject-Token".to_string())
}

async fn huaweicloud_delete_record(
    client: &reqwest::Client,
    auth: &HuaweiCloudAuth,
    record: ProviderRecordRequest<'_>,
    content_filter: Option<&str>,
) -> Result<bool, String> {
    let token = if huaweicloud_access_key_pair(auth).is_some() {
        None
    } else {
        Some(huaweicloud_fetch_token(client, auth).await?)
    };

    let zone_id = if let Some(zone_id) = auth.zone_id.as_ref() {
        zone_id.to_string()
    } else {
        let zones_url = reqwest::Url::parse_with_params(
            &format!("{}/v2/zones", auth.dns_endpoint.trim_end_matches('/')),
            &[("name", record.zone)],
        )
        .map_err(|e| format!("huaweicloud zone query url build failed: {}", e))?;
        let zones_resp = huaweicloud_send_request(
            client,
            auth,
            token.as_deref(),
            reqwest::Method::GET,
            zones_url,
            None,
        )
        .await?;
        let status = zones_resp.status();
        let body: Value = zones_resp
            .json()
            .await
            .map_err(|e| format!("huaweicloud zone query parse response failed: {}", e))?;
        if !status.is_success() {
            return Err(format!("huaweicloud zone query returned status {}", status));
        }
        body.get("zones")
            .and_then(|v| v.as_array())
            .and_then(|arr| {
                arr.iter()
                    .find(|item| match item.get("name").and_then(|v| v.as_str()) {
                        Some(n) => n.trim_end_matches('.').eq_ignore_ascii_case(record.zone),
                        None => false,
                    })
            })
            .and_then(|v| v.get("id"))
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| format!("huaweicloud zone '{}' not found", record.zone))?
    };

    let record_name = if record.fqdn.ends_with('.') {
        record.fqdn.to_string()
    } else {
        format!("{}.", record.fqdn)
    };
    let record_type = record.kind.as_provider_value();
    let base = format!(
        "{}/v2/zones/{}/recordsets",
        auth.dns_endpoint.trim_end_matches('/'),
        zone_id
    );
    let list_url = reqwest::Url::parse_with_params(
        &base,
        &[
            ("name", record_name.as_str()),
            ("type", record_type),
            ("limit", "100"),
        ],
    )
    .map_err(|e| format!("huaweicloud records query url build failed: {}", e))?;
    let list_resp = huaweicloud_send_request(
        client,
        auth,
        token.as_deref(),
        reqwest::Method::GET,
        list_url,
        None,
    )
    .await?;
    let status = list_resp.status();
    let body: Value = list_resp
        .json()
        .await
        .map_err(|e| format!("huaweicloud api parse response failed: {}", e))?;
    if !status.is_success() {
        return Err(format!("huaweicloud api returned status {}", status));
    }

    let rows = body
        .get("recordsets")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if rows.is_empty() {
        return Ok(false);
    }
    let wanted = content_filter.map(str::trim).filter(|v| !v.is_empty());
    let pick = if let Some(wanted) = wanted {
        rows.iter().find(|row| {
            row.get("records")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .any(|item| item.as_str().map(|s| s.trim() == wanted).unwrap_or(false))
                })
                .unwrap_or(false)
        })
    } else {
        rows.first()
    };
    let recordset_id = pick
        .and_then(|row| row.get("id"))
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let Some(recordset_id) = recordset_id else {
        return Ok(false);
    };

    let delete_url = format!("{}/{}", base, recordset_id);
    let delete_url = reqwest::Url::parse(&delete_url)
        .map_err(|e| format!("huaweicloud delete url parse failed: {}", e))?;
    let resp = huaweicloud_send_request(
        client,
        auth,
        token.as_deref(),
        reqwest::Method::DELETE,
        delete_url,
        None,
    )
    .await?;
    if resp.status().as_u16() == 404 {
        return Ok(false);
    }
    if !resp.status().is_success() {
        return Err(format!(
            "huaweicloud delete returned status {}",
            resp.status()
        ));
    }
    Ok(true)
}

fn percent_encode_volcengine(input: &str) -> String {
    input
        .bytes()
        .flat_map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                vec![b as char]
            }
            _ => format!("%{:02X}", b).chars().collect(),
        })
        .collect()
}

fn volcengine_datetime() -> String {
    chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string()
}

fn volcengine_date(x_date: &str) -> String {
    x_date.chars().take(8).collect::<String>()
}

fn build_sorted_query_string(params: &[(String, String)]) -> String {
    let mut refs: Vec<(&str, &str)> = params
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    refs.sort_unstable_by_key(|(ka, _)| *ka);
    refs.iter()
        .map(|(k, v)| {
            format!(
                "{}={}",
                percent_encode_volcengine(k),
                percent_encode_volcengine(v)
            )
        })
        .collect::<Vec<_>>()
        .join("&")
}

async fn volcengine_api_json(
    client: &reqwest::Client,
    auth: &VolcengineAuth,
    method: &str,
    action: &str,
    mut query: Vec<(String, String)>,
    body: Option<Value>,
) -> Result<Value, String> {
    let host = "open.volcengineapi.com";
    let service = "DNS";
    let region = "cn-north-1";
    let version = "2018-08-01";
    query.push(("Action".to_string(), action.to_string()));
    query.push(("Version".to_string(), version.to_string()));
    let raw_query = build_sorted_query_string(&query);

    let payload_raw = match body {
        Some(v) => v,
        None => json!({}),
    }
    .to_string();
    let x_content_sha256 = to_hex(&Sha256::digest(payload_raw.as_bytes()));
    let x_date = volcengine_datetime();
    let short_date = volcengine_date(&x_date);
    let content_type = "application/json";
    let signed_headers = "content-type;host;x-content-sha256;x-date";
    let canonical_request = format!(
        "{}\n/\n{}\ncontent-type:{}\nhost:{}\nx-content-sha256:{}\nx-date:{}\n\n{}\n{}",
        method.to_ascii_uppercase(),
        raw_query,
        content_type,
        host,
        x_content_sha256,
        x_date,
        signed_headers,
        x_content_sha256
    );
    let credential_scope = format!("{}/{}/{}/request", short_date, region, service);
    let string_to_sign = format!(
        "HMAC-SHA256\n{}\n{}\n{}",
        x_date,
        credential_scope,
        to_hex(&Sha256::digest(canonical_request.as_bytes()))
    );
    let k_date = hmac_sha256(auth.secret_access_key.as_bytes(), short_date.as_bytes())?;
    let k_region = hmac_sha256(&k_date, region.as_bytes())?;
    let k_service = hmac_sha256(&k_region, service.as_bytes())?;
    let k_signing = hmac_sha256(&k_service, b"request")?;
    let signature = to_hex(&hmac_sha256(&k_signing, string_to_sign.as_bytes())?);
    let authorization = format!(
        "HMAC-SHA256 Credential={}/{}, SignedHeaders={}, Signature={}",
        auth.access_key_id, credential_scope, signed_headers, signature
    );

    let url = format!("https://{}/?{}", host, raw_query);
    let req = if method.eq_ignore_ascii_case("GET") {
        client.get(url)
    } else {
        client.post(url).body(payload_raw)
    };
    let resp = req
        .header("Host", host)
        .header("Content-Type", content_type)
        .header("X-Date", x_date)
        .header("X-Content-Sha256", x_content_sha256)
        .header("Authorization", authorization)
        .send()
        .await
        .map_err(|e| format!("volcengine api request failed: {}", e))?;
    let status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("volcengine api parse response failed: {}", e))?;
    if !status.is_success() {
        return Err(format!("volcengine api returned status {}", status));
    }
    if body
        .get("ResponseMetadata")
        .and_then(|v| v.get("Error"))
        .and_then(|v| v.get("Code"))
        .and_then(|v| v.as_str())
        .is_some()
    {
        let code = body
            .get("ResponseMetadata")
            .and_then(|v| v.get("Error"))
            .and_then(|v| v.get("Code"))
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown");
        let msg = body
            .get("ResponseMetadata")
            .and_then(|v| v.get("Error"))
            .and_then(|v| v.get("Message"))
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        return Err(format!("volcengine api error {}: {}", code, msg));
    }
    Ok(body)
}

async fn volcengine_resolve_zid(
    client: &reqwest::Client,
    auth: &VolcengineAuth,
    zone: &str,
) -> Result<i64, String> {
    let body = volcengine_api_json(
        client,
        auth,
        "GET",
        "ListZones",
        vec![("Key".to_string(), zone.to_string())],
        None,
    )
    .await?;
    let zones = body
        .get("Result")
        .and_then(|v| v.get("Zones"))
        .and_then(|v| v.as_array())
        .ok_or_else(|| "volcengine list zones missing Result.Zones".to_string())?;
    let found = zones
        .iter()
        .find(|item| match item.get("ZoneName").and_then(|v| v.as_str()) {
            Some(v) => v == zone,
            None => false,
        });
    found
        .and_then(|v| v.get("ZID"))
        .and_then(|v| v.as_i64())
        .ok_or_else(|| format!("volcengine zone '{}' not found", zone))
}

async fn volcengine_upsert_record(
    client: &reqwest::Client,
    auth: &VolcengineAuth,
    zone: &str,
    fqdn: &str,
    kind: DnsRecordKind,
    content: &str,
    ttl: i32,
) -> Result<(), String> {
    let zid = volcengine_resolve_zid(client, auth, zone).await?;
    let host = provider_record_name(zone, fqdn);
    let host = if host.is_empty() {
        "@".to_string()
    } else {
        host
    };
    let record_type = kind.as_provider_value();
    let list = volcengine_api_json(
        client,
        auth,
        "GET",
        "ListRecords",
        vec![
            ("ZID".to_string(), zid.to_string()),
            ("Type".to_string(), record_type.to_string()),
            ("Host".to_string(), host.to_string()),
            ("SearchMode".to_string(), "exact".to_string()),
            ("PageNumber".to_string(), "1".to_string()),
            ("PageSize".to_string(), "500".to_string()),
        ],
        None,
    )
    .await?;
    let record_id = list
        .get("Result")
        .and_then(|v| v.get("Records"))
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter().find(|item| {
                let item_type: &str = match item.get("Type").and_then(|v| v.as_str()) {
                    Some(value) => value,
                    None => {
                        yh_console_log::yhlog(
                            "warn",
                            "volcengine dns record item missing 'Type', treat as non-match",
                        );
                        ""
                    }
                };
                let item_host: &str = match item.get("Host").and_then(|v| v.as_str()) {
                    Some(value) => value,
                    None => {
                        yh_console_log::yhlog(
                            "warn",
                            "volcengine dns record item missing 'Host', treat as non-match",
                        );
                        ""
                    }
                };
                item_type == record_type && item_host == host
            })
        })
        .and_then(|item| item.get("RecordID"))
        .and_then(|v| v.as_str())
        .map(str::to_string);

    if let Some(record_id) = record_id {
        let payload = json!({
            "ZID": zid,
            "RecordID": record_id,
            "Host": host,
            "Type": record_type,
            "Value": content,
            "TTL": ttl,
            "Line": "default",
        });
        let _ = volcengine_api_json(client, auth, "POST", "UpdateRecord", vec![], Some(payload))
            .await?;
    } else {
        let payload = json!({
            "ZID": zid,
            "Host": host,
            "Type": record_type,
            "Value": content,
            "TTL": ttl,
            "Line": "default",
        });
        let _ = volcengine_api_json(client, auth, "POST", "CreateRecord", vec![], Some(payload))
            .await?;
    }
    Ok(())
}

async fn volcengine_delete_record(
    client: &reqwest::Client,
    auth: &VolcengineAuth,
    record: ProviderRecordRequest<'_>,
    content_filter: Option<&str>,
) -> Result<bool, String> {
    let zid = volcengine_resolve_zid(client, auth, record.zone).await?;
    let host = provider_record_name(record.zone, record.fqdn);
    let host = if host.is_empty() {
        "@".to_string()
    } else {
        host
    };
    let record_type = record.kind.as_provider_value();
    let list = volcengine_api_json(
        client,
        auth,
        "GET",
        "ListRecords",
        vec![
            ("ZID".to_string(), zid.to_string()),
            ("Type".to_string(), record_type.to_string()),
            ("Host".to_string(), host.to_string()),
            ("SearchMode".to_string(), "exact".to_string()),
            ("PageNumber".to_string(), "1".to_string()),
            ("PageSize".to_string(), "500".to_string()),
        ],
        None,
    )
    .await?;
    let rows = list
        .get("Result")
        .and_then(|v| v.get("Records"))
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if rows.is_empty() {
        return Ok(false);
    }

    let wanted = content_filter.map(str::trim).filter(|v| !v.is_empty());
    let pick = if let Some(wanted) = wanted {
        rows.iter().find(|item| {
            item.get("Value")
                .and_then(|v| v.as_str())
                .map(|s| s.trim() == wanted)
                .unwrap_or(false)
        })
    } else {
        rows.first()
    };
    let record_id = pick
        .and_then(|item| item.get("RecordID"))
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let Some(record_id) = record_id else {
        return Ok(false);
    };

    let payload = json!({
        "ZID": zid,
        "RecordID": record_id,
    });
    let _ =
        volcengine_api_json(client, auth, "POST", "DeleteRecord", vec![], Some(payload)).await?;
    Ok(true)
}

fn resolve_duckdns_domain(
    auth: &DuckDnsAuth,
    request: &DdnsUpdateRequest,
) -> Result<String, String> {
    if let Some(domain) = auth.domain.as_ref() {
        let trimmed = domain.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.to_string());
        }
    }
    let fqdn = request.fqdn.trim().to_ascii_lowercase();
    if let Some(prefix) = fqdn.strip_suffix(".duckdns.org") {
        let value = prefix.trim_matches('.').to_string();
        if !value.is_empty() {
            return Ok(value);
        }
    }
    Err("duckdns domain is missing; set credential/config field 'domain' or use fqdn under duckdns.org".to_string())
}

async fn duckdns_upsert_record(
    client: &reqwest::Client,
    auth: &DuckDnsAuth,
    request: &DdnsUpdateRequest<'_>,
) -> Result<(), String> {
    let domain = resolve_duckdns_domain(auth, request)?;
    let mut url = reqwest::Url::parse("https://www.duckdns.org/update")
        .map_err(|e| format!("duckdns url parse failed: {}", e))?;
    {
        let mut query = url.query_pairs_mut();
        query.append_pair("domains", &domain);
        query.append_pair("token", &auth.token);
        if let Some(ipv4) = request.ipv4.as_ref() {
            query.append_pair("ip", ipv4);
        }
        if let Some(ipv6) = request.ipv6.as_ref() {
            query.append_pair("ipv6", ipv6);
        }
    }

    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("duckdns request failed: {}", e))?;
    let status = resp.status();
    let body = match resp.text().await {
        Ok(v) => v,
        Err(e) => format!("failed to read response body: {}", e),
    };
    if !status.is_success() {
        return Err(format!("duckdns returned status {}", status));
    }
    if !body.trim().eq_ignore_ascii_case("OK") {
        return Err(format!(
            "duckdns update failed: {}",
            body.chars().take(256).collect::<String>()
        ));
    }

    Ok(())
}

fn ensure_trailing_dot(value: &str) -> String {
    if value.ends_with('.') {
        value.to_string()
    } else {
        format!("{}.", value)
    }
}

async fn googlecloud_upsert_record(
    client: &reqwest::Client,
    auth: &GoogleCloudAuth,
    fqdn: &str,
    kind: DnsRecordKind,
    content: &str,
    ttl: i32,
) -> Result<(), String> {
    let name = ensure_trailing_dot(fqdn);
    let record_type = kind.as_provider_value();
    let rrsets_url = reqwest::Url::parse_with_params(
        &format!(
            "https://dns.googleapis.com/dns/v1/projects/{}/managedZones/{}/rrsets",
            auth.project_id, auth.managed_zone
        ),
        &[
            ("name", name.as_str()),
            ("type", record_type),
            ("maxResults", "1"),
        ],
    )
    .map_err(|e| format!("googlecloud rrsets query url build failed: {}", e))?;
    let list_resp = client
        .get(rrsets_url)
        .bearer_auth(&auth.access_token)
        .send()
        .await
        .map_err(|e| format!("googlecloud rrsets query failed: {}", e))?;
    let status = list_resp.status();
    let body: Value = list_resp
        .json()
        .await
        .map_err(|e| format!("googlecloud rrsets response parse failed: {}", e))?;
    if !status.is_success() {
        return Err(format!(
            "googlecloud rrsets query returned status {}",
            status
        ));
    }

    let existing = body
        .get("rrsets")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .cloned();
    let additions = json!([
        {
            "name": name,
            "type": record_type,
            "ttl": ttl,
            "rrdatas": [content],
        }
    ]);
    let mut payload = json!({
        "additions": additions,
    });

    if let Some(existing) = existing {
        let same_rrdata = match existing.get("rrdatas").and_then(|v| v.as_array()) {
            Some(arr) => {
                arr.len() == 1 && arr.first().and_then(|item| item.as_str()) == Some(content)
            }
            None => false,
        };
        let same_ttl = match existing.get("ttl").and_then(|v| v.as_i64()) {
            Some(v) => v == i64::from(ttl),
            None => false,
        };
        let same = same_rrdata && same_ttl;
        if same {
            return Ok(());
        }
        if let Some(payload_obj) = payload.as_object_mut() {
            payload_obj.insert("deletions".to_string(), json!([existing]));
        } else {
            return Err("googlecloud payload shape is invalid".to_string());
        }
    }

    let changes_url = format!(
        "https://dns.googleapis.com/dns/v1/projects/{}/managedZones/{}/changes",
        auth.project_id, auth.managed_zone
    );
    let resp = client
        .post(changes_url)
        .bearer_auth(&auth.access_token)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("googlecloud changes request failed: {}", e))?;
    let status = resp.status();
    if !status.is_success() {
        let body = match resp.text().await {
            Ok(v) => v,
            Err(e) => format!("failed to read response body: {}", e),
        };
        return Err(format!(
            "googlecloud changes returned status {}: {}",
            status,
            body.chars().take(256).collect::<String>()
        ));
    }
    Ok(())
}

async fn googlecloud_delete_record(
    client: &reqwest::Client,
    auth: &GoogleCloudAuth,
    record: ProviderRecordRequest<'_>,
    content_filter: Option<&str>,
) -> Result<bool, String> {
    let name = ensure_trailing_dot(record.fqdn);
    let record_type = record.kind.as_provider_value();
    let rrsets_url = reqwest::Url::parse_with_params(
        &format!(
            "https://dns.googleapis.com/dns/v1/projects/{}/managedZones/{}/rrsets",
            auth.project_id, auth.managed_zone
        ),
        &[
            ("name", name.as_str()),
            ("type", record_type),
            ("maxResults", "100"),
        ],
    )
    .map_err(|e| format!("googlecloud rrsets query url build failed: {}", e))?;
    let list_resp = client
        .get(rrsets_url)
        .bearer_auth(&auth.access_token)
        .send()
        .await
        .map_err(|e| format!("googlecloud rrsets query failed: {}", e))?;
    let status = list_resp.status();
    let body: Value = list_resp
        .json()
        .await
        .map_err(|e| format!("googlecloud rrsets response parse failed: {}", e))?;
    if !status.is_success() {
        return Err(format!(
            "googlecloud rrsets query returned status {}",
            status
        ));
    }
    let existing = body
        .get("rrsets")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .cloned();
    let Some(existing) = existing else {
        return Ok(false);
    };

    if let Some(wanted) = content_filter.map(str::trim).filter(|v| !v.is_empty()) {
        let matches = existing
            .get("rrdatas")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .any(|item| item.as_str().map(|s| s.trim() == wanted).unwrap_or(false))
            })
            .unwrap_or(false);
        if !matches {
            return Ok(false);
        }
    }

    let payload = json!({
        "deletions": [existing],
    });
    let changes_url = format!(
        "https://dns.googleapis.com/dns/v1/projects/{}/managedZones/{}/changes",
        auth.project_id, auth.managed_zone
    );
    let resp = client
        .post(changes_url)
        .bearer_auth(&auth.access_token)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("googlecloud changes request failed: {}", e))?;
    let status = resp.status();
    if !status.is_success() {
        let body = match resp.text().await {
            Ok(v) => v,
            Err(e) => format!("failed to read response body: {}", e),
        };
        return Err(format!(
            "googlecloud changes returned status {}: {}",
            status,
            body.chars().take(256).collect::<String>()
        ));
    }
    Ok(true)
}

async fn azure_fetch_access_token(auth: &AzureAuth) -> Result<String, String> {
    if let Some(token) = auth.access_token.as_ref() {
        let trimmed = token.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.trim_start_matches("Bearer ").to_string());
        }
    }

    let tenant_id = auth
        .tenant_id
        .as_ref()
        .ok_or_else(|| "azure tenant_id is required when access_token is absent".to_string())?;
    let client_id = auth
        .client_id
        .as_ref()
        .ok_or_else(|| "azure client_id is required when access_token is absent".to_string())?;

    let client = build_http_client(resolve_request_timeout_sec().await?).await?;
    if matches!(auth.auth_method.as_deref(), Some("oidc"))
        || auth.oidc_token.is_some()
        || auth.oidc_token_file_path.is_some()
        || auth.oidc_request_url.is_some()
    {
        let oidc_token = azure_resolve_oidc_token(auth, &client).await?;
        let token_url = format!(
            "https://login.microsoftonline.com/{}/oauth2/v2.0/token",
            tenant_id
        );
        let form = [
            ("scope", "https://management.azure.com/.default"),
            ("client_id", client_id.as_str()),
            ("grant_type", "client_credentials"),
            (
                "client_assertion_type",
                "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
            ),
            ("client_assertion", oidc_token.as_str()),
        ];
        let resp = client
            .post(token_url)
            .form(&form)
            .send()
            .await
            .map_err(|e| format!("azure oidc token exchange request failed: {}", e))?;
        let status = resp.status();
        let body: Value = resp
            .json()
            .await
            .map_err(|e| format!("azure oidc token exchange response parse failed: {}", e))?;
        if !status.is_success() {
            return Err(format!(
                "azure oidc token exchange returned status {}",
                status
            ));
        }
        return body
            .get("access_token")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| "azure oidc token exchange response missing access_token".to_string());
    }

    let client_secret = auth
        .client_secret
        .as_ref()
        .ok_or_else(|| "azure client_secret is required when access_token is absent".to_string())?;
    let token_url = format!(
        "https://login.microsoftonline.com/{}/oauth2/token",
        tenant_id
    );
    let form = [
        ("resource", "https://management.core.windows.net/"),
        ("client_id", client_id.as_str()),
        ("client_secret", client_secret.as_str()),
        ("grant_type", "client_credentials"),
    ];
    let resp = client
        .post(token_url)
        .form(&form)
        .send()
        .await
        .map_err(|e| format!("azure oauth request failed: {}", e))?;
    let status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("azure oauth response parse failed: {}", e))?;
    if !status.is_success() {
        return Err(format!("azure oauth returned status {}", status));
    }
    body.get("access_token")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| "azure oauth response missing access_token".to_string())
}

async fn azure_resolve_oidc_token(
    auth: &AzureAuth,
    client: &reqwest::Client,
) -> Result<String, String> {
    if let Some(token) = auth
        .oidc_token
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return Ok(token.to_string());
    }

    if let Some(path) = auth
        .oidc_token_file_path
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let token = tokio::fs::read_to_string(path)
            .await
            .map_err(|e| format!("azure oidc token file read failed for '{}': {}", path, e))?;
        let trimmed = token.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.to_string());
        }
        return Err(format!("azure oidc token file '{}' is empty", path));
    }

    let request_url = auth
        .oidc_request_url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            "azure oidc auth requires oidc_token, oidc_token_file_path, or oidc_request_url"
                .to_string()
        })?;
    let request_token = auth
        .oidc_request_token
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            "azure oidc_request_token is required when oidc_request_url is used".to_string()
        })?;

    let mut url = reqwest::Url::parse(request_url)
        .map_err(|e| format!("azure oidc_request_url is invalid: {}", e))?;
    if !url.query_pairs().any(|(key, _)| key == "audience") {
        url.query_pairs_mut()
            .append_pair("audience", "api://AzureADTokenExchange");
    }
    let resp = client
        .get(url)
        .header("Accept", "application/json")
        .header("Authorization", format!("Bearer {}", request_token))
        .send()
        .await
        .map_err(|e| format!("azure oidc request url fetch failed: {}", e))?;
    let status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("azure oidc request url response parse failed: {}", e))?;
    if !status.is_success() {
        return Err(format!("azure oidc request url returned status {}", status));
    }
    body.get("value")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| "azure oidc request url response missing value".to_string())
}

async fn azure_resolve_resource_group(
    client: &reqwest::Client,
    token: &str,
    subscription_id: &str,
    zone_name: &str,
) -> Result<String, String> {
    let list_url = reqwest::Url::parse_with_params(
        &format!(
            "https://management.azure.com/subscriptions/{}/providers/Microsoft.Network/dnszones",
            subscription_id
        ),
        &[("$top", "500"), ("api-version", "2018-05-01")],
    )
    .map_err(|e| format!("azure zone list url build failed: {}", e))?;
    let resp = client
        .get(list_url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| format!("azure zone list request failed: {}", e))?;
    let status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("azure zone list response parse failed: {}", e))?;
    if !status.is_success() {
        return Err(format!("azure zone list returned status {}", status));
    }
    let item = body
        .get("value")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter()
                .find(|item| match item.get("name").and_then(|v| v.as_str()) {
                    Some(name) => name.eq_ignore_ascii_case(zone_name),
                    None => false,
                })
        })
        .ok_or_else(|| format!("azure zone '{}' not found", zone_name))?;
    let id = item
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "azure zone item missing id".to_string())?;
    let rg = id
        .split('/')
        .collect::<Vec<_>>()
        .windows(2)
        .find_map(|w| match (w.first(), w.get(1)) {
            (Some(current), Some(next)) if current.eq_ignore_ascii_case("resourceGroups") => {
                Some(*next)
            }
            _ => None,
        })
        .ok_or_else(|| "azure zone id does not contain resource group".to_string())?;
    Ok(rg.to_string())
}

async fn azure_upsert_record(
    client: &reqwest::Client,
    auth: &AzureAuth,
    zone: &str,
    fqdn: &str,
    kind: DnsRecordKind,
    content: &str,
    ttl: i32,
) -> Result<(), String> {
    let token = azure_fetch_access_token(auth).await?;
    let zone_name = match auth.zone_name.as_deref() {
        Some(v) => v,
        None => zone,
    }
    .to_string();
    let resource_group = if let Some(v) = auth.resource_group.as_deref() {
        v.to_string()
    } else {
        azure_resolve_resource_group(client, &token, &auth.subscription_id, &zone_name).await?
    };
    let subdomain = provider_record_name(&zone_name, fqdn);
    let subdomain = if subdomain.is_empty() {
        "@".to_string()
    } else {
        subdomain
    };
    let record_type = kind.as_provider_value();
    let record_path = format!(
        "https://management.azure.com/subscriptions/{}/resourceGroups/{}/providers/Microsoft.Network/dnsZones/{}/{}/{}",
        auth.subscription_id, resource_group, zone_name, record_type, subdomain
    );
    let payload = match kind {
        DnsRecordKind::A => json!({
            "properties": {
                "TTL": ttl,
                "ARecords": [{"ipv4Address": content}],
            }
        }),
        DnsRecordKind::Aaaa => json!({
            "properties": {
                "TTL": ttl,
                "AAAARecords": [{"ipv6Address": content}],
            }
        }),
        DnsRecordKind::Txt => json!({
            "properties": {
                "TTL": ttl,
                "TXTRecords": [{"value": [content]}],
            }
        }),
    };
    let url = reqwest::Url::parse_with_params(&record_path, &[("api-version", "2018-05-01")])
        .map_err(|e| format!("azure record url build failed: {}", e))?;
    let resp = client
        .put(url)
        .bearer_auth(token)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("azure record upsert request failed: {}", e))?;
    let status = resp.status();
    if !status.is_success() {
        let body = match resp.text().await {
            Ok(v) => v,
            Err(e) => format!("failed to read response body: {}", e),
        };
        return Err(format!(
            "azure record upsert returned status {}: {}",
            status,
            body.chars().take(256).collect::<String>()
        ));
    }
    Ok(())
}

async fn azure_delete_record(
    client: &reqwest::Client,
    auth: &AzureAuth,
    record: ProviderRecordRequest<'_>,
) -> Result<bool, String> {
    let token = azure_fetch_access_token(auth).await?;
    let zone_name = match auth.zone_name.as_deref() {
        Some(v) => v,
        None => record.zone,
    }
    .to_string();
    let resource_group = if let Some(v) = auth.resource_group.as_deref() {
        v.to_string()
    } else {
        azure_resolve_resource_group(client, &token, &auth.subscription_id, &zone_name).await?
    };
    let subdomain = provider_record_name(&zone_name, record.fqdn);
    let subdomain = if subdomain.is_empty() {
        "@".to_string()
    } else {
        subdomain
    };
    let record_type = record.kind.as_provider_value();
    let record_path = format!(
        "https://management.azure.com/subscriptions/{}/resourceGroups/{}/providers/Microsoft.Network/dnsZones/{}/{}/{}",
        auth.subscription_id, resource_group, zone_name, record_type, subdomain
    );
    let url = reqwest::Url::parse_with_params(&record_path, &[("api-version", "2018-05-01")])
        .map_err(|e| format!("azure record url build failed: {}", e))?;
    let resp = client
        .delete(url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| format!("azure record delete request failed: {}", e))?;
    let status = resp.status();
    if status.as_u16() == 404 {
        return Ok(false);
    }
    if !status.is_success() {
        let body = match resp.text().await {
            Ok(v) => v,
            Err(e) => format!("failed to read response body: {}", e),
        };
        return Err(format!(
            "azure record delete returned status {}: {}",
            status,
            body.chars().take(256).collect::<String>()
        ));
    }
    Ok(true)
}

async fn execute_cloudflare_update(
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    execute_ip_update_via_upsert(
        "cloudflare",
        credential_json_enc,
        config_json,
        request,
        true,
    )
    .await
}

async fn execute_dnspod_update(
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    execute_ip_update_via_upsert("dnspod", credential_json_enc, config_json, request, false).await
}

async fn execute_aliyun_update(
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    execute_ip_update_via_upsert("aliyun", credential_json_enc, config_json, request, false).await
}

async fn execute_tencentcloud_update(
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    execute_ip_update_via_upsert(
        "tencentcloud",
        credential_json_enc,
        config_json,
        request,
        false,
    )
    .await
}

async fn execute_digitalocean_update(
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    if request.ipv4.is_none() && request.ipv6.is_none() {
        return Ok(ProviderExecutionResult {
            provider: "digitalocean".to_string(),
            status: "noop".to_string(),
            message: "no ip payload".to_string(),
        });
    }
    let auth = parse_digitalocean_auth(credential_json_enc, config_json)?;
    let timeout_sec = resolve_request_timeout_sec().await?;
    let client = build_http_client(timeout_sec).await?;
    if let Some(ipv4) = request.ipv4.as_ref() {
        digitalocean_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::A,
            ipv4,
            request.ttl,
        )
        .await?;
    }
    if let Some(ipv6) = request.ipv6.as_ref() {
        digitalocean_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::Aaaa,
            ipv6,
            request.ttl,
        )
        .await?;
    }
    Ok(ProviderExecutionResult {
        provider: "digitalocean".to_string(),
        status: "success".to_string(),
        message: "records updated".to_string(),
    })
}

async fn execute_godaddy_update(
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    if request.ipv4.is_none() && request.ipv6.is_none() {
        return Ok(ProviderExecutionResult {
            provider: "godaddy".to_string(),
            status: "noop".to_string(),
            message: "no ip payload".to_string(),
        });
    }
    let auth = parse_godaddy_auth(credential_json_enc, config_json)?;
    let timeout_sec = resolve_request_timeout_sec().await?;
    let client = build_http_client(timeout_sec).await?;
    if let Some(ipv4) = request.ipv4.as_ref() {
        godaddy_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::A,
            ipv4,
            request.ttl,
        )
        .await?;
    }
    if let Some(ipv6) = request.ipv6.as_ref() {
        godaddy_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::Aaaa,
            ipv6,
            request.ttl,
        )
        .await?;
    }
    Ok(ProviderExecutionResult {
        provider: "godaddy".to_string(),
        status: "success".to_string(),
        message: "records updated".to_string(),
    })
}

async fn execute_duckdns_update(
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    if request.ipv4.is_none() && request.ipv6.is_none() {
        return Ok(ProviderExecutionResult {
            provider: "duckdns".to_string(),
            status: "noop".to_string(),
            message: "no ip payload".to_string(),
        });
    }
    let auth = parse_duckdns_auth(credential_json_enc, config_json)?;
    let timeout_sec = resolve_request_timeout_sec().await?;
    let client = build_http_client(timeout_sec).await?;
    duckdns_upsert_record(&client, &auth, request).await?;
    Ok(ProviderExecutionResult {
        provider: "duckdns".to_string(),
        status: "success".to_string(),
        message: "records updated".to_string(),
    })
}

async fn execute_vultr_update(
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    if request.ipv4.is_none() && request.ipv6.is_none() {
        return Ok(ProviderExecutionResult {
            provider: "vultr".to_string(),
            status: "noop".to_string(),
            message: "no ip payload".to_string(),
        });
    }
    let auth = parse_vultr_auth(credential_json_enc, config_json)?;
    let timeout_sec = resolve_request_timeout_sec().await?;
    let client = build_http_client(timeout_sec).await?;
    if let Some(ipv4) = request.ipv4.as_ref() {
        vultr_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::A,
            ipv4,
            request.ttl,
        )
        .await?;
    }
    if let Some(ipv6) = request.ipv6.as_ref() {
        vultr_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::Aaaa,
            ipv6,
            request.ttl,
        )
        .await?;
    }
    Ok(ProviderExecutionResult {
        provider: "vultr".to_string(),
        status: "success".to_string(),
        message: "records updated".to_string(),
    })
}

async fn execute_linode_update(
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    if request.ipv4.is_none() && request.ipv6.is_none() {
        return Ok(ProviderExecutionResult {
            provider: "linode".to_string(),
            status: "noop".to_string(),
            message: "no ip payload".to_string(),
        });
    }
    let auth = parse_linode_auth(credential_json_enc, config_json)?;
    let timeout_sec = resolve_request_timeout_sec().await?;
    let client = build_http_client(timeout_sec).await?;
    if let Some(ipv4) = request.ipv4.as_ref() {
        linode_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::A,
            ipv4,
            request.ttl,
        )
        .await?;
    }
    if let Some(ipv6) = request.ipv6.as_ref() {
        linode_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::Aaaa,
            ipv6,
            request.ttl,
        )
        .await?;
    }
    Ok(ProviderExecutionResult {
        provider: "linode".to_string(),
        status: "success".to_string(),
        message: "records updated".to_string(),
    })
}

async fn execute_gandi_update(
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    if request.ipv4.is_none() && request.ipv6.is_none() {
        return Ok(ProviderExecutionResult {
            provider: "gandi".to_string(),
            status: "noop".to_string(),
            message: "no ip payload".to_string(),
        });
    }
    let auth = parse_gandi_auth(credential_json_enc, config_json)?;
    let timeout_sec = resolve_request_timeout_sec().await?;
    let client = build_http_client(timeout_sec).await?;
    if let Some(ipv4) = request.ipv4.as_ref() {
        gandi_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::A,
            ipv4,
            request.ttl,
        )
        .await?;
    }
    if let Some(ipv6) = request.ipv6.as_ref() {
        gandi_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::Aaaa,
            ipv6,
            request.ttl,
        )
        .await?;
    }
    Ok(ProviderExecutionResult {
        provider: "gandi".to_string(),
        status: "success".to_string(),
        message: "records updated".to_string(),
    })
}

async fn execute_aws_route53_update(
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    if request.ipv4.is_none() && request.ipv6.is_none() {
        return Ok(ProviderExecutionResult {
            provider: "aws".to_string(),
            status: "noop".to_string(),
            message: "no ip payload".to_string(),
        });
    }
    let auth = parse_aws_route53_auth(credential_json_enc, config_json)?;
    let timeout_sec = resolve_request_timeout_sec().await?;
    let client = build_http_client(timeout_sec).await?;
    if let Some(ipv4) = request.ipv4.as_ref() {
        aws_route53_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::A,
            ipv4,
            request.ttl,
        )
        .await?;
    }
    if let Some(ipv6) = request.ipv6.as_ref() {
        aws_route53_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::Aaaa,
            ipv6,
            request.ttl,
        )
        .await?;
    }
    Ok(ProviderExecutionResult {
        provider: "aws".to_string(),
        status: "success".to_string(),
        message: "records updated".to_string(),
    })
}

async fn execute_googlecloud_update(
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    if request.ipv4.is_none() && request.ipv6.is_none() {
        return Ok(ProviderExecutionResult {
            provider: "google".to_string(),
            status: "noop".to_string(),
            message: "no ip payload".to_string(),
        });
    }
    let auth = parse_googlecloud_auth(credential_json_enc, config_json)?;
    let timeout_sec = resolve_request_timeout_sec().await?;
    let client = build_http_client(timeout_sec).await?;
    if let Some(ipv4) = request.ipv4.as_ref() {
        googlecloud_upsert_record(
            &client,
            &auth,
            request.fqdn,
            DnsRecordKind::A,
            ipv4,
            request.ttl,
        )
        .await?;
    }
    if let Some(ipv6) = request.ipv6.as_ref() {
        googlecloud_upsert_record(
            &client,
            &auth,
            request.fqdn,
            DnsRecordKind::Aaaa,
            ipv6,
            request.ttl,
        )
        .await?;
    }
    Ok(ProviderExecutionResult {
        provider: "google".to_string(),
        status: "success".to_string(),
        message: "records updated".to_string(),
    })
}

async fn execute_azure_update(
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    if request.ipv4.is_none() && request.ipv6.is_none() {
        return Ok(ProviderExecutionResult {
            provider: "azure".to_string(),
            status: "noop".to_string(),
            message: "no ip payload".to_string(),
        });
    }
    let auth = parse_azure_auth(credential_json_enc, config_json)?;
    let timeout_sec = resolve_request_timeout_sec().await?;
    let client = build_http_client(timeout_sec).await?;
    if let Some(ipv4) = request.ipv4.as_ref() {
        azure_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::A,
            ipv4,
            request.ttl,
        )
        .await?;
    }
    if let Some(ipv6) = request.ipv6.as_ref() {
        azure_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::Aaaa,
            ipv6,
            request.ttl,
        )
        .await?;
    }
    Ok(ProviderExecutionResult {
        provider: "azure".to_string(),
        status: "success".to_string(),
        message: "records updated".to_string(),
    })
}

async fn execute_huaweicloud_update(
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    if request.ipv4.is_none() && request.ipv6.is_none() {
        return Ok(ProviderExecutionResult {
            provider: "huaweicloud".to_string(),
            status: "noop".to_string(),
            message: "no ip payload".to_string(),
        });
    }
    let auth = parse_huaweicloud_auth(credential_json_enc, config_json)?;
    let timeout_sec = resolve_request_timeout_sec().await?;
    let client = build_http_client(timeout_sec).await?;
    if let Some(ipv4) = request.ipv4.as_ref() {
        huaweicloud_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::A,
            ipv4,
            request.ttl,
        )
        .await?;
    }
    if let Some(ipv6) = request.ipv6.as_ref() {
        huaweicloud_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::Aaaa,
            ipv6,
            request.ttl,
        )
        .await?;
    }
    Ok(ProviderExecutionResult {
        provider: "huaweicloud".to_string(),
        status: "success".to_string(),
        message: "records updated".to_string(),
    })
}

async fn execute_volcengine_update(
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    if request.ipv4.is_none() && request.ipv6.is_none() {
        return Ok(ProviderExecutionResult {
            provider: "volcengine".to_string(),
            status: "noop".to_string(),
            message: "no ip payload".to_string(),
        });
    }
    let auth = parse_volcengine_auth(credential_json_enc, config_json)?;
    let timeout_sec = resolve_request_timeout_sec().await?;
    let client = build_http_client(timeout_sec).await?;
    if let Some(ipv4) = request.ipv4.as_ref() {
        volcengine_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::A,
            ipv4,
            request.ttl,
        )
        .await?;
    }
    if let Some(ipv6) = request.ipv6.as_ref() {
        volcengine_upsert_record(
            &client,
            &auth,
            request.zone,
            request.fqdn,
            DnsRecordKind::Aaaa,
            ipv6,
            request.ttl,
        )
        .await?;
    }
    Ok(ProviderExecutionResult {
        provider: "volcengine".to_string(),
        status: "success".to_string(),
        message: "records updated".to_string(),
    })
}

fn parse_webhook_extra(webhook_json: &str) -> Result<Map<String, Value>, String> {
    let value: Value = serde_json::from_str(webhook_json)
        .map_err(|e| format!("webhook_json is invalid json: {}", e))?;
    Ok(match value {
        Value::Object(map) => map,
        _ => Map::new(),
    })
}

async fn execute_callback_update(
    credential_json_enc: &str,
    config_json: &str,
    request: &DdnsUpdateRequest<'_>,
) -> Result<ProviderExecutionResult, String> {
    let endpoint = extract_endpoint(credential_json_enc, config_json)?;
    let mut payload = Map::new();
    payload.insert("zone".to_string(), Value::String(request.zone.to_string()));
    payload.insert("host".to_string(), Value::String(request.host.to_string()));
    payload.insert("fqdn".to_string(), Value::String(request.fqdn.to_string()));
    payload.insert("ttl".to_string(), Value::Number(request.ttl.into()));
    payload.insert("proxied".to_string(), Value::Bool(request.proxied));
    payload.insert(
        "ipv4".to_string(),
        if let Some(v) = request.ipv4 {
            Value::String(v.to_string())
        } else {
            Value::Null
        },
    );
    payload.insert(
        "ipv6".to_string(),
        if let Some(v) = request.ipv6 {
            Value::String(v.to_string())
        } else {
            Value::Null
        },
    );

    let extra = parse_webhook_extra(request.webhook_json)?;
    for (k, v) in extra {
        payload.insert(k, v);
    }

    let timeout_sec = resolve_webhook_timeout_sec().await?;
    let client = build_http_client(timeout_sec).await?;
    execute_callback_payload(&client, &endpoint, payload).await?;

    Ok(ProviderExecutionResult {
        provider: "callback".to_string(),
        status: "success".to_string(),
        message: "callback executed".to_string(),
    })
}

async fn execute_callback_dns_upsert(
    client: &reqwest::Client,
    credential_json: &str,
    config_json: &str,
    provider_record: ProviderRecordRequest<'_>,
    proxied: bool,
) -> Result<(), String> {
    let endpoint = extract_endpoint(credential_json, config_json)?;
    let mut payload = Map::new();
    payload.insert(
        "action".to_string(),
        Value::String("upsert_record".to_string()),
    );
    payload.insert(
        "zone".to_string(),
        Value::String(provider_record.zone.to_string()),
    );
    payload.insert(
        "fqdn".to_string(),
        Value::String(provider_record.fqdn.to_string()),
    );
    payload.insert(
        "kind".to_string(),
        Value::String(provider_record.kind.as_provider_value().to_string()),
    );
    payload.insert(
        "content".to_string(),
        Value::String(provider_record.content.to_string()),
    );
    payload.insert("ttl".to_string(), Value::Number(provider_record.ttl.into()));
    payload.insert("proxied".to_string(), Value::Bool(proxied));
    execute_callback_payload(client, &endpoint, payload).await
}

async fn execute_callback_dns_delete(
    client: &reqwest::Client,
    credential_json: &str,
    config_json: &str,
    provider_record: ProviderRecordRequest<'_>,
    content_filter: Option<&str>,
) -> Result<(), String> {
    let endpoint = extract_endpoint(credential_json, config_json)?;
    let mut payload = Map::new();
    payload.insert(
        "action".to_string(),
        Value::String("delete_record".to_string()),
    );
    payload.insert(
        "zone".to_string(),
        Value::String(provider_record.zone.to_string()),
    );
    payload.insert(
        "fqdn".to_string(),
        Value::String(provider_record.fqdn.to_string()),
    );
    payload.insert(
        "kind".to_string(),
        Value::String(provider_record.kind.as_provider_value().to_string()),
    );
    if let Some(content) = content_filter {
        payload.insert("content".to_string(), Value::String(content.to_string()));
    }
    execute_callback_payload(client, &endpoint, payload).await
}

async fn execute_callback_payload(
    client: &reqwest::Client,
    endpoint: &CallbackEndpoint,
    payload: Map<String, Value>,
) -> Result<(), String> {
    let mut req = if endpoint.method == "GET" {
        let mut url = reqwest::Url::parse(&endpoint.url)
            .map_err(|e| format!("invalid callback url: {}", e))?;
        {
            let mut pairs = url.query_pairs_mut();
            for (key, value) in &payload {
                match value {
                    Value::Null => {}
                    Value::String(v) => {
                        pairs.append_pair(key, v);
                    }
                    Value::Bool(v) => {
                        pairs.append_pair(key, if *v { "true" } else { "false" });
                    }
                    Value::Number(v) => {
                        pairs.append_pair(key, &v.to_string());
                    }
                    other => {
                        pairs.append_pair(key, &other.to_string());
                    }
                }
            }
        }
        client.get(url)
    } else {
        client.post(&endpoint.url).json(&json!(payload))
    };

    for (key, value) in &endpoint.headers {
        if let Some(v) = value.as_str() {
            req = req.header(key, v);
        }
    }

    let response = req
        .send()
        .await
        .map_err(|e| format!("callback request failed: {}", e))?;
    let status = response.status();
    let body = match response.text().await {
        Ok(v) => v,
        Err(e) => format!("failed to read response body: {}", e),
    };
    if !status.is_success() {
        return Err(format!(
            "callback request failed with status {}: {}",
            status,
            body.chars().take(256).collect::<String>()
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider_catalog::builtin_provider_profiles;

    #[test]
    fn normalize_provider_key_is_stable() {
        assert_eq!(normalize_provider_key(" Cloud-Flare "), "cloudflare");
    }

    #[test]
    fn profile_capability_flags_are_respected() -> Result<(), Box<dyn std::error::Error>> {
        let profiles = builtin_provider_profiles();
        let cloudflare = profiles
            .into_iter()
            .find(|p| p.key == "cloudflare")
            .ok_or("cloudflare profile should exist")?;
        assert!(provider_supported_for_acme(&cloudflare));
        assert!(provider_supported_for_ddns(&cloudflare));
        Ok(())
    }

    #[test]
    fn extract_endpoint_prefers_credential_values() -> Result<(), Box<dyn std::error::Error>> {
        let credential = r#"{"url":"https://example.com/hook","method":"post","headers":{"Authorization":"Bearer x"}}"#;
        let config = r#"{"url":"https://config.example.com"}"#;
        let endpoint = extract_endpoint(credential, config)?;
        assert_eq!(endpoint.url, "https://example.com/hook");
        assert_eq!(endpoint.method, "POST");
        assert_eq!(
            endpoint.headers.get("Authorization"),
            Some(&Value::String("Bearer x".to_string()))
        );
        Ok(())
    }

    #[test]
    fn extract_endpoint_defaults_method_to_post() -> Result<(), Box<dyn std::error::Error>> {
        let credential = r#"{"url":"https://example.com/hook"}"#;
        let config = r#"{}"#;
        let endpoint = extract_endpoint(credential, config)?;
        assert_eq!(endpoint.method, "POST");
        Ok(())
    }

    #[test]
    fn parse_webhook_extra_allows_empty_object() -> Result<(), Box<dyn std::error::Error>> {
        let extra = parse_webhook_extra("{}")?;
        assert!(extra.is_empty());
        Ok(())
    }

    #[test]
    fn parse_cloudflare_auth_accepts_api_token() {
        let credential = r#"{"api_token":"cf_token","zone_id":"z1"}"#;
        let config = r#"{}"#;
        let (auth, zone_id) = match parse_cloudflare_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("auth parse should pass: {}", e),
        };
        assert_eq!(auth.api_token.as_deref(), Some("cf_token"));
        assert_eq!(zone_id.as_deref(), Some("z1"));
    }

    #[test]
    fn parse_cloudflare_auth_accepts_reference_aliases() {
        let credential = r#"{"CF_Token":"cf_token","CF_Zone_ID":"z1"}"#;
        let config = r#"{}"#;
        let (auth, zone_id) = match parse_cloudflare_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("auth parse should pass: {}", e),
        };
        assert_eq!(auth.api_token.as_deref(), Some("cf_token"));
        assert_eq!(zone_id.as_deref(), Some("z1"));
    }

    #[test]
    fn parse_cloudflare_auth_accepts_email_key_pair() {
        let credential = r#"{"email":"a@b.com","api_key":"k"}"#;
        let config = r#"{}"#;
        let (auth, zone_id) = match parse_cloudflare_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("auth parse should pass: {}", e),
        };
        assert_eq!(auth.email.as_deref(), Some("a@b.com"));
        assert_eq!(auth.api_key.as_deref(), Some("k"));
        assert!(zone_id.is_none());
    }

    #[test]
    fn parse_cloudflare_auth_accepts_legacy_key_aliases() {
        let credential = r#"{"CF_Email":"a@b.com","CF_Key":"k"}"#;
        let config = r#"{}"#;
        let (auth, zone_id) = match parse_cloudflare_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("auth parse should pass: {}", e),
        };
        assert_eq!(auth.email.as_deref(), Some("a@b.com"));
        assert_eq!(auth.api_key.as_deref(), Some("k"));
        assert!(zone_id.is_none());
    }

    #[test]
    fn parse_cloudflare_auth_rejects_missing_credentials() {
        let credential = r#"{}"#;
        let config = r#"{}"#;
        let err = match parse_cloudflare_auth(credential, config) {
            Ok(_) => panic!("missing credentials should fail"),
            Err(e) => e,
        };
        assert!(err.contains("api_token"));
    }

    #[test]
    fn parse_dnspod_auth_accepts_token_pair() {
        let credential = r#"{"token_id":"123","token_key":"abc"}"#;
        let config = r#"{}"#;
        let auth = match parse_dnspod_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("dnspod auth should parse: {}", e),
        };
        assert_eq!(auth.token_id, "123");
        assert_eq!(auth.token_key, "abc");
    }

    #[test]
    fn parse_dnspod_auth_accepts_login_token_alias() {
        let credential = r#"{"DNSPOD_API_KEY":"123,abc"}"#;
        let config = r#"{}"#;
        let auth = match parse_dnspod_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("dnspod auth should parse: {}", e),
        };
        assert_eq!(auth.token_id, "123");
        assert_eq!(auth.token_key, "abc");
    }

    #[test]
    fn parse_aliyun_auth_accepts_access_keys() {
        let credential = r#"{"access_key_id":"ak","access_key_secret":"sk"}"#;
        let config = r#"{}"#;
        let auth = match parse_aliyun_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("aliyun auth should parse: {}", e),
        };
        assert_eq!(auth.access_key_id, "ak");
        assert_eq!(auth.access_key_secret, "sk");
    }

    #[test]
    fn parse_tencentcloud_auth_accepts_secret_pair() {
        let credential = r#"{"secret_id":"sid","secret_key":"skey"}"#;
        let config = r#"{}"#;
        let auth = match parse_tencentcloud_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("tencentcloud auth should parse: {}", e),
        };
        assert_eq!(auth.secret_id, "sid");
        assert_eq!(auth.secret_key, "skey");
    }

    #[test]
    fn parse_vultr_auth_accepts_api_key_aliases() {
        let credential = r#"{"api_token":"vt"}"#;
        let config = r#"{}"#;
        let auth = match parse_vultr_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("vultr auth should parse: {}", e),
        };
        assert_eq!(auth.api_key, "vt");
    }

    #[test]
    fn parse_linode_auth_accepts_api_token() {
        let credential = r#"{"api_token":"lt"}"#;
        let config = r#"{}"#;
        let auth = match parse_linode_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("linode auth should parse: {}", e),
        };
        assert_eq!(auth.api_token, "lt");
    }

    #[test]
    fn parse_gandi_auth_accepts_api_key_aliases() {
        let credential = r#"{"token":"gt"}"#;
        let config = r#"{}"#;
        let auth = match parse_gandi_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("gandi auth should parse: {}", e),
        };
        assert_eq!(auth.api_key.as_deref(), Some("gt"));
        assert!(auth.bearer_token.is_none());
    }

    #[test]
    fn parse_aws_route53_auth_accepts_required_fields() {
        let credential =
            r#"{"access_key_id":"ak","secret_access_key":"sk","hosted_zone_id":"Z123"}"#;
        let config = r#"{}"#;
        let auth = match parse_aws_route53_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("aws auth should parse: {}", e),
        };
        assert_eq!(auth.access_key_id, "ak");
        assert_eq!(auth.secret_access_key, "sk");
        assert_eq!(auth.hosted_zone_id.as_deref(), Some("Z123"));
        assert!(auth.session_token.is_none());
    }

    #[test]
    fn parse_aws_route53_auth_allows_missing_hosted_zone_id() {
        let credential = r#"{"AWS_ACCESS_KEY_ID":"ak","AWS_SECRET_ACCESS_KEY":"sk"}"#;
        let config = r#"{}"#;
        let auth = match parse_aws_route53_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("aws auth should parse: {}", e),
        };
        assert_eq!(auth.access_key_id, "ak");
        assert_eq!(auth.secret_access_key, "sk");
        assert!(auth.hosted_zone_id.is_none());
    }

    #[test]
    fn parse_aws_route53_auth_accepts_private_zone_flag() {
        let credential = r#"{"access_key_id":"ak","secret_access_key":"sk"}"#;
        let config = r#"{"private_zone":true}"#;
        let auth = match parse_aws_route53_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("aws auth should parse: {}", e),
        };
        assert!(auth.private_zone);
    }

    #[test]
    fn parse_huaweicloud_auth_accepts_required_fields() {
        let credential = r#"{"token":"ht","zone_id":"z1"}"#;
        let config = r#"{"iam_endpoint":"https://iam.myhuaweicloud.com","dns_endpoint":"https://dns.myhuaweicloud.com"}"#;
        let auth = match parse_huaweicloud_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("huaweicloud auth should parse: {}", e),
        };
        assert_eq!(auth.token.as_deref(), Some("ht"));
        assert_eq!(auth.zone_id.as_deref(), Some("z1"));
        assert!(auth.username.is_none());
    }

    #[test]
    fn parse_huaweicloud_auth_defaults_official_endpoints() {
        let credential = r#"{"HUAWEICLOUD_Username":"u","HUAWEICLOUD_Password":"p","HUAWEICLOUD_DomainName":"d"}"#;
        let config = r#"{}"#;
        let auth = match parse_huaweicloud_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("huaweicloud auth should parse: {}", e),
        };
        assert_eq!(auth.username.as_deref(), Some("u"));
        assert_eq!(auth.password.as_deref(), Some("p"));
        assert_eq!(auth.domain_name.as_deref(), Some("d"));
        assert_eq!(auth.iam_endpoint, "https://iam.myhuaweicloud.com");
        assert_eq!(auth.dns_endpoint, "https://dns.myhuaweicloud.com");
    }

    #[test]
    fn parse_huaweicloud_auth_accepts_access_key_mode() {
        let credential =
            r#"{"HUAWEICLOUD_ACCESS_KEY_ID":"ak","HUAWEICLOUD_SECRET_ACCESS_KEY":"sk"}"#;
        let config = r#"{}"#;
        let auth = match parse_huaweicloud_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("huaweicloud auth should parse: {}", e),
        };
        assert_eq!(auth.access_key_id.as_deref(), Some("ak"));
        assert_eq!(auth.secret_access_key.as_deref(), Some("sk"));
        assert!(auth.token.is_none());
        assert!(auth.username.is_none());
    }

    #[test]
    fn parse_huaweicloud_auth_accepts_iam_credential_path() {
        let credential = r#"{"username":"u","password":"p","domain_name":"d"}"#;
        let config = r#"{"iam_endpoint":"https://iam.myhuaweicloud.com","dns_endpoint":"https://dns.myhuaweicloud.com"}"#;
        let auth = match parse_huaweicloud_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("huaweicloud iam path should parse: {}", e),
        };
        assert!(auth.token.is_none());
        assert_eq!(auth.username.as_deref(), Some("u"));
        assert_eq!(auth.password.as_deref(), Some("p"));
        assert_eq!(auth.domain_name.as_deref(), Some("d"));
    }

    #[test]
    fn parse_gandi_auth_accepts_bearer_token() {
        let credential = r#"{"bearer_token":"bt"}"#;
        let config = r#"{}"#;
        let auth = match parse_gandi_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("gandi bearer auth should parse: {}", e),
        };
        assert!(auth.api_key.is_none());
        assert_eq!(auth.bearer_token.as_deref(), Some("bt"));
    }

    #[test]
    fn parse_gandi_auth_accepts_personal_access_token_alias() {
        let credential = r#"{"GANDIV5_PERSONAL_ACCESS_TOKEN":"bt"}"#;
        let config = r#"{}"#;
        let auth = match parse_gandi_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("gandi personal access token should parse: {}", e),
        };
        assert!(auth.api_key.is_none());
        assert_eq!(auth.bearer_token.as_deref(), Some("bt"));
    }

    #[test]
    fn parse_volcengine_auth_accepts_required_fields() {
        let credential = r#"{"access_key_id":"ak","secret_access_key":"sk"}"#;
        let config = r#"{}"#;
        let auth = match parse_volcengine_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("volcengine auth should parse: {}", e),
        };
        assert_eq!(auth.access_key_id, "ak");
        assert_eq!(auth.secret_access_key, "sk");
    }

    #[test]
    fn parse_googlecloud_auth_accepts_required_fields() {
        let credential = r#"{"access_token":"gt"}"#;
        let config = r#"{"project_id":"p1","managed_zone":"mz1"}"#;
        let auth = match parse_googlecloud_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("google auth should parse: {}", e),
        };
        assert_eq!(auth.access_token, "gt");
        assert_eq!(auth.project_id, "p1");
        assert_eq!(auth.managed_zone, "mz1");
    }

    #[test]
    fn parse_azure_auth_accepts_access_token_path() {
        let credential = r#"{"subscription_id":"s1","access_token":"at"}"#;
        let config = r#"{}"#;
        let auth = match parse_azure_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("azure auth should parse: {}", e),
        };
        assert_eq!(auth.subscription_id, "s1");
        assert_eq!(auth.access_token.as_deref(), Some("at"));
    }

    #[test]
    fn parse_azure_auth_accepts_oidc_mode_aliases() {
        let credential = r#"{"AZURE_AUTH_METHOD":"oidc","AZURE_TENANT_ID":"tenant","AZURE_CLIENT_ID":"client","AZURE_OIDC_TOKEN":"jwt"}"#;
        let config = r#"{"AZURE_SUBSCRIPTION_ID":"sub"}"#;
        let auth = match parse_azure_auth(credential, config) {
            Ok(v) => v,
            Err(e) => panic!("azure oidc auth should parse: {}", e),
        };
        assert_eq!(auth.subscription_id, "sub");
        assert_eq!(auth.auth_method.as_deref(), Some("oidc"));
        assert_eq!(auth.tenant_id.as_deref(), Some("tenant"));
        assert_eq!(auth.client_id.as_deref(), Some("client"));
        assert_eq!(auth.oidc_token.as_deref(), Some("jwt"));
    }

    #[test]
    fn derive_sub_domain_handles_apex_and_nested() {
        assert_eq!(derive_sub_domain("example.com", "example.com"), "@");
        assert_eq!(derive_sub_domain("example.com", "api.example.com"), "api");
        assert_eq!(derive_sub_domain("example.com", "a.b.example.com"), "a.b");
    }
}
