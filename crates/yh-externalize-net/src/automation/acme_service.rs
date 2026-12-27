use crate::entities::{domain_cert_run_log, domain_certificate, domain_provider_account};
use chrono::{Duration, Utc};
use once_cell::sync::OnceCell;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect,
};
#[cfg(not(test))]
use serde_json::Value;
use std::sync::Arc;

#[cfg(not(test))]
use instant_acme as acme;
#[cfg(not(test))]
use x509_parser::pem::parse_x509_pem;
#[cfg(not(test))]
use x509_parser::prelude::FromDer;

#[cfg(not(test))]
async fn build_acme_http_client() -> Result<reqwest::Client, String> {
    let cfg_arc = crate::config::get_externalize_net_config()
        .ok_or_else(|| "externalize_net config manager is not initialized".to_string())?;
    let cfg = cfg_arc.read().await;
    let allow_insecure_tls = yh_config_infra::config_require_clone!(
        cfg.externalize_net.allow_insecure_tls,
        "externalize_net",
        "allow_insecure_tls"
    );
    let timeout_sec = yh_config_infra::config_require_clone!(
        cfg.externalize_net.request_timeout_sec,
        "externalize_net",
        "request_timeout_sec"
    );
    crate::dns_probe::build_http_client(&crate::dns_probe::DnsProbeConfig {
        allow_insecure_tls,
        timeout_sec,
    })
    .await
}

use crate::types::AcmeRunResult;

use std::collections::HashMap;
use tokio::sync::{Mutex, OwnedSemaphorePermit, Semaphore};

static CERT_LOCKS: OnceCell<Mutex<HashMap<String, Arc<Semaphore>>>> = OnceCell::new();

async fn try_acquire_cert_lock(id: &str) -> Option<OwnedSemaphorePermit> {
    let map = CERT_LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let sem = {
        let mut guard = map.lock().await;
        guard
            .entry(id.to_string())
            .or_insert_with(|| Arc::new(Semaphore::new(1)))
            .clone()
    };
    sem.try_acquire_owned().ok()
}

struct CertRunLogInput<'a> {
    cert_id: &'a str,
    run_at: chrono::DateTime<chrono::Utc>,
    status: &'a str,
    message: &'a str,
    expires_at: Option<chrono::DateTime<chrono::Utc>>,
}

async fn insert_cert_run_log(
    db: &DatabaseConnection,
    input: CertRunLogInput<'_>,
) -> Result<(), String> {
    let model = domain_cert_run_log::ActiveModel {
        id: Set(uuid::Uuid::now_v7().to_string()),
        cert_id: Set(input.cert_id.to_string()),
        run_at: Set(input.run_at),
        status: Set(input.status.to_string()),
        message: Set(input.message.to_string()),
        expires_at: Set(input.expires_at),
    };
    model
        .insert(db)
        .await
        .map(|_| ())
        .map_err(|e| format!("insert cert run log failed: {}", e))
}

async fn prune_cert_run_logs(
    db: &DatabaseConnection,
    cert_id: &str,
    keep: u64,
) -> Result<(), String> {
    if keep == 0 {
        return Ok(());
    }

    let total = domain_cert_run_log::Entity::find()
        .filter(domain_cert_run_log::Column::CertId.eq(cert_id))
        .count(db)
        .await
        .map_err(|e| format!("count cert run logs failed: {}", e))?;
    if total <= keep {
        return Ok(());
    }

    let mut remaining = total - keep;
    while remaining > 0 {
        let batch = remaining.min(500);
        let rows = domain_cert_run_log::Entity::find()
            .filter(domain_cert_run_log::Column::CertId.eq(cert_id))
            .order_by_asc(domain_cert_run_log::Column::RunAt)
            .order_by_asc(domain_cert_run_log::Column::Id)
            .limit(batch)
            .all(db)
            .await
            .map_err(|e| format!("list cert run logs failed: {}", e))?;
        if rows.is_empty() {
            return Ok(());
        }
        let ids: Vec<String> = rows.into_iter().map(|r| r.id).collect();
        let deleted = ids.len() as u64;
        domain_cert_run_log::Entity::delete_many()
            .filter(domain_cert_run_log::Column::Id.is_in(ids))
            .exec(db)
            .await
            .map_err(|e| format!("delete cert run logs failed: {}", e))?;
        remaining = remaining.saturating_sub(deleted);
    }
    Ok(())
}

#[derive(Debug, Clone)]
struct RenewalDecision {
    should_run: bool,
    status: &'static str,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct CertPlanItem {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub auto_renew: bool,
    pub ca_provider: String,
    pub challenge_type: String,
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
    pub due_at: Option<chrono::DateTime<chrono::Utc>>,
    pub action: String,
    pub reason: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct CertPlanResponse {
    pub total: u64,
    pub need_renew: u64,
    pub skipped: u64,
    pub items: Vec<CertPlanItem>,
}

#[derive(Debug, Clone, Copy)]
struct RenewalPolicy {
    renew_before_days: i64,
    jitter_max_sec: u64,
    dynamic_ratio_divisor: u64,
    short_lifetime_days: u64,
    short_lifetime_divisor: u64,
}

#[derive(Debug, Clone)]
struct IssuedCertificateMaterial {
    cert_pem: String,
    fullchain_pem: String,
    cert_key_pem: String,
    expires_at: chrono::DateTime<Utc>,
    account_credentials_json: Option<String>,
}

fn stable_jitter_seconds(id: &str, base_due_at: chrono::DateTime<Utc>, max_sec: u64) -> u64 {
    if max_sec == 0 {
        return 0;
    }
    use sha2::Digest;
    let mut hasher = sha2::Sha256::new();
    hasher.update(id.as_bytes());
    hasher.update(base_due_at.timestamp().to_string().as_bytes());
    let out = hasher.finalize();
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&out[..8]);
    u64::from_le_bytes(bytes) % (max_sec + 1)
}

#[cfg(not(test))]
fn parse_cert_validity_from_pem(
    cert_pem: &str,
) -> Result<(chrono::DateTime<Utc>, chrono::DateTime<Utc>), String> {
    let (_, pem) =
        parse_x509_pem(cert_pem.as_bytes()).map_err(|e| format!("parse pem failed: {}", e))?;
    let (_, cert) = x509_parser::certificate::X509Certificate::from_der(pem.contents.as_slice())
        .map_err(|e| format!("parse x509 der failed: {}", e))?;
    let not_before = cert.validity().not_before.to_datetime();
    let not_after = cert.validity().not_after.to_datetime();
    let nb = chrono::DateTime::<Utc>::from_timestamp(not_before.unix_timestamp(), 0)
        .ok_or_else(|| "convert cert not_before to chrono datetime failed".to_string())?;
    let na = chrono::DateTime::<Utc>::from_timestamp(not_after.unix_timestamp(), 0)
        .ok_or_else(|| "convert cert not_after to chrono datetime failed".to_string())?;
    Ok((nb, na))
}

#[cfg(test)]
fn parse_cert_validity_from_pem(
    _cert_pem: &str,
) -> Result<(chrono::DateTime<Utc>, chrono::DateTime<Utc>), String> {
    let now = Utc::now();
    Ok((now - Duration::days(1), now + Duration::days(90)))
}

