use crate::entities::{domain_ddns_entry, domain_ddns_run_log, domain_provider_account};
use crate::provider_executor::{self, DdnsUpdateRequest};
use chrono::Utc;
use once_cell::sync::OnceCell;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect,
};
use serde_json::Value;
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::{Mutex, OwnedSemaphorePermit, Semaphore};
use tokio::time::timeout;

#[derive(Debug, Clone)]
struct ProviderRuntimeStatus {
    provider_key: String,
    provider_enabled: bool,
    has_credential: bool,
    credential_ok: bool,
    credential_error: Option<String>,
}

use crate::types::DdnsRunResult;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct DdnsCheckResult {
    pub id: String,
    pub fqdn: String,
    pub ipv4_enabled: bool,
    pub ipv6_enabled: bool,
    pub desired_ipv4: Option<String>,
    pub desired_ipv6: Option<String>,
    pub dns_ipv4: Vec<String>,
    pub dns_ipv6: Vec<String>,
    pub dns_used_server: Option<String>,
    pub dns_error_ipv4: Option<String>,
    pub dns_error_ipv6: Option<String>,
    pub ip_changed_ipv4: bool,
    pub ip_changed_ipv6: bool,
    pub dns_mismatch_ipv4: bool,
    pub dns_mismatch_ipv6: bool,
    pub need_update_ipv4: bool,
    pub need_update_ipv6: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct DdnsPlanPayload {
    #[serde(default)]
    pub ids: Option<Vec<String>>,
    #[serde(default)]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct DdnsPlanItem {
    pub id: String,
    pub name: String,
    pub fqdn: String,
    pub enabled: bool,
    pub provider_account_id: String,
    pub provider_key: String,
    pub provider_enabled: bool,
    pub has_credential: bool,
    pub credential_ok: bool,
    pub credential_error: Option<String>,
    pub desired_ipv4: Option<String>,
    pub desired_ipv6: Option<String>,
    pub detect_error_v4: Option<String>,
    pub detect_error_v6: Option<String>,
    pub dns_ipv4: Vec<String>,
    pub dns_ipv6: Vec<String>,
    pub dns_used_server: Option<String>,
    pub dns_error_ipv4: Option<String>,
    pub dns_error_ipv6: Option<String>,
    pub ip_changed_ipv4: bool,
    pub ip_changed_ipv6: bool,
    pub dns_mismatch_ipv4: bool,
    pub dns_mismatch_ipv6: bool,
    pub need_update_ipv4: bool,
    pub need_update_ipv6: bool,
    pub action: String,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct DdnsPlanResponse {
    pub total: u64,
    pub need_update: u64,
    pub failed: u64,
    pub skipped: u64,
    pub items: Vec<DdnsPlanItem>,
}

static DDNS_LOCKS: OnceCell<Mutex<HashMap<String, Arc<Semaphore>>>> = OnceCell::new();

async fn try_acquire_ddns_lock(id: &str) -> Option<OwnedSemaphorePermit> {
    let map = DDNS_LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let sem = {
        let mut guard = map.lock().await;
        guard
            .entry(id.to_string())
            .or_insert_with(|| Arc::new(Semaphore::new(1)))
            .clone()
    };
    sem.try_acquire_owned().ok()
}

#[cfg(not(test))]
#[cfg(not(test))]
async fn resolve_dns_ips(
    client: &reqwest::Client,
    dns_servers: &[String],
    fqdn: &str,
    rr_type: &str,
) -> Result<(Vec<String>, String), String> {
    crate::dns_probe::resolve_first_success(client, dns_servers, fqdn, rr_type).await
}

#[cfg(test)]
async fn resolve_dns_ips(
    _client: &reqwest::Client,
    _dns_servers: &[String],
    _fqdn: &str,
    _rr_type: &str,
) -> Result<(Vec<String>, String), String> {
    Err("dns check disabled in tests".to_string())
}

fn parse_ip_for_family(raw: &str, family: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let ip: IpAddr = trimmed
        .parse()
        .map_err(|e| format!("invalid {} address '{}': {}", family, trimmed, e))?;
    match (family, ip) {
        ("ipv4", IpAddr::V4(_)) => Ok(trimmed.to_string()),
        ("ipv6", IpAddr::V6(_)) => Ok(trimmed.to_string()),
        _ => Err(format!(
            "address '{}' does not match {} family",
            trimmed, family
        )),
    }
}

async fn resolve_ip_from_source(
    source_json: &str,
    family: &str,
    previous: Option<&Arc<str>>,
    client: &reqwest::Client,
) -> Result<Option<Arc<str>>, String> {
    let value: Value = serde_json::from_str(source_json)
        .map_err(|e| format!("{} source json invalid: {}", family, e))?;
    let Some(obj) = value.as_object() else {
        return Err(format!("{} source json must be object", family));
    };

    if obj.is_empty() {
        return match previous {
            Some(v) => Ok(Some(Arc::clone(v))),
            None => Err(format!(
                "{} source json is empty and no last value to inherit",
                family
            )),
        };
    }

    let source_type = obj
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("static")
        .trim()
        .to_ascii_lowercase();
    match source_type.as_str() {
        "static" => {
            let raw = obj
                .get("value")
                .and_then(|v| v.as_str())
                .ok_or_else(|| format!("{} static source requires 'value'", family))?;
            Ok(Some(Arc::from(parse_ip_for_family(raw, family)?)))
        }
        "url" => {
            let urls_val = obj.get("urls").or_else(|| obj.get("url"));
            let urls: Vec<String> = match urls_val {
                Some(Value::Array(arr)) => arr
                    .iter()
                    .filter_map(|v| v.as_str())
                    .map(|s| s.to_string())
                    .collect(),
                Some(Value::String(s)) => s
                    .split([',', ';'])
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect(),
                _ => return Err(format!("{} url source requires 'url' or 'urls'", family)),
            };

            if urls.is_empty() {
                return Err(format!("{} url source: no valid urls provided", family));
            }

            let mut last_err = String::new();
            for url in urls {
                match client.get(&url).send().await {
                    Ok(resp) => {
                        if !resp.status().is_success() {
                            last_err = format!("last error from {}: status {}", url, resp.status());
                            continue;
                        }
                        if let Ok(body) = resp.text().await
                            && let Some(candidate) = body
                                .split(|c: char| c.is_ascii_whitespace() || c == ',' || c == ';')
                                .find(|s| !s.trim().is_empty())
                            && let Ok(valid_ip) = parse_ip_for_family(candidate, family)
                        {
                            return Ok(Some(Arc::from(valid_ip)));
                        }
                    }
                    Err(e) => {
                        last_err = format!("last error from {}: {}", url, e);
                    }
                }
            }
            Err(format!(
                "{} url source: all requests failed or returned invalid ip. {}",
                family, last_err
            ))
        }
        "interface" => {
            let if_name = obj
                .get("name")
                .or_else(|| obj.get("iface"))
                .and_then(|v| v.as_str())
                .ok_or_else(|| format!("{} interface source requires 'name'", family))?;
            let output = if family == "ipv4" {
                Command::new("ip")
                    .arg("-o")
                    .arg("-4")
                    .arg("addr")
                    .arg("show")
                    .arg("dev")
                    .arg(if_name)
                    .output()
                    .await
            } else {
                Command::new("ip")
                    .arg("-o")
                    .arg("-6")
                    .arg("addr")
                    .arg("show")
                    .arg("dev")
                    .arg(if_name)
                    .output()
                    .await
            }
            .map_err(|e| format!("{} interface source command failed: {}", family, e))?;
            if !output.status.success() {
                return Err(format!(
                    "{} interface source command failed with status {}",
                    family, output.status
                ));
            }
            let stdout = String::from_utf8_lossy(&output.stdout);
            let token = stdout
                .split_whitespace()
                .collect::<Vec<_>>()
                .windows(2)
                .find_map(|w| {
                    if let (Some(k), Some(v)) = (w.first(), w.get(1)) {
                        if *k == "inet" || *k == "inet6" {
                            Some(*v)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
                .ok_or_else(|| format!("{} interface source no inet field", family))?;
            let ip = match token.split('/').next() {
                Some(v) => v,
                None => token,
            };
            Ok(Some(Arc::from(parse_ip_for_family(ip, family)?)))
        }
        "command" => {
            let cfg_arc = crate::config::get_externalize_net_config()
                .ok_or_else(|| "externalize_net config manager is not initialized".to_string())?;
            let guard = cfg_arc.read().await;
            let allow = yh_config_infra::config_require_clone!(
                guard.externalize_net.allow_command_method,
                "externalize_net",
                "allow_command_method"
            );
            let allow_prefixes_data = yh_config_infra::config_require_slice!(
                guard.externalize_net.command_allow_prefixes,
                "externalize_net",
                "command_allow_prefixes"
            )
            .to_vec();
            let timeout_sec = yh_config_infra::config_require_clone!(
                guard.externalize_net.request_timeout_sec,
                "externalize_net",
                "request_timeout_sec"
            );
            let allow_prefixes = allow_prefixes_data;
            if !allow {
                return Err(
                    "command source is disabled by config allow_command_method=false".to_string(),
                );
            }
            let cmdline = obj
                .get("cmd")
                .or_else(|| obj.get("command"))
                .and_then(|v| v.as_str())
                .ok_or_else(|| format!("{} command source requires 'cmd'", family))?
                .trim()
                .to_string();
            if cmdline.is_empty() {
                return Err(format!("{} command source cmd is empty", family));
            }
            let allowed = allow_prefixes
                .iter()
                .any(|prefix| cmdline.starts_with(prefix));
            if !allowed {
                return Err(format!("{} command source cmd is not in allowlist", family));
            }
            let output = timeout(
                Duration::from_secs(timeout_sec),
                Command::new("sh").arg("-c").arg(&cmdline).output(),
            )
            .await
            .map_err(|_| format!("{} command source timed out", family))?
            .map_err(|e| format!("{} command source run failed: {}", family, e))?;
            if !output.status.success() {
                return Err(format!(
                    "{} command source failed with status {}",
                    family, output.status
                ));
            }
            let stdout = String::from_utf8_lossy(&output.stdout);
            let candidate = stdout
                .split(|c: char| c.is_ascii_whitespace() || c == ',' || c == ';')
                .find(|s| !s.trim().is_empty())
                .ok_or_else(|| format!("{} command source output is empty", family))?;
            Ok(Some(Arc::from(parse_ip_for_family(candidate, family)?)))
        }
        "inherit_last" => Ok(previous.cloned()),
        other => Err(format!("unsupported {} source type: {}", family, other)),
    }
}

async fn build_source_http_client() -> Result<reqwest::Client, String> {
    let cfg_arc = crate::config::get_externalize_net_config()
        .ok_or_else(|| "externalize_net config manager is not initialized".to_string())?;
    let guard = cfg_arc.read().await;
    let request_timeout_sec = yh_config_infra::config_require_clone!(
        guard.externalize_net.request_timeout_sec,
        "externalize_net",
        "request_timeout_sec"
    );
    let allow_insecure_tls = yh_config_infra::config_require_clone!(
        guard.externalize_net.allow_insecure_tls,
        "externalize_net",
        "allow_insecure_tls"
    );

    crate::ensure_tls_crypto_provider()?;
    reqwest::Client::builder()
        .danger_accept_invalid_certs(allow_insecure_tls)
        .timeout(Duration::from_secs(request_timeout_sec))
        .build()
        .map_err(|e| format!("build ddns source http client failed: {}", e))
}

async fn run_entry_model(
    db: &DatabaseConnection,
    model: &domain_ddns_entry::Model,
) -> Result<DdnsRunResult, String> {
    let provider = domain_provider_account::Entity::find_by_id(model.provider_account_id.as_str())
        .one(db)
        .await
        .map_err(|e| format!("load provider account failed: {}", e))?
        .ok_or_else(|| "provider account not found".to_string())?;

    let client = build_source_http_client().await?;

    let last_ipv4_arc = model.last_ipv4.as_ref().map(|s| Arc::from(s.as_str()));
    let last_ipv6_arc = model.last_ipv6.as_ref().map(|s| Arc::from(s.as_str()));

    let next_ipv4 = if model.ipv4_enabled {
        resolve_ip_from_source(
            &model.ipv4_source_json,
            "ipv4",
            last_ipv4_arc.as_ref(),
            &client,
        )
        .await?
    } else {
        None
    };
    let next_ipv6 = if model.ipv6_enabled {
        resolve_ip_from_source(
            &model.ipv6_source_json,
            "ipv6",
            last_ipv6_arc.as_ref(),
            &client,
        )
        .await?
    } else {
        None
    };

    let have_v4 = model.ipv4_enabled && next_ipv4.is_some();
    let have_v6 = model.ipv6_enabled && next_ipv6.is_some();

    let cfg_arc = crate::config::get_externalize_net_config()
        .ok_or_else(|| "externalize_net config manager is not initialized".to_string())?;
    let guard = cfg_arc.read().await;
    let dns_servers = yh_config_infra::config_require_slice!(
        guard.externalize_net.dns_servers,
        "externalize_net",
        "dns_servers"
    )
    .to_vec();


    let mut dns_v4: Vec<String> = Vec::new();
    let mut dns_v6: Vec<String> = Vec::new();
    let mut dns_err_v4: Option<String> = None;
    let mut dns_err_v6: Option<String> = None;
    let mut dns_used_server: Option<String> = None;

    if have_v4 {
        match resolve_dns_ips(&client, &dns_servers, &model.fqdn, "A").await {
            Ok((values, used)) => {
                dns_used_server = Some(used);
                dns_v4 = values;
            }
            Err(e) => dns_err_v4 = Some(e),
        }
    }
    if have_v6 {
        match resolve_dns_ips(&client, &dns_servers, &model.fqdn, "AAAA").await {
            Ok((values, used)) => {
                if dns_used_server.is_none() {
                    dns_used_server = Some(used);
                }
                dns_v6 = values;
            }
            Err(e) => dns_err_v6 = Some(e),
        }
    }

    if have_v4 || have_v6 {
        let msg = format!(
            "dns check: server={}; v4={:?}{}; v6={:?}{}",
            dns_used_server.as_deref().unwrap_or("unknown"),
            dns_v4,
            dns_err_v4
                .as_deref()
                .map(|e| format!(" (err={})", e))
                .unwrap_or_default(),
            dns_v6,
            dns_err_v6
                .as_deref()
                .map(|e| format!(" (err={})", e))
                .unwrap_or_default(),
        );
        if let Err(e) = insert_ddns_run_log(
            db,
            DdnsRunLogInput {
                ddns_entry_id: model.id.as_str(),
                provider_key: provider.provider_key.as_str(),
                run_at: Utc::now(),
                status: "running",
                message: msg.as_str(),
                ipv4: next_ipv4.as_deref(),
                ipv6: next_ipv6.as_deref(),
            },
        )
        .await
        {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "ddns: failed to insert running log for entry_id={}: {}",
                    model.id, e
                ),
            );
        }
        if let Err(e) = prune_ddns_run_logs(db, model.id.as_str(), 100).await {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "ddns: failed to prune run logs for entry_id={}: {}",
                    model.id, e
                ),
            );
        }
    }

    let desired_v4: Option<&str> = next_ipv4.as_deref();
    let desired_v6: Option<&str> = next_ipv6.as_deref();
    let dns_has_v4 = desired_v4.is_some_and(|want| dns_v4.iter().any(|v| v.trim() == want));
    let dns_has_v6 = desired_v6.is_some_and(|want| dns_v6.iter().any(|v| v.trim() == want));
    let dns_ok_v4 = have_v4 && dns_err_v4.is_none();
    let dns_ok_v6 = have_v6 && dns_err_v6.is_none();
    let dns_need_update_v4 = have_v4 && dns_ok_v4 && !dns_has_v4;
    let dns_need_update_v6 = have_v6 && dns_ok_v6 && !dns_has_v6;

    let need_update_v4 = have_v4
        && (model.force_update
            || (next_ipv4.as_ref().map(|s| s.as_ref()) != model.last_ipv4.as_deref())
            || dns_need_update_v4);
    let need_update_v6 = have_v6
        && (model.force_update
            || (next_ipv6.as_ref().map(|s| s.as_ref()) != model.last_ipv6.as_deref())
            || dns_need_update_v6);

    let mut active = domain_ddns_entry::ActiveModel {
        id: Set(model.id.to_owned()),
        ..Default::default()
    };

    let mut result_status: Arc<str> = Arc::from("noop");
    let result_message: String;
    if need_update_v4 || need_update_v6 {
        let request = DdnsUpdateRequest {
            zone: &model.zone,
            host: &model.host,
            fqdn: &model.fqdn,
            ttl: model.ttl,
            proxied: model.proxied,
            ipv4: next_ipv4.as_deref(),
            ipv6: next_ipv6.as_deref(),
            webhook_json: &model.webhook_json,
        };

        let exec_result = provider_executor::execute_ddns_update(
            &provider.provider_key,
            &provider.credential_json_enc,
            &provider.config_json,
            &request,
        )
        .await?;

        let normalized: Arc<str> = Arc::from(exec_result.status.to_ascii_lowercase());
        result_status = Arc::clone(&normalized);
        result_message = exec_result.message;
        active.last_status = Set(Some(normalized.to_string()));
        active.last_error = Set(None);
    } else {
        active.last_status = Set(Some("noop".to_string()));
        active.last_error = Set(None);
        result_message =
            "noop: ip unchanged and dns matches (or dns check unavailable)".to_string();
    }

    if model.ipv4_enabled {
        active.last_ipv4 = Set(next_ipv4.as_ref().map(|s| s.to_string()).or_else(|| {
            model
                .last_ipv4
                .as_ref()
                .map(std::string::ToString::to_string)
        }));
    }
    if model.ipv6_enabled {
        active.last_ipv6 = Set(next_ipv6.as_ref().map(|s| s.to_string()).or_else(|| {
            model
                .last_ipv6
                .as_ref()
                .map(std::string::ToString::to_string)
        }));
    }
    let now = Utc::now();
    active.last_run_at = Set(Some(now));
    active.updated_at = Set(now);
    active
        .update(db)
        .await
        .map_err(|e| format!("update ddns entry status failed: {}", e))?;


    if let Err(e) = insert_ddns_run_log(
        db,
        DdnsRunLogInput {
            ddns_entry_id: model.id.as_str(),
            provider_key: provider.provider_key.as_str(),
            run_at: now,
            status: result_status.as_ref(),
            message: &result_message,
            ipv4: next_ipv4.as_deref(),
            ipv6: next_ipv6.as_deref(),
        },
    )
    .await
    {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "ddns: failed to insert run log for entry_id={}: {}",
                model.id, e
            ),
        );
    }
    if let Err(e) = prune_ddns_run_logs(db, model.id.as_str(), 100).await {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "ddns: failed to prune run logs for entry_id={}: {}",
                model.id, e
            ),
        );
    }

    Ok(DdnsRunResult {
        id: Arc::from(model.id.as_str()),
        status: result_status,
    })
}

struct DdnsRunLogInput<'a> {
    ddns_entry_id: &'a str,
    provider_key: &'a str,
    run_at: chrono::DateTime<chrono::Utc>,
    status: &'a str,
    message: &'a str,
    ipv4: Option<&'a str>,
    ipv6: Option<&'a str>,
}

async fn insert_ddns_run_log(
    db: &DatabaseConnection,
    input: DdnsRunLogInput<'_>,
) -> Result<(), String> {
    let model = domain_ddns_run_log::ActiveModel {
        id: Set(uuid::Uuid::now_v7().to_string()),
        ddns_entry_id: Set(input.ddns_entry_id.to_string()),
        run_at: Set(input.run_at),
        status: Set(input.status.to_string()),
        provider_key: Set(input.provider_key.to_string()),
        message: Set(input.message.to_string()),
        ipv4: Set(input.ipv4.map(|s| s.to_string())),
        ipv6: Set(input.ipv6.map(|s| s.to_string())),
    };
    model
        .insert(db)
        .await
        .map(|_| ())
        .map_err(|e| format!("insert ddns run log failed: {}", e))
}

async fn prune_ddns_run_logs(
    db: &DatabaseConnection,
    ddns_entry_id: &str,
    keep: u64,
) -> Result<(), String> {
    if keep == 0 {
        return Ok(());
    }

    let total = domain_ddns_run_log::Entity::find()
        .filter(domain_ddns_run_log::Column::DdnsEntryId.eq(ddns_entry_id))
        .count(db)
        .await
        .map_err(|e| format!("count ddns run logs failed: {}", e))?;
    if total <= keep {
        return Ok(());
    }

    let mut remaining = total - keep;
    while remaining > 0 {
        let batch = remaining.min(500);
        let rows = domain_ddns_run_log::Entity::find()
            .filter(domain_ddns_run_log::Column::DdnsEntryId.eq(ddns_entry_id))

            .order_by_asc(domain_ddns_run_log::Column::RunAt)
            .order_by_asc(domain_ddns_run_log::Column::Id)
            .limit(batch)
            .all(db)
            .await
            .map_err(|e| format!("list ddns run logs failed: {}", e))?;
        if rows.is_empty() {
            return Ok(());
        }
        let ids: Vec<String> = rows.into_iter().map(|r| r.id).collect();
        let deleted = ids.len() as u64;
        domain_ddns_run_log::Entity::delete_many()
            .filter(domain_ddns_run_log::Column::Id.is_in(ids))
            .exec(db)
            .await
            .map_err(|e| format!("delete ddns run logs failed: {}", e))?;
        remaining = remaining.saturating_sub(deleted);
    }
    Ok(())
}