fn compute_due_at(
    model: &domain_certificate::Model,
    now: chrono::DateTime<Utc>,
    policy: RenewalPolicy,
) -> Option<chrono::DateTime<Utc>> {
    let expires_at = model.expires_at?;


    let lifetime_days_opt = model
        .fullchain_pem
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .and_then(|pem| parse_cert_validity_from_pem(pem).ok())
        .and_then(|(nb, na)| {
            let sec = (na - nb).num_seconds();
            if sec <= 0 {
                None
            } else {
                Some(((sec as f64) / 86400.0).ceil() as u64)
            }
        });

    let base_window_days: i64 = match lifetime_days_opt {
        Some(lifetime_days) if lifetime_days <= policy.short_lifetime_days => {
            let div = policy.short_lifetime_divisor.max(1);
            let ratio_days = lifetime_days.div_ceil(div).max(1);
            ratio_days as i64
        }
        Some(lifetime_days) => {
            let div = policy.dynamic_ratio_divisor.max(1);
            let ratio_days = lifetime_days.div_ceil(div).max(1);
            let fixed = policy.renew_before_days.max(1) as u64;
            ratio_days.max(fixed) as i64
        }
        None => policy.renew_before_days.max(1),
    };

    let mut due_at = expires_at - Duration::days(base_window_days);
    let jitter = stable_jitter_seconds(model.id.as_str(), due_at, policy.jitter_max_sec);
    due_at += Duration::seconds(jitter as i64);


    let latest = expires_at - Duration::hours(1);
    if due_at > latest {
        due_at = latest;
    }

    if due_at <= now { Some(due_at) } else { None }
}

fn compute_due_at_any(
    model: &domain_certificate::Model,
    policy: RenewalPolicy,
) -> Option<chrono::DateTime<Utc>> {
    let expires_at = model.expires_at?;

    let lifetime_days_opt = model
        .fullchain_pem
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .and_then(|pem| parse_cert_validity_from_pem(pem).ok())
        .and_then(|(nb, na)| {
            let sec = (na - nb).num_seconds();
            if sec <= 0 {
                None
            } else {
                Some(((sec as f64) / 86400.0).ceil() as u64)
            }
        });

    let base_window_days: i64 = match lifetime_days_opt {
        Some(lifetime_days) if lifetime_days <= policy.short_lifetime_days => {
            let div = policy.short_lifetime_divisor.max(1);
            let ratio_days = lifetime_days.div_ceil(div).max(1);
            ratio_days as i64
        }
        Some(lifetime_days) => {
            let div = policy.dynamic_ratio_divisor.max(1);
            let ratio_days = lifetime_days.div_ceil(div).max(1);
            let fixed = policy.renew_before_days.max(1) as u64;
            ratio_days.max(fixed) as i64
        }
        None => policy.renew_before_days.max(1),
    };

    let mut due_at = expires_at - Duration::days(base_window_days);
    let jitter = stable_jitter_seconds(model.id.as_str(), due_at, policy.jitter_max_sec);
    due_at += Duration::seconds(jitter as i64);

    let latest = expires_at - Duration::hours(1);
    if due_at > latest {
        due_at = latest;
    }
    Some(due_at)
}

fn should_run_renewal_for_model(
    model: &domain_certificate::Model,
    now: chrono::DateTime<Utc>,
    policy: RenewalPolicy,
    force_update: bool,
) -> RenewalDecision {
    if !model.enabled || !model.auto_renew {
        return RenewalDecision {
            should_run: false,
            status: "skipped_disabled_or_manual",
        };
    }

    if force_update {
        return RenewalDecision {
            should_run: true,
            status: "force_update",
        };
    }

    let Some(_expires_at) = model.expires_at else {
        return RenewalDecision {
            should_run: true,
            status: "pending_initial_issue",
        };
    };

    if compute_due_at(model, now, policy).is_some() {
        RenewalDecision {
            should_run: true,
            status: "scheduled_due",
        }
    } else {
        RenewalDecision {
            should_run: false,
            status: "skipped_not_due",
        }
    }
}

async fn mark_cert_status(
    db: &DatabaseConnection,
    id: &str,
    status: &str,
    error: Option<String>,
) -> Result<(), String> {
    let mut active = domain_certificate::ActiveModel {
        id: Set(id.to_string()),
        ..Default::default()
    };
    active.last_status = Set(Some(status.to_string()));
    active.last_error = Set(error);
    active.updated_at = Set(Utc::now());
    active
        .update(db)
        .await
        .map_err(|e| format!("update certificate status failed: {}", e))?;
    Ok(())
}

#[cfg(not(test))]
fn parse_domains(domains_json: &str) -> Result<Vec<String>, String> {
    let items: Vec<String> = serde_json::from_str(domains_json)
        .map_err(|e| format!("domains_json must be string array: {}", e))?;
    let mut domains = Vec::new();
    for item in items {
        let normalized = item.trim().to_ascii_lowercase();
        if normalized.is_empty() || domains.iter().any(|existing| existing == &normalized) {
            continue;
        }
        domains.push(normalized);
    }
    if domains.is_empty() {
        return Err("domains_json has no valid domain".to_string());
    }
    Ok(domains)
}

fn build_certificate_signing_request(domains: &[String]) -> Result<(Vec<u8>, String), String> {
    let first_domain = domains
        .first()
        .ok_or_else(|| "csr requires at least one domain".to_string())?;
    let san_domains = domains
        .iter()
        .skip(1)
        .filter(|domain| domain.as_str() != first_domain.as_str())
        .cloned()
        .collect::<Vec<_>>();
    let mut params = rcgen::CertificateParams::new(san_domains)
        .map_err(|e| format!("build csr params failed: {}", e))?;
    params
        .distinguished_name
        .push(rcgen::DnType::CommonName, first_domain.as_str());
    let key_pair =
        rcgen::KeyPair::generate().map_err(|e| format!("generate csr keypair failed: {}", e))?;
    let csr = params
        .serialize_request(&key_pair)
        .map_err(|e| format!("serialize csr failed: {}", e))?;
    Ok((csr.der().as_ref().to_vec(), key_pair.serialize_pem()))
}

#[cfg(not(test))]
fn map_directory_url(ca_provider: &str) -> Result<&'static str, String> {
    match ca_provider.trim().to_ascii_lowercase().as_str() {
        "letsencrypt" => Ok("https://acme-v02.api.letsencrypt.org/directory"),
        "letsencrypt-staging" => Ok("https://acme-staging-v02.api.letsencrypt.org/directory"),
        "zerossl" => Ok(acme::ZeroSsl::Production.url()),
        other => Err(format!("unsupported ca_provider: {}", other)),
    }
}

#[cfg(not(test))]
fn read_zerossl_eab_pair_from_json(json_text: &str) -> Option<(String, String)> {
    let value: Value = serde_json::from_str(json_text).ok()?;
    let obj = value.as_object()?;
    let pick = |keys: &[&str]| -> Option<String> {
        keys.iter()
            .find_map(|k| obj.get(*k).and_then(|v| v.as_str()))
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
    };
    let kid = pick(&["zerossl_eab_kid", "eab_kid", "kid"])?;
    let hmac = pick(&["zerossl_eab_hmac_key", "eab_hmac_key", "hmac_key", "hmac"])?;
    Some((kid, hmac))
}

#[cfg(not(test))]
fn read_zerossl_account_id_from_json(json_text: &str) -> Option<String> {
    let value: Value = serde_json::from_str(json_text).ok()?;
    let obj = value.as_object()?;
    obj.get("zerossl_account_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

#[cfg(not(test))]
fn decode_zerossl_eab_hmac_key(raw: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;

    let text = raw.trim();
    if text.is_empty() {
        return Err("zerossl eab hmac key is empty".to_string());
    }

    let engines = [
        base64::engine::general_purpose::STANDARD,
        base64::engine::general_purpose::URL_SAFE,
        base64::engine::general_purpose::URL_SAFE_NO_PAD,
    ];
    for e in engines {
        if let Ok(v) = e.decode(text)
            && !v.is_empty()
        {
            return Ok(v);
        }
    }
    Err("zerossl eab hmac key must be base64/base64url string".to_string())
}

#[cfg(not(test))]
fn parse_cert_expiry_from_pem(cert_pem: &str) -> Result<chrono::DateTime<Utc>, String> {
    let (_, pem) =
        parse_x509_pem(cert_pem.as_bytes()).map_err(|e| format!("parse pem failed: {}", e))?;
    let (_, cert) = x509_parser::certificate::X509Certificate::from_der(pem.contents.as_slice())
        .map_err(|e| format!("parse x509 der failed: {}", e))?;
    let not_after = cert.validity().not_after.to_datetime();
    chrono::DateTime::<Utc>::from_timestamp(not_after.unix_timestamp(), 0)
        .ok_or_else(|| "convert cert not_after to chrono datetime failed".to_string())
}

#[cfg(not(test))]
fn parse_http_webroot(dns_config_json: &str) -> Result<String, String> {
    let value: Value = serde_json::from_str(dns_config_json)
        .map_err(|e| format!("dns_config_json must be json object: {}", e))?;
    let obj = value
        .as_object()
        .ok_or_else(|| "dns_config_json must be json object".to_string())?;
    let webroot = obj
        .get("http_webroot")
        .or_else(|| obj.get("webroot"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| "http01 requires dns_config_json.webroot (or http_webroot)".to_string())?;
    Ok(webroot.to_string())
}

#[cfg(not(test))]
fn parse_dns_zone(dns_config_json: &str) -> Result<String, String> {
    let value: Value = serde_json::from_str(dns_config_json)
        .map_err(|e| format!("dns_config_json must be json object: {}", e))?;
    let obj = value
        .as_object()
        .ok_or_else(|| "dns_config_json must be json object".to_string())?;
    let zone = obj
        .get("dns_zone")
        .or_else(|| obj.get("zone"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");
    if zone.is_empty() {
        return Err("dns01 requires dns_config_json.dns_zone".to_string());
    }
    Ok(zone.to_string())
}

#[cfg(not(test))]
async fn issue_certificate(
    db: &DatabaseConnection,
    cert: &domain_certificate::Model,
    provider: Option<&domain_provider_account::Model>,
) -> Result<IssuedCertificateMaterial, String> {
    let cfg_arc = crate::config::get_externalize_net_config()
        .ok_or_else(|| "externalize_net config manager is not initialized".to_string())?;
    let guard = cfg_arc.read().await;
    let timeout_sec = yh_config_infra::config_require_clone!(
        guard.externalize_net.acme_run_timeout_sec,
        "externalize_net",
        "acme_run_timeout_sec"
    );
    let propagation_wait_sec = yh_config_infra::config_require_clone!(
        guard.externalize_net.dns_propagation_wait_sec,
        "externalize_net",
        "dns_propagation_wait_sec"
    );
    let poll_interval_sec = yh_config_infra::config_require_clone!(
        guard.externalize_net.challenge_poll_interval_sec,
        "externalize_net",
        "challenge_poll_interval_sec"
    );
    let max_poll_count = yh_config_infra::config_require_clone!(
        guard.externalize_net.challenge_max_poll_count,
        "externalize_net",
        "challenge_max_poll_count"
    );

    let dns_servers = yh_config_infra::config_require_clone!(
        guard.externalize_net.dns_servers,
        "externalize_net",
        "dns_servers"
    );

    let challenge_type = cert.challenge_type.trim().to_ascii_lowercase();
    let domains = parse_domains(&cert.domains_json)?;
    let directory_url = map_directory_url(&cert.ca_provider)?;


    if challenge_type == "http01" && domains.iter().any(|d| d.trim_start().starts_with("*.")) {
        return Err("http01 cannot validate wildcard domains; use dns01".to_string());
    }

    let (account, account_credentials_json) = if let Some(enc) = cert
        .account_key_pem_enc
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        match crate::secret_crypto::decrypt_for_runtime(enc).await {
            Ok(decrypted) => match serde_json::from_str::<acme::AccountCredentials>(&decrypted) {
                Ok(creds) => {
                    let account = acme::Account::from_credentials(creds)
                        .await
                        .map_err(|e| format!("restore acme account failed: {}", e))?;
                    (account, None)
                }
                Err(e) => {
                    yh_console_log::yhlog(
                        "warn",
                        &format!(
                            "acme: invalid stored account credentials json (cert_id={}, recreating): {}",
                            cert.id, e
                        ),
                    );


                    let (account, creds_json) =
                        create_acme_account(db, cert, directory_url, provider).await?;
                    (account, Some(creds_json))
                }
            },
            Err(e) => {
                yh_console_log::yhlog(
                    "warn",
                    &format!(
                        "acme: failed to decrypt stored account credentials (cert_id={}, recreating): {}",
                        cert.id, e
                    ),
                );
                let (account, creds_json) =
                    create_acme_account(db, cert, directory_url, provider).await?;
                (account, Some(creds_json))
            }
        }
    } else {
        let (account, creds_json) = create_acme_account(db, cert, directory_url, provider).await?;
        (account, Some(creds_json))
    };

    if let Err(e) = insert_cert_run_log(
        db,
        CertRunLogInput {
            cert_id: cert.id.as_str(),
            run_at: Utc::now(),
            status: "running",
            message: "acme: account ready",
            expires_at: None,
        },
    )
    .await
    {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "acme: failed to insert run log (cert_id={}, status=running): {}",
                cert.id, e
            ),
        );
    }

    let identifiers: Vec<acme::Identifier> = domains
        .iter()
        .map(|d| acme::Identifier::Dns(d.to_string()))
        .collect();
    let order_req = acme::NewOrder {
        identifiers: identifiers.as_slice(),
    };
    let mut order = tokio::time::timeout(
        std::time::Duration::from_secs(timeout_sec),
        account.new_order(&order_req),
    )
    .await
    .map_err(|_| format!("acme new_order timed out after {} sec", timeout_sec))
    .map_err(|e| format!("acme new_order join error: {}", e))?
    .map_err(|e| format!("acme new_order failed: {}", e))?;

    if let Err(e) = insert_cert_run_log(
        db,
        CertRunLogInput {
            cert_id: cert.id.as_str(),
            run_at: Utc::now(),
            status: "running",
            message: "acme: order created",
            expires_at: None,
        },
    )
    .await
    {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "acme: failed to insert run log (cert_id={}, status=running): {}",
                cert.id, e
            ),
        );
    }

    let authzs = tokio::time::timeout(
        std::time::Duration::from_secs(timeout_sec),
        order.authorizations(),
    )
    .await
    .map_err(|_| format!("acme authorizations timed out after {} sec", timeout_sec))
    .map_err(|e| format!("acme authorizations join error: {}", e))?
    .map_err(|e| format!("acme authorizations failed: {}", e))?;

    if let Err(e) = insert_cert_run_log(
        db,
        CertRunLogInput {
            cert_id: cert.id.as_str(),
            run_at: Utc::now(),
            status: "running",
            message: "acme: authorizations loaded",
            expires_at: None,
        },
    )
    .await
    {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "acme: failed to insert run log (cert_id={}, status=running): {}",
                cert.id, e
            ),
        );
    }

    let mut http01_files: Vec<std::path::PathBuf> = Vec::new();

    if challenge_type == "dns01" {
        let doh_client = build_acme_http_client().await?;
        let provider = provider
            .ok_or_else(|| "provider_account_id is required for dns01 issuance".to_string())?;
        let dns_zone = parse_dns_zone(&cert.dns_config_json)?;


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
                return Err(format!(
                    "dns_zone '{}' does not match domain '{}'",
                    zone_norm, base
                ));
            }
        }
        for authz in &authzs {
            let domain = match &authz.identifier {
                acme::Identifier::Dns(v) => v.trim_start_matches("*.").to_string(),
            };
            let challenge = authz
                .challenges
                .iter()
                .find(|c| c.r#type == acme::ChallengeType::Dns01)
                .ok_or_else(|| format!("dns01 challenge not available for {}", domain))?;
            let key_auth = order.key_authorization(challenge);
            let txt_value = key_auth.dns_value();
            let txt_fqdn = format!("_acme-challenge.{}", domain);

            let msg_upsert = format!("dns01: upsert TXT {}", txt_fqdn);
            if let Err(e) = insert_cert_run_log(
                db,
                CertRunLogInput {
                    cert_id: cert.id.as_str(),
                    run_at: Utc::now(),
                    status: "running",
                    message: msg_upsert.as_str(),
                    expires_at: None,
                },
            )
            .await
            {
                yh_console_log::yhlog(
                    "warn",
                    &format!(
                        "acme: failed to insert run log (cert_id={}, status=running): {}",
                        cert.id, e
                    ),
                );
            }

            crate::provider_executor::upsert_dns_record(
                crate::provider_executor::UpsertDnsRecordRequest {
                    provider_key: provider.provider_key.as_str(),
                    credential_json_enc: provider.credential_json_enc.as_str(),
                    config_json: provider.config_json.as_str(),
                    zone: dns_zone.as_str(),
                    fqdn: txt_fqdn.as_str(),
                    kind: crate::provider_executor::DnsRecordKind::Txt,
                    content: txt_value.as_str(),
                    ttl: 120,
                    proxied: false,
                },
            )
            .await
            .map_err(|e| format!("set dns01 txt record failed: {}", e))?;


            match crate::dns_probe::wait_for_txt_value(
                &doh_client,
                &dns_servers,
                txt_fqdn.as_str(),
                txt_value.as_str(),
                propagation_wait_sec,
                poll_interval_sec,
            )
            .await
            {
                Ok(true) => {
                    if let Err(e) = insert_cert_run_log(
                        db,
                        CertRunLogInput {
                            cert_id: cert.id.as_str(),
                            run_at: Utc::now(),
                            status: "running",
                            message: "dns01: propagation observed",
                            expires_at: None,
                        },
                    )
                    .await
                    {
                        yh_console_log::yhlog(
                            "warn",
                            &format!(
                                "acme: failed to insert run log (cert_id={}, status=running): {}",
                                cert.id, e
                            ),
                        );
                    }
                }
                Ok(false) => {
                    if let Err(e) = insert_cert_run_log(
                        db,
                        CertRunLogInput {
                            cert_id: cert.id.as_str(),
                            run_at: Utc::now(),
                            status: "running",
                            message: "dns01: propagation not observed (continue)",
                            expires_at: None,
                        },
                    )
                    .await
                    {
                        yh_console_log::yhlog(
                            "warn",
                            &format!(
                                "acme: failed to insert run log (cert_id={}, status=running): {}",
                                cert.id, e
                            ),
                        );
                    }
                }
                Err(e) => {
                    let msg = format!("dns01: doh check error (continue): {}", e);
                    if let Err(e) = insert_cert_run_log(
                        db,
                        CertRunLogInput {
                            cert_id: cert.id.as_str(),
                            run_at: Utc::now(),
                            status: "running",
                            message: msg.as_str(),
                            expires_at: None,
                        },
                    )
                    .await
                    {
                        yh_console_log::yhlog(
                            "warn",
                            &format!(
                                "acme: failed to insert run log (cert_id={}, status=running): {}",
                                cert.id, e
                            ),
                        );
                    }
                }
            }
            order
                .set_challenge_ready(&challenge.url)
                .await
                .map_err(|e| format!("acme set_challenge_ready failed: {}", e))?;

            let mut became_valid = false;
            let mut invalid_error: Option<String> = None;
            for _ in 0..max_poll_count {
                tokio::time::sleep(std::time::Duration::from_secs(poll_interval_sec)).await;
                let state = order
                    .challenge(&challenge.url)
                    .await
                    .map_err(|e| format!("acme challenge poll failed: {}", e))?;
                if format!("{:?}", state.status) == "Valid" {
                    became_valid = true;
                    break;
                }
                if format!("{:?}", state.status) == "Invalid" {
                    invalid_error = Some(format!("acme dns01 challenge invalid for {}", domain));
                    break;
                }
            }


            match crate::provider_executor::delete_dns_record(
                crate::provider_executor::DeleteDnsRecordRequest {
                    provider_key: provider.provider_key.as_str(),
                    credential_json_enc: provider.credential_json_enc.as_str(),
                    config_json: provider.config_json.as_str(),
                    zone: dns_zone.as_str(),
                    fqdn: txt_fqdn.as_str(),
                    kind: crate::provider_executor::DnsRecordKind::Txt,
                    content: Some(txt_value.as_str()),
                    ttl: Some(120),
                },
            )
            .await
            {
                Ok(res) => {
                    if res.status.as_str() != "success" {
                        yh_console_log::yhlog(
                            "warn",
                            &format!(
                                "acme: dns01 cleanup returned status={} (cert_id={}, fqdn={}): {}",
                                res.status, cert.id, txt_fqdn, res.message
                            ),
                        );
                    }
                }
                Err(e) => {
                    yh_console_log::yhlog(
                        "warn",
                        &format!(
                            "acme: dns01 cleanup failed (cert_id={}, fqdn={}): {}",
                            cert.id, txt_fqdn, e
                        ),
                    );
                }
            }

            if let Err(e) = insert_cert_run_log(
                db,
                CertRunLogInput {
                    cert_id: cert.id.as_str(),
                    run_at: Utc::now(),
                    status: "running",
                    message: "dns01: cleanup attempted",
                    expires_at: None,
                },
            )
            .await
            {
                yh_console_log::yhlog(
                    "warn",
                    &format!(
                        "acme: failed to insert run log (cert_id={}, status=running): {}",
                        cert.id, e
                    ),
                );
            }

            if let Some(err) = invalid_error {
                return Err(err);
            }
            if !became_valid {
                return Err(format!(
                    "acme dns01 challenge did not become valid for {}",
                    domain
                ));
            }
        }
    } else if challenge_type == "http01" {
        let webroot = parse_http_webroot(&cert.dns_config_json)?;
        if let Err(e) = insert_cert_run_log(
            db,
            CertRunLogInput {
                cert_id: cert.id.as_str(),
                run_at: Utc::now(),
                status: "running",
                message: "http01: preparing token files",
                expires_at: None,
            },
        )
        .await
        {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "acme: failed to insert run log (cert_id={}, status=running): {}",
                    cert.id, e
                ),
            );
        }
        for authz in &authzs {
            let domain = match &authz.identifier {
                acme::Identifier::Dns(v) => v.to_string(),
            };
            let challenge = authz
                .challenges
                .iter()
                .find(|c| c.r#type == acme::ChallengeType::Http01)
                .ok_or_else(|| format!("http01 challenge not available for {}", domain))?;
            let key_auth = order.key_authorization(challenge);
            let base = std::path::PathBuf::from(webroot.as_str())
                .join(".well-known")
                .join("acme-challenge");
            tokio::fs::create_dir_all(&base)
                .await
                .map_err(|e| format!("create http01 webroot dir failed: {}", e))?;
            let file_path = base.join(challenge.token.as_str());
            tokio::fs::write(&file_path, key_auth.as_str())
                .await
                .map_err(|e| format!("write http01 token file failed: {}", e))?;
            http01_files.push(file_path);

            order
                .set_challenge_ready(&challenge.url)
                .await
                .map_err(|e| format!("acme set_challenge_ready failed: {}", e))?;
            for _ in 0..max_poll_count {
                tokio::time::sleep(std::time::Duration::from_secs(poll_interval_sec)).await;
                let state = order
                    .challenge(&challenge.url)
                    .await
                    .map_err(|e| format!("acme challenge poll failed: {}", e))?;
                if format!("{:?}", state.status) == "Valid" {
                    break;
                }
                if format!("{:?}", state.status) == "Invalid" {
                    return Err(format!("acme http01 challenge invalid for {}", domain));
                }
            }
        }
    } else {
        return Err(format!(
            "unsupported challenge type: {}",
            cert.challenge_type
        ));
    }


    for p in &http01_files {
        if let Err(e) = tokio::fs::remove_file(p).await {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "acme: failed to cleanup http01 challenge file (cert_id={}, path={}): {}",
                    cert.id,
                    p.display(),
                    e
                ),
            );
        }
    }

    if let Err(e) = insert_cert_run_log(
        db,
        CertRunLogInput {
            cert_id: cert.id.as_str(),
            run_at: Utc::now(),
            status: "running",
            message: "acme: challenges done",
            expires_at: None,
        },
    )
    .await
    {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "acme: failed to insert run log (cert_id={}, status=running): {}",
                cert.id, e
            ),
        );
    }

    for _ in 0..max_poll_count {
        let state = order
            .refresh()
            .await
            .map_err(|e| format!("acme order refresh failed: {}", e))?;
        if state.status == acme::OrderStatus::Ready {
            break;
        }
        if state.status == acme::OrderStatus::Invalid {
            return Err("acme order became invalid".to_string());
        }
        tokio::time::sleep(std::time::Duration::from_secs(poll_interval_sec)).await;
    }

    if let Err(e) = insert_cert_run_log(
        db,
        CertRunLogInput {
            cert_id: cert.id.as_str(),
            run_at: Utc::now(),
            status: "running",
            message: "acme: order ready",
            expires_at: None,
        },
    )
    .await
    {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "acme: failed to insert run log (cert_id={}, status=running): {}",
                cert.id, e
            ),
        );
    }

    let mut csr_domains = Vec::new();
    for authz in &authzs {
        let acme::Identifier::Dns(domain) = &authz.identifier;
        let normalized = domain.trim().to_ascii_lowercase();
        if normalized.is_empty() || csr_domains.iter().any(|existing| existing == &normalized) {
            continue;
        }
        csr_domains.push(normalized);
    }
    if csr_domains.is_empty() {
        csr_domains = domains.clone();
    }
    let (csr_der, cert_key_pem) = build_certificate_signing_request(&csr_domains)?;

    tokio::time::timeout(
        std::time::Duration::from_secs(timeout_sec),
        order.finalize(csr_der.as_slice()),
    )
    .await
    .map_err(|_| format!("acme finalize timed out after {} sec", timeout_sec))
    .map_err(|e| format!("acme finalize join error: {}", e))?
    .map_err(|e| {
        let order_domains = authzs
            .iter()
            .map(|authz| match &authz.identifier {
                acme::Identifier::Dns(domain) => domain.trim().to_ascii_lowercase(),
            })
            .collect::<Vec<_>>();
        format!(
            "acme finalize failed: {} | csr_domains={:?} | order_domains={:?}",
            e, csr_domains, order_domains
        )
    })?;

    if let Err(e) = insert_cert_run_log(
        db,
        CertRunLogInput {
            cert_id: cert.id.as_str(),
            run_at: Utc::now(),
            status: "running",
            message: "acme: finalized, downloading certificate",
            expires_at: None,
        },
    )
    .await
    {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "acme: failed to insert run log (cert_id={}, status=running): {}",
                cert.id, e
            ),
        );
    }

    let mut fullchain_pem: Option<String> = None;
    for _ in 0..max_poll_count {
        match order.certificate().await {
            Ok(Some(pem)) => {
                fullchain_pem = Some(pem);
                break;
            }
            Ok(None) => {
                tokio::time::sleep(std::time::Duration::from_secs(poll_interval_sec)).await;
            }
            Err(e) => return Err(format!("acme certificate download failed: {}", e)),
        }
    }
    let fullchain_pem = fullchain_pem.ok_or_else(|| "acme certificate is not ready".to_string())?;
    let expires_at = parse_cert_expiry_from_pem(&fullchain_pem)?;

    if let Err(e) = insert_cert_run_log(
        db,
        CertRunLogInput {
            cert_id: cert.id.as_str(),
            run_at: Utc::now(),
            status: "running",
            message: "acme: certificate downloaded",
            expires_at: Some(expires_at),
        },
    )
    .await
    {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "acme: failed to insert run log (cert_id={}, status=running): {}",
                cert.id, e
            ),
        );
    }


    let cert_pem = match fullchain_pem.split_once("-----END CERTIFICATE-----") {
        Some((first, _)) => format!("{first}-----END CERTIFICATE-----\n"),
        None => fullchain_pem.clone(),
    };

    Ok(IssuedCertificateMaterial {
        cert_pem,
        fullchain_pem,
        cert_key_pem,
        expires_at,
        account_credentials_json,
    })
}