pub async fn run_entry_now(db: &DatabaseConnection, id: &str) -> Result<DdnsRunResult, String> {
    let _permit = match try_acquire_ddns_lock(id).await {
        Some(p) => p,
        None => {
            return Ok(DdnsRunResult {
                id: Arc::from(id),
                status: Arc::from("skipped_running"),
            });
        }
    };

    let model = domain_ddns_entry::Entity::find_by_id(id.to_string())
        .one(db)
        .await
        .map_err(|e| format!("load ddns entry failed: {}", e))?
        .ok_or_else(|| "ddns entry not found".to_string())?;


    let now = Utc::now();
    let mut active_running = domain_ddns_entry::ActiveModel {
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
                "ddns: failed to mark entry as running (entry_id={}): {}",
                model.id, e
            ),
        );
    }
    if let Err(e) = insert_ddns_run_log(
        db,
        DdnsRunLogInput {
            ddns_entry_id: model.id.as_str(),
            provider_key: "system",
            run_at: now,
            status: "running",
            message: "ddns run started",
            ipv4: None,
            ipv6: None,
        },
    )
    .await
    {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "ddns: failed to insert running log for entry_id={}: {}",
                model.id, e
            ),
        );
    }
    if let Err(e) = prune_ddns_run_logs(db, model.id.as_str(), 100).await {
        yh_console_log::yhlog(
            "warn",
            &format!(
                "ddns: failed to prune run logs for entry_id={}: {}",
                model.id, e
            ),
        );
    }

    match run_entry_model(db, &model).await {
        Ok(result) => Ok(result),
        Err(err) => {
            let mut active = domain_ddns_entry::ActiveModel {
                id: Set(model.id.to_owned()),
                ..Default::default()
            };
            let now = Utc::now();
            active.last_status = Set(Some("failed".to_string()));
            let persist_error = err.to_string();
            active.last_error = Set(Some(persist_error));
            active.last_run_at = Set(Some(now));
            active.updated_at = Set(now);
            if let Err(e) = active.update(db).await {
                yh_console_log::yhlog(
                    "warn",
                    &format!(
                        "ddns: failed to persist failed status (entry_id={}): {}",
                        model.id, e
                    ),
                );
            }


            let provider_key = match domain_provider_account::Entity::find_by_id(
                model.provider_account_id.as_str(),
            )
            .one(db)
            .await
            {
                Ok(Some(p)) => p.provider_key,
                Ok(None) => {
                    yh_console_log::yhlog(
                        "warn",
                        &format!(
                            "ddns: provider account not found while logging failure (entry_id={}, provider_account_id={})",
                            model.id, model.provider_account_id
                        ),
                    );
                    "unknown".to_string()
                }
                Err(e) => {
                    yh_console_log::yhlog(
                        "warn",
                        &format!(
                            "ddns: failed to load provider account while logging failure (entry_id={}, provider_account_id={}): {}",
                            model.id, model.provider_account_id, e
                        ),
                    );
                    "unknown".to_string()
                }
            };

            if let Err(e) = insert_ddns_run_log(
                db,
                DdnsRunLogInput {
                    ddns_entry_id: model.id.as_str(),
                    provider_key: provider_key.as_str(),
                    run_at: now,
                    status: "failed",
                    message: err.as_str(),
                    ipv4: None,
                    ipv6: None,
                },
            )
            .await
            {
                yh_console_log::yhlog(
                    "warn",
                    &format!(
                        "ddns: failed to insert failure log for entry_id={}: {}",
                        model.id, e
                    ),
                );
            }
            if let Err(e) = prune_ddns_run_logs(db, model.id.as_str(), 100).await {
                yh_console_log::yhlog(
                    "warn",
                    &format!(
                        "ddns: failed to prune run logs for entry_id={}: {}",
                        model.id, e
                    ),
                );
            }
            Err(err)
        }
    }
}