#[cfg(not(test))]
async fn create_acme_account(
    db: &DatabaseConnection,
    cert: &domain_certificate::Model,
    directory_url: &str,
    provider: Option<&domain_provider_account::Model>,
) -> Result<(acme::Account, String), String> {
    let contact_mailto = format!("mailto:{}", cert.account_email.trim());
    let contact = [contact_mailto.as_str()];
    let new_account = acme::NewAccount {
        contact: &contact,
        terms_of_service_agreed: true,
        only_return_existing: false,
    };

    let eab = if cert.ca_provider.trim().eq_ignore_ascii_case("zerossl") {
        Some(resolve_zerossl_external_account(db, cert, provider).await?)
    } else {
        None
    };
    let (account, creds) = acme::Account::create(&new_account, directory_url, eab.as_ref())
        .await
        .map_err(|e| format!("create acme account failed: {}", e))?;
    let creds_json = serde_json::to_string(&creds)
        .map_err(|e| format!("serialize account credentials failed: {}", e))?;
    Ok((account, creds_json))
}

#[cfg(not(test))]
async fn resolve_zerossl_external_account(
    db: &DatabaseConnection,
    cert: &domain_certificate::Model,
    provider: Option<&domain_provider_account::Model>,
) -> Result<acme::ExternalAccountKey, String> {


    if let Some((kid, hmac)) = read_zerossl_eab_pair_from_json(cert.dns_config_json.as_str()) {
        let key = decode_zerossl_eab_hmac_key(&hmac)?;
        return Ok(acme::ExternalAccountKey::new(kid, key.as_slice()));
    }

    if let Some(account_id) = read_zerossl_account_id_from_json(cert.dns_config_json.as_str()) {
        let row = crate::entities::domain_zerossl_account::Entity::find_by_id(account_id)
            .one(db)
            .await
            .map_err(|e| format!("load zerossl account failed: {}", e))?
            .ok_or_else(|| "zerossl_account_id does not exist".to_string())?;
        if !row.enabled {
            return Err("zerossl account is disabled".to_string());
        }
        let decrypted = crate::secret_crypto::decrypt_for_runtime(&row.eab_hmac_key_enc).await?;
        let key = decode_zerossl_eab_hmac_key(&decrypted)?;
        return Ok(acme::ExternalAccountKey::new(row.eab_kid, key.as_slice()));
    }

    if let Some(p) = provider
        && let Some((kid, hmac)) = read_zerossl_eab_pair_from_json(p.config_json.as_str())
    {
        let key = decode_zerossl_eab_hmac_key(&hmac)?;
        return Ok(acme::ExternalAccountKey::new(kid, key.as_slice()));
    }

    Err("zerossl requires EAB kid/hmac in dns_config_json or zerossl_account_id".to_string())
}