pub async fn run_all_now(db: &DatabaseConnection) -> Result<Vec<DdnsRunResult>, String> {
    let rows = domain_ddns_entry::Entity::find()
        .filter(domain_ddns_entry::Column::Enabled.eq(true))
        .all(db)
        .await
        .map_err(|e| format!("list ddns entries failed: {}", e))?;

    let mut results = Vec::with_capacity(rows.len());
    for row in rows {
        let _permit = match try_acquire_ddns_lock(row.id.as_str()).await {
            Some(p) => p,
            None => {
                results.push(DdnsRunResult {
                    id: Arc::from(row.id.as_str()),
                    status: Arc::from("skipped_running"),
                });
                continue;
            }
        };


        let now = Utc::now();
        let mut active_running = domain_ddns_entry::ActiveModel {
            id: Set(row.id.to_owned()),
            ..Default::default()
        };
        active_running.last_status = Set(Some("running".to_string()));
        active_running.last_error = Set(None);
        active_running.updated_at = Set(now);
        if let Err(e) = active_running.update(db).await {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "ddns: failed to mark entry as running (entry_id={}): {}",
                    row.id, e
                ),
            );
        }
        if let Err(e) = insert_ddns_run_log(
            db,
            DdnsRunLogInput {
                ddns_entry_id: row.id.as_str(),
                provider_key: "system",
                run_at: now,
                status: "running",
                message: "ddns run started (run-all)",
                ipv4: None,
                ipv6: None,
            },
        )
        .await
        {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "ddns: failed to insert running log for entry_id={}: {}",
                    row.id, e
                ),
            );
        }
        if let Err(e) = prune_ddns_run_logs(db, row.id.as_str(), 100).await {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "ddns: failed to prune run logs for entry_id={}: {}",
                    row.id, e
                ),
            );
        }

        match run_entry_model(db, &row).await {
            Ok(result) => results.push(result),
            Err(err) => {
                let id: Arc<str> = Arc::from(row.id.as_str());
                let mut active = domain_ddns_entry::ActiveModel {
                    id: Set(row.id.to_owned()),
                    ..Default::default()
                };
                let now = Utc::now();
                active.last_status = Set(Some("failed".to_string()));
                active.last_error = Set(Some(err));
                active.last_run_at = Set(Some(now));
                active.updated_at = Set(now);
                if let Err(e) = active.update(db).await {
                    yh_console_log::yhlog(
                        "warn",
                        &format!(
                            "ddns: failed to persist failed status (entry_id={}): {}",
                            row.id, e
                        ),
                    );
                }
                results.push(DdnsRunResult {
                    id,
                    status: Arc::from("failed"),
                });
            }
        }
    }
    Ok(results)
}