#[cfg(test)]
async fn issue_certificate(
    _db: &DatabaseConnection,
    _cert: &domain_certificate::Model,
    _provider: Option<&domain_provider_account::Model>,
) -> Result<IssuedCertificateMaterial, String> {
    let now = Utc::now();
    Ok(IssuedCertificateMaterial {
        cert_pem: "TEST-CERT".to_string(),
        fullchain_pem: "TEST-FULLCHAIN".to_string(),
        cert_key_pem: "TEST-KEY".to_string(),
        expires_at: now + Duration::days(90),
        account_credentials_json: None,
    })
}

pub async fn run_cert_now(db: &DatabaseConnection, id: &str) -> Result<AcmeRunResult, String> {
    let _permit = match try_acquire_cert_lock(id).await {
        Some(p) => p,
        None => {
            return Ok(AcmeRunResult {
                id: Arc::from(id),
                status: Arc::from("skipped_running"),
            });
        }
    };

    let model = domain_certificate::Entity::find_by_id(id.to_string())
        .one(db)
        .await
        .map_err(|e| format!("load certificate failed: {}", e))?
        .ok_or_else(|| "certificate not found".to_string())?;

    let now = Utc::now();
    let mut active_running = domain_certificate::ActiveModel {
        id: Set(model.id.to_owned()),
        ..Default::default()
    };
    active_running.last_status = Set(Some("running".to_string()));
    active_running.last_error = Set(None);
    active_running.updated_at = Set(now);
    if let Err(e) = active_running.update(db).await {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "acme: failed to mark certificate as running (cert_id={}): {}",
                model.id, e
            ),
        );
    }
    if let Err(e) = insert_cert_run_log(
        db,
        CertRunLogInput {
            cert_id: model.id.as_str(),
            run_at: now,
            status: "running",
            message: "acme run started",
            expires_at: None,
        },
    )
    .await
    {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "acme: failed to insert run log (cert_id={}, status=running): {}",
                model.id, e
            ),
        );
    }
    if let Err(e) = prune_cert_run_logs(db, model.id.as_str(), 100).await {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "acme: failed to prune run logs (cert_id={}): {}",
                model.id, e
            ),
        );
    }

    let challenge_type = model.challenge_type.trim().to_ascii_lowercase();
    let provider = if challenge_type == "dns01" {
        let provider_id = model
            .provider_account_id
            .as_ref()
            .ok_or_else(|| "provider_account_id is required for dns01 issuance".to_string())?;
        let provider = domain_provider_account::Entity::find_by_id(provider_id.to_string())
            .one(db)
            .await
            .map_err(|e| format!("load provider account failed: {}", e))?
            .ok_or_else(|| "provider account not found".to_string())?;
        if !provider.enabled {
            return Err("provider account is disabled".to_string());
        }
        Some(provider)
    } else {
        None
    };

    let issue_result = issue_certificate(db, &model, provider.as_ref()).await;
    match issue_result {
        Ok(issued) => {
            let now = Utc::now();
            let mut active = domain_certificate::ActiveModel {
                id: Set(model.id.to_owned()),
                ..Default::default()
            };
            active.last_status = Set(Some("success".to_string()));
            active.last_error = Set(None);
            active.last_issue_at = Set(Some(now));
            active.last_renew_at = Set(Some(now));
            active.expires_at = Set(Some(issued.expires_at));
            active.cert_pem = Set(Some(issued.cert_pem));
            active.fullchain_pem = Set(Some(issued.fullchain_pem));
            if let Some(creds_json) = issued.account_credentials_json.as_ref() {
                let encrypted_creds = crate::secret_crypto::encrypt_for_storage(creds_json).await?;
                active.account_key_pem_enc = Set(Some(encrypted_creds));
            }
            let encrypted_key =
                crate::secret_crypto::encrypt_for_storage(&issued.cert_key_pem).await?;
            active.cert_key_pem_enc = Set(Some(encrypted_key));
            active.updated_at = Set(now);
            active
                .update(db)
                .await
                .map_err(|e| format!("update certificate failed: {}", e))?;


            let msg = format!(
                "acme issued: ca_provider={}, challenge_type={}, expires_at={}",
                model.ca_provider, model.challenge_type, issued.expires_at
            );
            if let Err(e) = insert_cert_run_log(
                db,
                CertRunLogInput {
                    cert_id: model.id.as_str(),
                    run_at: now,
                    status: "success",
                    message: msg.as_str(),
                    expires_at: Some(issued.expires_at),
                },
            )
            .await
            {
                yh_console_log::yhlog(
                    "warn",
                    &format!(
                        "acme: failed to insert run log (cert_id={}, status=success): {}",
                        model.id, e
                    ),
                );
            }
            if let Err(e) = prune_cert_run_logs(db, model.id.as_str(), 100).await {
                yh_console_log::yhlog(
                    "warn",
                    &format!(
                        "acme: failed to prune run logs (cert_id={}): {}",
                        model.id, e
                    ),
                );
            }

            Ok(AcmeRunResult {
                id: Arc::from(model.id.as_str()),
                status: Arc::from("success"),
            })
        }
        Err(err) => {
            let persist_error = err.to_string();
            if let Err(e) = mark_cert_status(db, &model.id, "failed", Some(persist_error)).await {
                yh_console_log::yhlog(
                    "warn",
                    &format!(
                        "acme: failed to persist failed status (cert_id={}): {}",
                        model.id, e
                    ),
                );
            }

            let now = Utc::now();
            if let Err(e) = insert_cert_run_log(
                db,
                CertRunLogInput {
                    cert_id: model.id.as_str(),
                    run_at: now,
                    status: "failed",
                    message: err.as_str(),
                    expires_at: None,
                },
            )
            .await
            {
                yh_console_log::yhlog(
                    "warn",
                    &format!(
                        "acme: failed to insert run log (cert_id={}, status=failed): {}",
                        model.id, e
                    ),
                );
            }
            if let Err(e) = prune_cert_run_logs(db, model.id.as_str(), 100).await {
                yh_console_log::yhlog(
                    "warn",
                    &format!(
                        "acme: failed to prune run logs (cert_id={}): {}",
                        model.id, e
                    ),
                );
            }
            Err(err)
        }
    }
}

pub async fn run_renewal_check_now(
    db: &DatabaseConnection,
    renew_before_days: i64,
    force_update: bool,
) -> Result<Vec<AcmeRunResult>, String> {
    let now = Utc::now();


    let policy = match crate::config::get_externalize_net_config() {
        Some(cfg_arc) => {
            let cfg = cfg_arc.read().await;
            RenewalPolicy {
                renew_before_days,
                jitter_max_sec: yh_config_infra::config_require_clone!(
                    cfg.externalize_net.renew_jitter_max_sec,
                    "externalize_net",
                    "renew_jitter_max_sec"
                ),
                dynamic_ratio_divisor: yh_config_infra::config_require_clone!(
                    cfg.externalize_net.renew_dynamic_ratio_divisor,
                    "externalize_net",
                    "renew_dynamic_ratio_divisor"
                ),
                short_lifetime_days: yh_config_infra::config_require_clone!(
                    cfg.externalize_net.renew_short_lifetime_days,
                    "externalize_net",
                    "renew_short_lifetime_days"
                ),
                short_lifetime_divisor: yh_config_infra::config_require_clone!(
                    cfg.externalize_net.renew_short_lifetime_divisor,
                    "externalize_net",
                    "renew_short_lifetime_divisor"
                ),
            }
        }
        None => RenewalPolicy {
            renew_before_days,
            jitter_max_sec: 0,
            dynamic_ratio_divisor: 3,
            short_lifetime_days: 10,
            short_lifetime_divisor: 2,
        },
    };
    let rows = domain_certificate::Entity::find()
        .filter(domain_certificate::Column::Enabled.eq(true))
        .filter(domain_certificate::Column::AutoRenew.eq(true))
        .all(db)
        .await
        .map_err(|e| format!("list renewable certificates failed: {}", e))?;

    let mut results = Vec::with_capacity(rows.len());
    for row in rows {
        let decision = should_run_renewal_for_model(&row, now, policy, force_update);
        if !decision.should_run {
            if let Err(e) = mark_cert_status(db, &row.id, decision.status, None).await {
                yh_console_log::yhlog(
                    "warn",
                    &format!(
                        "acme: failed to persist renewal decision status (cert_id={}, status={}): {}",
                        row.id, decision.status, e
                    ),
                );
            }
            continue;
        }

        match run_cert_now(db, &row.id).await {
            Ok(result) => results.push(result),
            Err(err) => {
                if let Err(e) = mark_cert_status(db, &row.id, "failed", Some(err)).await {
                    yh_console_log::yhlog(
                        "warn",
                        &format!(
                            "acme: failed to persist failed status after renewal attempt (cert_id={}): {}",
                            row.id, e
                        ),
                    );
                }
            }
        }
    }

    Ok(results)
}