pub async fn check_entry_now(db: &DatabaseConnection, id: &str) -> Result<DdnsCheckResult, String> {
    let model = domain_ddns_entry::Entity::find_by_id(id.to_string())
        .one(db)
        .await
        .map_err(|e| format!("load ddns entry failed: {}", e))?
        .ok_or_else(|| "ddns entry not found".to_string())?;

    let cfg_arc = crate::config::get_externalize_net_config()
        .ok_or_else(|| "externalize_net config manager is not initialized".to_string())?;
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
    .await?;

    let last_ipv4_arc: Option<Arc<str>> = model.last_ipv4.as_deref().map(Arc::from);
    let last_ipv6_arc: Option<Arc<str>> = model.last_ipv6.as_deref().map(Arc::from);
    let desired_ipv4 = if model.ipv4_enabled {
        resolve_ip_from_source(
            &model.ipv4_source_json,
            "ipv4",
            last_ipv4_arc.as_ref(),
            &client,
        )
        .await?
    } else {
        None
    };
    let desired_ipv6 = if model.ipv6_enabled {
        resolve_ip_from_source(
            &model.ipv6_source_json,
            "ipv6",
            last_ipv6_arc.as_ref(),
            &client,
        )
        .await?
    } else {
        None
    };

    let mut dns_ipv4 = Vec::new();
    let mut dns_ipv6 = Vec::new();
    let mut dns_error_ipv4: Option<String> = None;
    let mut dns_error_ipv6: Option<String> = None;
    let mut dns_used_server: Option<String> = None;

    if model.ipv4_enabled && desired_ipv4.is_some() {
        match resolve_dns_ips(&client, &dns_servers, &model.fqdn, "A").await {
            Ok((values, used)) => {
                dns_used_server = Some(used);
                dns_ipv4 = values;
            }
            Err(e) => dns_error_ipv4 = Some(e),
        }
    }
    if model.ipv6_enabled && desired_ipv6.is_some() {
        match resolve_dns_ips(&client, &dns_servers, &model.fqdn, "AAAA").await {
            Ok((values, used)) => {
                if dns_used_server.is_none() {
                    dns_used_server = Some(used);
                }
                dns_ipv6 = values;
            }
            Err(e) => dns_error_ipv6 = Some(e),
        }
    }

    let desired_v4: Option<&str> = desired_ipv4.as_deref();
    let desired_v6: Option<&str> = desired_ipv6.as_deref();
    let dns_has_v4 = desired_v4.is_some_and(|want| dns_ipv4.iter().any(|v| v.trim() == want));
    let dns_has_v6 = desired_v6.is_some_and(|want| dns_ipv6.iter().any(|v| v.trim() == want));

    let ip_changed_ipv4 = desired_v4.is_some() && (model.last_ipv4.as_deref() != desired_v4);
    let ip_changed_ipv6 = desired_v6.is_some() && (model.last_ipv6.as_deref() != desired_v6);

    let dns_mismatch_ipv4 =
        model.ipv4_enabled && desired_v4.is_some() && dns_error_ipv4.is_none() && !dns_has_v4;
    let dns_mismatch_ipv6 =
        model.ipv6_enabled && desired_v6.is_some() && dns_error_ipv6.is_none() && !dns_has_v6;

    let need_update_ipv4 = model.ipv4_enabled
        && desired_v4.is_some()
        && (model.force_update || ip_changed_ipv4 || dns_mismatch_ipv4);
    let need_update_ipv6 = model.ipv6_enabled
        && desired_v6.is_some()
        && (model.force_update || ip_changed_ipv6 || dns_mismatch_ipv6);

    Ok(DdnsCheckResult {
        id: model.id,
        fqdn: model.fqdn,
        ipv4_enabled: model.ipv4_enabled,
        ipv6_enabled: model.ipv6_enabled,
        desired_ipv4: desired_v4.map(str::to_string),
        desired_ipv6: desired_v6.map(str::to_string),
        dns_ipv4,
        dns_ipv6,
        dns_used_server,
        dns_error_ipv4,
        dns_error_ipv6,
        ip_changed_ipv4,
        ip_changed_ipv6,
        dns_mismatch_ipv4,
        dns_mismatch_ipv6,
        need_update_ipv4,
        need_update_ipv6,
    })
}