pub async fn plan_renewal_check_now(
    db: &DatabaseConnection,
    renew_before_days: i64,
    force_update: bool,
) -> Result<CertPlanResponse, String> {
    let now = Utc::now();

    let policy = match crate::config::get_externalize_net_config() {
        Some(cfg_arc) => {
            let cfg = cfg_arc.read().await;
            RenewalPolicy {
                renew_before_days,
                jitter_max_sec: yh_config_infra::config_require_clone!(
                    cfg.externalize_net.renew_jitter_max_sec,
                    "externalize_net",
                    "renew_jitter_max_sec"
                ),
                dynamic_ratio_divisor: yh_config_infra::config_require_clone!(
                    cfg.externalize_net.renew_dynamic_ratio_divisor,
                    "externalize_net",
                    "renew_dynamic_ratio_divisor"
                ),
                short_lifetime_days: yh_config_infra::config_require_clone!(
                    cfg.externalize_net.renew_short_lifetime_days,
                    "externalize_net",
                    "renew_short_lifetime_days"
                ),
                short_lifetime_divisor: yh_config_infra::config_require_clone!(
                    cfg.externalize_net.renew_short_lifetime_divisor,
                    "externalize_net",
                    "renew_short_lifetime_divisor"
                ),
            }
        }
        None => RenewalPolicy {
            renew_before_days,
            jitter_max_sec: 0,
            dynamic_ratio_divisor: 3,
            short_lifetime_days: 10,
            short_lifetime_divisor: 2,
        },
    };

    let rows = domain_certificate::Entity::find()
        .order_by_desc(domain_certificate::Column::UpdatedAt)
        .all(db)
        .await
        .map_err(|e| format!("list certificates failed: {}", e))?;

    let mut items: Vec<CertPlanItem> = Vec::with_capacity(rows.len());
    let mut need_renew = 0u64;
    let mut skipped = 0u64;

    for row in rows {
        let due_at = compute_due_at_any(&row, policy);
        let decision = should_run_renewal_for_model(&row, now, policy, force_update);
        let (action, reason) = if !row.enabled || !row.auto_renew {
            (
                "skipped".to_string(),
                "disabled or auto_renew=false".to_string(),
            )
        } else if force_update {
            ("renew".to_string(), "force_update".to_string())
        } else if row.expires_at.is_none() {
            ("renew".to_string(), "pending_initial_issue".to_string())
        } else if decision.should_run {
            ("renew".to_string(), "scheduled_due".to_string())
        } else {
            ("skipped".to_string(), "not_due".to_string())
        };

        if action == "renew" {
            need_renew += 1;
        } else {
            skipped += 1;
        }

        items.push(CertPlanItem {
            id: row.id,
            name: row.name,
            enabled: row.enabled,
            auto_renew: row.auto_renew,
            ca_provider: row.ca_provider,
            challenge_type: row.challenge_type,
            expires_at: row.expires_at,
            due_at,
            action,
            reason,
        });
    }

    Ok(CertPlanResponse {
        total: items.len() as u64,
        need_renew,
        skipped,
        items,
    })
}

pub async fn run_scheduled_renewal_check(
    db: &DatabaseConnection,
    renew_before_days: i64,
) -> Result<Vec<AcmeRunResult>, String> {
    run_renewal_check_now(db, renew_before_days, false).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::{domain_cert_run_log, domain_certificate, domain_provider_account};
    use crate::init_db;
    use chrono::{Duration, Utc};
    use sea_orm::{
        ActiveModelTrait, ActiveValue::Set, ColumnTrait, Database, EntityTrait, QueryFilter,
    };
    use x509_parser::prelude::FromDer;

    fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
        match result {
            Ok(v) => v,
            Err(e) => panic!("{}: {}", context, e),
        }
    }

    async fn setup_db() -> sea_orm::DatabaseConnection {
        let db = must_ok(
            Database::connect("sqlite::memory:").await,
            "in-memory sqlite should connect",
        );
        must_ok(init_db(&db).await, "init tables should succeed");
        db
    }

    async fn insert_provider(db: &DatabaseConnection, id: &str) {
        let now = Utc::now();
        let _ = must_ok(
            domain_provider_account::ActiveModel {
                id: Set(id.to_string()),
                name: Set("cloudflare-main".to_string()),
                provider_key: Set("cloudflare".to_string()),
                credential_json_enc: Set("{\"api_token\":\"token\"}".to_string()),
                config_json: Set("{}".to_string()),
                enabled: Set(true),
                created_at: Set(now),
                updated_at: Set(now),
            }
            .insert(db)
            .await,
            "insert provider should succeed",
        );
    }

    fn sample_cert(
        id: &str,
        enabled: bool,
        auto_renew: bool,
        expires_at: Option<chrono::DateTime<Utc>>,
    ) -> domain_certificate::ActiveModel {
        let now = Utc::now();
        domain_certificate::ActiveModel {
            id: Set(id.to_string()),
            name: Set(format!("cert-{}", id)),
            enabled: Set(enabled),
            auto_renew: Set(auto_renew),
            ca_provider: Set("letsencrypt".to_string()),
            challenge_type: Set("dns01".to_string()),
            domains_json: Set("[\"example.com\"]".to_string()),
            provider_account_id: Set(Some("provider-1".to_string())),
            dns_config_json: Set("{}".to_string()),
            account_email: Set("admin@example.com".to_string()),
            account_key_pem_enc: Set(None),
            cert_key_pem_enc: Set(None),
            cert_pem: Set(None),
            fullchain_pem: Set(None),
            export_path: Set(None),
            expires_at: Set(expires_at),
            last_issue_at: Set(None),
            last_renew_at: Set(None),
            last_status: Set(None),
            last_error: Set(None),
            created_at: Set(now),
            updated_at: Set(now),
        }
    }

    #[tokio::test]
    async fn run_cert_now_updates_status_and_material() {
        let db = setup_db().await;
        insert_provider(&db, "provider-1").await;
        let _ = must_ok(
            sample_cert("cert-1", true, true, None).insert(&db).await,
            "insert cert should succeed",
        );

        let result = must_ok(
            run_cert_now(&db, "cert-1").await,
            "run_cert_now should succeed",
        );
        assert_eq!(result.id.as_ref(), "cert-1");
        assert_eq!(result.status.as_ref(), "success");

        let saved = match must_ok(
            domain_certificate::Entity::find_by_id("cert-1".to_string())
                .one(&db)
                .await,
            "query should succeed",
        ) {
            Some(v) => v,
            None => panic!("cert should exist"),
        };
        assert_eq!(saved.last_status.as_deref(), Some("success"));
        assert!(saved.cert_pem.is_some());
        assert!(saved.fullchain_pem.is_some());
        assert!(saved.cert_key_pem_enc.is_some());
        assert!(saved.expires_at.is_some());

        let logs = must_ok(
            domain_cert_run_log::Entity::find()
                .filter(domain_cert_run_log::Column::CertId.eq("cert-1"))
                .all(&db)
                .await,
            "query cert logs should succeed",
        );
        assert!(logs.len() >= 2);
        assert!(logs.iter().any(|row| row.status.as_str() == "success"));
    }

    #[tokio::test]
    async fn scheduled_renewal_checks_filters_by_threshold_and_flags() {
        let db = setup_db().await;
        insert_provider(&db, "provider-1").await;
        let now = Utc::now();

        let _ = must_ok(
            sample_cert("due", true, true, Some(now + Duration::days(3)))
                .insert(&db)
                .await,
            "insert due cert should succeed",
        );
        let _ = must_ok(
            sample_cert("future", true, true, Some(now + Duration::days(30)))
                .insert(&db)
                .await,
            "insert future cert should succeed",
        );

        let result = must_ok(
            run_scheduled_renewal_check(&db, 7).await,
            "scheduled renewal should succeed",
        );
        assert_eq!(result.len(), 1);
        let first = match result.first() {
            Some(v) => v,
            None => panic!("scheduled renewal should return one result"),
        };
        assert_eq!(first.id.as_ref(), "due");
    }

    #[tokio::test]
    async fn force_update_ignores_expiry_days() {
        let db = setup_db().await;
        insert_provider(&db, "provider-1").await;
        let now = Utc::now();

        let _ = must_ok(
            sample_cert("future", true, true, Some(now + Duration::days(45)))
                .insert(&db)
                .await,
            "insert future cert should succeed",
        );

        let result = must_ok(
            run_renewal_check_now(&db, 7, true).await,
            "force renewal check should succeed",
        );
        assert_eq!(result.len(), 1);
        let first = match result.first() {
            Some(v) => v,
            None => panic!("force renewal should return one result"),
        };
        assert_eq!(first.id.as_ref(), "future");
    }

    #[tokio::test]
    async fn run_cert_now_http01_succeeds_without_provider_account() {
        let db = setup_db().await;
        let now = Utc::now();
        let _ = must_ok(
            domain_certificate::ActiveModel {
                id: Set("cert-http01".to_string()),
                name: Set("cert-http01".to_string()),
                enabled: Set(true),
                auto_renew: Set(true),
                ca_provider: Set("letsencrypt".to_string()),
                challenge_type: Set("http01".to_string()),
                domains_json: Set("[\"example.com\"]".to_string()),
                provider_account_id: Set(None),
                dns_config_json: Set("{\"webroot\":\"/tmp\"}".to_string()),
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

        let result = must_ok(
            run_cert_now(&db, "cert-http01").await,
            "http01 run_cert_now should succeed without provider",
        );
        assert_eq!(result.status.as_ref(), "success");
    }

    #[test]
    fn decision_skips_not_due_without_force() {
        let now = Utc::now();
        let model = domain_certificate::Model {
            id: "future".to_string(),
            name: "future".to_string(),
            enabled: true,
            auto_renew: true,
            ca_provider: "letsencrypt".to_string(),
            challenge_type: "dns01".to_string(),
            domains_json: "[\"example.com\"]".to_string(),
            provider_account_id: Some("provider-1".to_string()),
            dns_config_json: "{}".to_string(),
            account_email: "admin@example.com".to_string(),
            account_key_pem_enc: None,
            cert_key_pem_enc: None,
            cert_pem: None,
            fullchain_pem: None,
            export_path: None,
            expires_at: Some(now + Duration::days(90)),
            last_issue_at: None,
            last_renew_at: None,
            last_status: None,
            last_error: None,
            created_at: now,
            updated_at: now,
        };

        let policy = RenewalPolicy {
            renew_before_days: 7,
            jitter_max_sec: 0,
            dynamic_ratio_divisor: 3,
            short_lifetime_days: 10,
            short_lifetime_divisor: 2,
        };
        let decision = should_run_renewal_for_model(&model, now, policy, false);
        assert!(!decision.should_run);
        assert_eq!(decision.status, "skipped_not_due");
    }

    #[test]
    fn build_certificate_signing_request_includes_subject_and_all_dns_names() {
        let domains = vec![
            "acme-static-cicd-test.fileuni.nascore.eu.org".to_string(),
            "acme-proxy-cicd-test.fileuni.nascore.eu.org".to_string(),
        ];
        let (csr_der, cert_key_pem) = must_ok(
            build_certificate_signing_request(&domains),
            "csr build should succeed",
        );
        assert!(cert_key_pem.contains("BEGIN PRIVATE KEY"));

        let (rem, csr) = must_ok(
            x509_parser::certification_request::X509CertificationRequest::from_der(&csr_der),
            "csr parse should succeed",
        );
        assert!(rem.is_empty());

        let common_name = csr
            .certification_request_info
            .subject
            .iter()
            .flat_map(|rdn| rdn.iter())
            .find_map(|attr| attr.as_str().ok())
            .map(str::to_string);
        assert_eq!(common_name.as_deref(), Some(domains[0].as_str()));

        let mut san_names = Vec::new();
        for extension in csr
            .requested_extensions()
            .expect("csr requested extensions")
        {
            if let x509_parser::extensions::ParsedExtension::SubjectAlternativeName(san) = extension
            {
                for name in &san.general_names {
                    if let x509_parser::extensions::GeneralName::DNSName(value) = name {
                        san_names.push((*value).to_string());
                    }
                }
            }
        }
        assert_eq!(san_names, domains[1..].to_vec());
    }


}