pub async fn inspect_entry_now(
    db: &DatabaseConnection,
    id: &str,
) -> Result<crate::types::DdnsEntryInspectResult, String> {
    let model = domain_ddns_entry::Entity::find_by_id(id.to_string())
        .one(db)
        .await
        .map_err(|e| format!("load ddns entry failed: {}", e))?
        .ok_or_else(|| "ddns entry not found".to_string())?;

    let client = build_source_http_client().await?;

    let last_ipv4_arc: Option<Arc<str>> = model.last_ipv4.as_deref().map(Arc::from);
    let last_ipv6_arc: Option<Arc<str>> = model.last_ipv6.as_deref().map(Arc::from);

    let mut detected_ipv4: Option<Arc<str>> = None;
    let mut detect_error_v4: Option<String> = None;
    let mut detected_ipv6: Option<Arc<str>> = None;
    let mut detect_error_v6: Option<String> = None;

    if model.ipv4_enabled {
        match resolve_ip_from_source(
            &model.ipv4_source_json,
            "ipv4",
            last_ipv4_arc.as_ref(),
            &client,
        )
        .await
        {
            Ok(v) => detected_ipv4 = v,
            Err(e) => detect_error_v4 = Some(e),
        }
    }
    if model.ipv6_enabled {
        match resolve_ip_from_source(
            &model.ipv6_source_json,
            "ipv6",
            last_ipv6_arc.as_ref(),
            &client,
        )
        .await
        {
            Ok(v) => detected_ipv6 = v,
            Err(e) => detect_error_v6 = Some(e),
        }
    }

    let cfg_arc = crate::config::get_externalize_net_config()
        .ok_or_else(|| "externalize_net config manager is not initialized".to_string())?;
    let guard = cfg_arc.read().await;
    let dns_servers = yh_config_infra::config_require_slice!(
        guard.externalize_net.dns_servers,
        "externalize_net",
        "dns_servers"
    )
    .to_vec();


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
    let doh_client = crate::dns_probe::build_http_client(&crate::dns_probe::DnsProbeConfig {
        allow_insecure_tls,
        timeout_sec,
    })
    .await?;

    let mut dns_v4: Vec<Arc<str>> = Vec::new();
    let mut dns_v6: Vec<Arc<str>> = Vec::new();
    let mut dns_error_v4: Option<String> = None;
    let mut dns_error_v6: Option<String> = None;
    let mut dns_used_server: Option<Arc<str>> = None;

    if model.ipv4_enabled && detected_ipv4.is_some() {
        match resolve_dns_ips(&doh_client, &dns_servers, &model.fqdn, "A").await {
            Ok((values, used)) => {
                dns_used_server = Some(Arc::from(used.as_str()));
                dns_v4 = values.into_iter().map(Arc::from).collect();
            }
            Err(e) => dns_error_v4 = Some(e),
        }
    }
    if model.ipv6_enabled && detected_ipv6.is_some() {
        match resolve_dns_ips(&doh_client, &dns_servers, &model.fqdn, "AAAA").await {
            Ok((values, used)) => {
                if dns_used_server.is_none() {
                    dns_used_server = Some(Arc::from(used.as_str()));
                }
                dns_v6 = values.into_iter().map(Arc::from).collect();
            }
            Err(e) => dns_error_v6 = Some(e),
        }
    }

    let desired_v4: Option<&str> = detected_ipv4.as_deref();
    let desired_v6: Option<&str> = detected_ipv6.as_deref();
    let dns_has_v4 = desired_v4.is_some_and(|want| dns_v4.iter().any(|v| v.as_ref() == want));
    let dns_has_v6 = desired_v6.is_some_and(|want| dns_v6.iter().any(|v| v.as_ref() == want));

    let need_update_v4 = model.ipv4_enabled
        && desired_v4.is_some()
        && (model.force_update
            || (model.last_ipv4.as_deref() != desired_v4)
            || (dns_error_v4.is_none() && !dns_has_v4));
    let need_update_v6 = model.ipv6_enabled
        && desired_v6.is_some()
        && (model.force_update
            || (model.last_ipv6.as_deref() != desired_v6)
            || (dns_error_v6.is_none() && !dns_has_v6));

    Ok(crate::types::DdnsEntryInspectResult {
        id: Arc::from(model.id.as_str()),
        fqdn: Arc::from(model.fqdn.as_str()),
        ipv4_enabled: model.ipv4_enabled,
        ipv6_enabled: model.ipv6_enabled,
        detected_ipv4,
        detect_error_v4,
        detected_ipv6,
        detect_error_v6,
        last_ipv4: model.last_ipv4.as_deref().map(Arc::from),
        last_ipv6: model.last_ipv6.as_deref().map(Arc::from),
        dns_ipv4: dns_v4,
        dns_error_v4,
        dns_ipv6: dns_v6,
        dns_error_v6,
        dns_used_server,
        need_update_v4,
        need_update_v6,
        last_status: model.last_status,
        last_error: model.last_error,
        last_run_at: model.last_run_at,
    })
}

pub async fn plan_entries(
    db: &DatabaseConnection,
    payload: DdnsPlanPayload,
) -> Result<DdnsPlanResponse, String> {
    let limit = payload.limit.unwrap_or(200).clamp(1, 500) as u64;

    let mut query =
        domain_ddns_entry::Entity::find().order_by_desc(domain_ddns_entry::Column::UpdatedAt);
    if let Some(ids) = payload.ids.as_ref() {
        let ids = ids
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        if !ids.is_empty() {
            query = domain_ddns_entry::Entity::find()
                .filter(domain_ddns_entry::Column::Id.is_in(ids))
                .order_by_desc(domain_ddns_entry::Column::UpdatedAt);
        }
    }
    let rows = query
        .limit(limit)
        .all(db)
        .await
        .map_err(|e| format!("list ddns entries failed: {}", e))?;


    let provider_ids = rows
        .iter()
        .map(|r| r.provider_account_id.as_str())
        .collect::<std::collections::HashSet<_>>();
    let provider_rows = domain_provider_account::Entity::find()
        .filter(
            domain_provider_account::Column::Id.is_in(
                provider_ids
                    .into_iter()
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>(),
            ),
        )
        .all(db)
        .await
        .map_err(|e| format!("list provider accounts failed: {}", e))?;
    let mut provider_map: std::collections::HashMap<String, domain_provider_account::Model> =
        std::collections::HashMap::new();
    for p in provider_rows {
        provider_map.insert(p.id.clone(), p);
    }


    let source_client = build_source_http_client().await?;

    let cfg_arc = crate::config::get_externalize_net_config()
        .ok_or_else(|| "externalize_net config manager is not initialized".to_string())?;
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
    let doh_client = crate::dns_probe::build_http_client(&crate::dns_probe::DnsProbeConfig {
        allow_insecure_tls,
        timeout_sec,
    })
    .await?;


    let mut provider_status_map: std::collections::HashMap<String, ProviderRuntimeStatus> =
        std::collections::HashMap::new();

    let mut items: Vec<DdnsPlanItem> = Vec::new();
    let mut count_need_update = 0u64;
    let mut count_failed = 0u64;
    let mut count_skipped = 0u64;

    for row in rows {
        let provider = provider_map.get(row.provider_account_id.as_str());
        let mut reasons: Vec<String> = Vec::new();

        let (provider_key, provider_enabled, has_credential, credential_ok, credential_error) =
            if let Some(p) = provider {
                if let Some(st) = provider_status_map.get(p.id.as_str()) {
                    (
                        st.provider_key.clone(),
                        st.provider_enabled,
                        st.has_credential,
                        st.credential_ok,
                        st.credential_error.clone(),
                    )
                } else {
                    let has_credential = !p.credential_json_enc.trim().is_empty();
                    let mut credential_ok = false;
                    let mut credential_error: Option<String> = None;
                    if !has_credential {
                        credential_error = Some("missing credentials".to_string());
                    } else {
                        match crate::secret_crypto::decrypt_for_runtime(
                            p.credential_json_enc.as_str(),
                        )
                        .await
                        {
                            Ok(decrypted) => {
                                match crate::provider_executor::validate_provider_auth(
                                    p.provider_key.as_str(),
                                    decrypted.as_str(),
                                    p.config_json.as_str(),
                                ) {
                                    Ok(()) => credential_ok = true,
                                    Err(e) => credential_error = Some(e),
                                }
                            }
                            Err(e) => credential_error = Some(e),
                        }
                    }
                    provider_status_map.insert(
                        p.id.clone(),
                        ProviderRuntimeStatus {
                            provider_key: p.provider_key.clone(),
                            provider_enabled: p.enabled,
                            has_credential,
                            credential_ok,
                            credential_error: credential_error.clone(),
                        },
                    );
                    (
                        p.provider_key.clone(),
                        p.enabled,
                        has_credential,
                        credential_ok,
                        credential_error,
                    )
                }
            } else {
                (
                    "unknown".to_string(),
                    false,
                    false,
                    false,
                    Some("provider account not found".to_string()),
                )
            };

        if !row.enabled {
            reasons.push("entry disabled".to_string());
        }
        if provider.is_none() {
            reasons.push("provider account missing".to_string());
        } else if !provider_enabled {
            reasons.push("provider account disabled".to_string());
        }
        if !has_credential {
            reasons.push("missing provider credentials".to_string());
        } else if !credential_ok {
            reasons.push("provider credential validation failed".to_string());
        }

        let last_ipv4_arc: Option<Arc<str>> = row.last_ipv4.as_deref().map(Arc::from);
        let last_ipv6_arc: Option<Arc<str>> = row.last_ipv6.as_deref().map(Arc::from);

        let mut desired_ipv4: Option<Arc<str>> = None;
        let mut desired_ipv6: Option<Arc<str>> = None;
        let mut detect_error_v4: Option<String> = None;
        let mut detect_error_v6: Option<String> = None;

        if row.ipv4_enabled {
            match resolve_ip_from_source(
                &row.ipv4_source_json,
                "ipv4",
                last_ipv4_arc.as_ref(),
                &source_client,
            )
            .await
            {
                Ok(v) => desired_ipv4 = v,
                Err(e) => {
                    detect_error_v4 = Some(e);
                    reasons.push("ipv4 detect failed".to_string());
                }
            }
        }
        if row.ipv6_enabled {
            match resolve_ip_from_source(
                &row.ipv6_source_json,
                "ipv6",
                last_ipv6_arc.as_ref(),
                &source_client,
            )
            .await
            {
                Ok(v) => desired_ipv6 = v,
                Err(e) => {
                    detect_error_v6 = Some(e);
                    reasons.push("ipv6 detect failed".to_string());
                }
            }
        }

        let mut dns_ipv4: Vec<String> = Vec::new();
        let mut dns_ipv6: Vec<String> = Vec::new();
        let mut dns_error_ipv4: Option<String> = None;
        let mut dns_error_ipv6: Option<String> = None;
        let mut dns_used_server: Option<String> = None;

        if row.ipv4_enabled && desired_ipv4.is_some() {
            match resolve_dns_ips(&doh_client, &dns_servers, &row.fqdn, "A").await {
                Ok((values, used)) => {
                    dns_used_server = Some(used);
                    dns_ipv4 = values;
                }
                Err(e) => {
                    dns_error_ipv4 = Some(e);
                    reasons.push("ipv4 dns check failed".to_string());
                }
            }
        }
        if row.ipv6_enabled && desired_ipv6.is_some() {
            match resolve_dns_ips(&doh_client, &dns_servers, &row.fqdn, "AAAA").await {
                Ok((values, used)) => {
                    if dns_used_server.is_none() {
                        dns_used_server = Some(used);
                    }
                    dns_ipv6 = values;
                }
                Err(e) => {
                    dns_error_ipv6 = Some(e);
                    reasons.push("ipv6 dns check failed".to_string());
                }
            }
        }

        let desired_v4: Option<&str> = desired_ipv4.as_deref();
        let desired_v6: Option<&str> = desired_ipv6.as_deref();
        let dns_has_v4 = desired_v4.is_some_and(|want| dns_ipv4.iter().any(|v| v.trim() == want));
        let dns_has_v6 = desired_v6.is_some_and(|want| dns_ipv6.iter().any(|v| v.trim() == want));

        let ip_changed_ipv4 = desired_v4.is_some() && (row.last_ipv4.as_deref() != desired_v4);
        let ip_changed_ipv6 = desired_v6.is_some() && (row.last_ipv6.as_deref() != desired_v6);

        let dns_mismatch_ipv4 =
            row.ipv4_enabled && desired_v4.is_some() && dns_error_ipv4.is_none() && !dns_has_v4;
        let dns_mismatch_ipv6 =
            row.ipv6_enabled && desired_v6.is_some() && dns_error_ipv6.is_none() && !dns_has_v6;

        let need_update_ipv4 = row.ipv4_enabled
            && desired_v4.is_some()
            && (row.force_update || ip_changed_ipv4 || dns_mismatch_ipv4);
        let need_update_ipv6 = row.ipv6_enabled
            && desired_v6.is_some()
            && (row.force_update || ip_changed_ipv6 || dns_mismatch_ipv6);

        if row.force_update {
            reasons.push("force_update".to_string());
        }
        if dns_mismatch_ipv4 {
            reasons.push("ipv4 dns mismatch".to_string());
        }
        if dns_mismatch_ipv6 {
            reasons.push("ipv6 dns mismatch".to_string());
        }

        let action = if !row.enabled {
            count_skipped += 1;
            "skipped".to_string()
        } else if provider.is_none() {
            count_failed += 1;
            "failed".to_string()
        } else if !provider_enabled {
            count_skipped += 1;
            "skipped".to_string()
        } else if !credential_ok {
            count_failed += 1;
            "failed".to_string()
        } else if need_update_ipv4 || need_update_ipv6 {
            count_need_update += 1;
            "update".to_string()
        } else {
            "noop".to_string()
        };

        items.push(DdnsPlanItem {
            id: row.id,
            name: row.name,
            fqdn: row.fqdn,
            enabled: row.enabled,
            provider_account_id: row.provider_account_id,
            provider_key,
            provider_enabled,
            has_credential,
            credential_ok,
            credential_error,
            desired_ipv4: desired_v4.map(str::to_string),
            desired_ipv6: desired_v6.map(str::to_string),
            detect_error_v4,
            detect_error_v6,
            dns_ipv4,
            dns_ipv6,
            dns_used_server,
            dns_error_ipv4,
            dns_error_ipv6,
            ip_changed_ipv4,
            ip_changed_ipv6,
            dns_mismatch_ipv4,
            dns_mismatch_ipv6,
            need_update_ipv4,
            need_update_ipv6,
            action,
            reasons,
        });
    }

    let total = items.len() as u64;
    Ok(DdnsPlanResponse {
        total,
        need_update: count_need_update,
        failed: count_failed,
        skipped: count_skipped,
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::{domain_ddns_entry, domain_provider_account};
    use crate::init_db;
    use crate::init_externalize_net_config;
    use chrono::Utc;
    use sea_orm::{ActiveModelTrait, ActiveValue::Set, Database, EntityTrait};

    fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
        match result {
            Ok(v) => v,
            Err(e) => panic!("{}: {}", context, e),
        }
    }

    async fn setup_db() -> sea_orm::DatabaseConnection {
        init_test_config().await;
        let db = must_ok(
            Database::connect("sqlite::memory:").await,
            "in-memory sqlite should connect",
        );
        must_ok(init_db(&db).await, "init tables should succeed");
        db
    }

    async fn init_test_config() {
        let cfg_path = std::env::temp_dir().join(format!(
            "fileuni-externalize-net-test-{}.yml",
            uuid::Uuid::now_v7()
        ));
        let cfg_text = r#"
externalize_net:
  enabled: true
  allow_insecure_tls: false
  request_timeout_sec: 15
  webhook_timeout_sec: 10
  allow_command_method: false
  command_allow_prefixes: ["ip -4 addr", "ip -6 addr"]
  dns_servers: ["https://cloudflare-dns.com/dns-query"]
  acme_run_timeout_sec: 1800
  acme_renew_before_days: 30
  dns_propagation_wait_sec: 30
  challenge_poll_interval_sec: 2
  challenge_max_poll_count: 60
  renew_jitter_max_sec: 480
  renew_dynamic_ratio_divisor: 3
  renew_short_lifetime_days: 10
  renew_short_lifetime_divisor: 2
  encryption_key: "CHANGE_ME_TO_A_SECURE_STRING_32_BYTES"
"#;
        must_ok(
            std::fs::write(&cfg_path, cfg_text),
            "write ddns test config should succeed",
        );
        let cfg_path_text = cfg_path.to_string_lossy().to_string();
        must_ok(
            init_externalize_net_config(&cfg_path_text).await,
            "init externalize_net config should succeed",
        );
    }

    async fn insert_callback_provider(db: &sea_orm::DatabaseConnection, id: &str) {
        let now = Utc::now();
        let model = domain_provider_account::ActiveModel {
            id: Set(id.to_string()),
            name: Set("callback-provider".to_string()),
            provider_key: Set("callback".to_string()),
            credential_json_enc: Set("{\"url\":\"http://127.0.0.1:1/invalid\"}".to_string()),
            config_json: Set("{}".to_string()),
            enabled: Set(true),
            created_at: Set(now),
            updated_at: Set(now),
        };
        let _ = must_ok(
            model.insert(db).await,
            "insert provider account should succeed",
        );
    }

    fn sample_entry(id: &str, enabled: bool) -> domain_ddns_entry::ActiveModel {
        let now = Utc::now();
        domain_ddns_entry::ActiveModel {
            id: Set(id.to_string()),
            name: Set(format!("entry-{}", id)),
            enabled: Set(enabled),
            provider_account_id: Set("provider-1".to_string()),
            zone: Set("example.com".to_string()),
            host: Set("@".to_string()),
            fqdn: Set(format!("{}.example.com", id)),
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
    }

    #[tokio::test]
    async fn run_entry_now_sets_noop_when_no_resolved_ip_change() {
        let db = setup_db().await;
        insert_callback_provider(&db, "provider-1").await;
        let mut entry = sample_entry("ddns-1", true);

        entry.last_ipv4 = Set(Some("1.2.3.4".to_string()));
        let _ = must_ok(entry.insert(&db).await, "insert ddns row should succeed");

        let result = must_ok(
            run_entry_now(&db, "ddns-1").await,
            "run_entry_now should succeed",
        );
        assert_eq!(result.id.as_ref(), "ddns-1");
        assert_eq!(result.status.as_ref(), "noop");

        let saved = match must_ok(
            domain_ddns_entry::Entity::find_by_id("ddns-1".to_string())
                .one(&db)
                .await,
            "query should succeed",
        ) {
            Some(v) => v,
            None => panic!("row should exist"),
        };
        assert_eq!(saved.last_status.as_deref(), Some("noop"));
        assert!(saved.last_run_at.is_some());
    }

    #[tokio::test]
    async fn run_entry_now_updates_last_ipv4_when_static_source_provided() {
        let db = setup_db().await;
        insert_callback_provider(&db, "provider-1").await;
        let mut entry = sample_entry("ddns-2", true);
        entry.ipv4_source_json = Set("{\"type\":\"static\",\"value\":\"1.2.3.4\"}".to_string());
        entry.last_ipv4 = Set(Some("1.2.3.4".to_string()));
        let _ = must_ok(entry.insert(&db).await, "insert ddns row should succeed");

        let result = must_ok(
            run_entry_now(&db, "ddns-2").await,
            "run_entry_now should succeed",
        );
        assert_eq!(result.status.as_ref(), "noop");

        let saved = match must_ok(
            domain_ddns_entry::Entity::find_by_id("ddns-2".to_string())
                .one(&db)
                .await,
            "query should succeed",
        ) {
            Some(v) => v,
            None => panic!("row should exist"),
        };
        assert_eq!(saved.last_ipv4.as_deref(), Some("1.2.3.4"));
    }

    #[tokio::test]
    async fn run_all_now_returns_failed_for_entry_when_provider_execution_fails() {
        let db = setup_db().await;
        insert_callback_provider(&db, "provider-1").await;

        let mut entry = sample_entry("ddns-enabled", true);
        entry.ipv4_source_json = Set("{\"type\":\"static\",\"value\":\"8.8.8.8\"}".to_string());
        entry.force_update = Set(true);
        let _ = must_ok(entry.insert(&db).await, "insert enabled row should succeed");

        let _ = must_ok(
            sample_entry("ddns-disabled", false).insert(&db).await,
            "insert disabled row should succeed",
        );

        let result = must_ok(run_all_now(&db).await, "run_all_now should succeed");
        assert_eq!(result.len(), 1);
        let first = match result.first() {
            Some(v) => v,
            None => panic!("run_all_now should return one result"),
        };
        assert_eq!(first.id.as_ref(), "ddns-enabled");
        assert_eq!(first.status.as_ref(), "failed");

        let enabled = match must_ok(
            domain_ddns_entry::Entity::find_by_id("ddns-enabled".to_string())
                .one(&db)
                .await,
            "query should succeed",
        ) {
            Some(v) => v,
            None => panic!("enabled row should exist"),
        };
        assert_eq!(enabled.last_status.as_deref(), Some("failed"));
        assert!(enabled.last_error.is_some());
    }
}
