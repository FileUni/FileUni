use crate::config::get_externalize_net_config;
use crate::entities::domain_certificate;
use crate::hosting::entities::web_site;
use crate::hosting::matcher::{BindingRule, SiteMatcher, normalize_binding_rules};
use crate::hosting::server::{ProxyClients, run_plain_listener, run_tls_listener};
use chrono::Utc;
use dashmap::DashMap;
use once_cell::sync::OnceCell;
use reqwest::Client;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter,
};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, watch};
use tokio::task::JoinHandle;
use uuid::Uuid;

const WEBSITE_MANAGER_BACKGROUND_TASK_TIMEOUT: Duration = Duration::from_secs(24 * 3600);

pub static WEBSITE_RUNTIME_MANAGER: OnceCell<Arc<WebsiteRuntimeManager>> = OnceCell::new();

pub fn get_website_runtime_manager() -> Option<Arc<WebsiteRuntimeManager>> {
    WEBSITE_RUNTIME_MANAGER.get().cloned()
}

#[derive(Debug, Clone)]
pub struct SiteUpsertInput {
    pub name: String,
    pub enabled: bool,
    pub bindings: Vec<BindingRule>,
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

struct ListenerHandle {
    stop_tx: watch::Sender<bool>,
    join_handle: JoinHandle<()>,
}

pub struct WebsiteRuntimeManager {
    db: Arc<DatabaseConnection>,
    matcher: Arc<SiteMatcher>,
    listeners: DashMap<String, ListenerHandle>,
    refresh_lock: Mutex<()>,
    proxy_clients: Arc<ProxyClients>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
}

impl WebsiteRuntimeManager {
    fn spawn_background_task<F>(task_name: &'static str, timeout: Duration, task: F)
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        tokio::spawn(async move {
            if tokio::time::timeout(timeout, task).await.is_err() {
                yh_console_log::yhlog(
                    "error",
                    &format!(
                        "Website manager task '{}' timed out after {:?}",
                        task_name, timeout
                    ),
                );
            }
        });
    }

    async fn decrypt_domain_key_if_needed(&self, value: &str) -> Result<String, String> {
        let cfg_arc = match get_externalize_net_config() {
            Some(v) => v,
            None => return Err("externalize_net config is not initialized".to_string()),
        };
        let cfg = cfg_arc.read().await;
        let encryption_key = match cfg.externalize_net.encryption_key.as_ref() {
            Some(s) if !s.trim().is_empty() => s.trim(),
            _ => return Err("externalize_net.encryption_key is missing".to_string()),
        };

        let digest = Sha256::digest(encryption_key.as_bytes());
        let mut key = [0u8; 32];
        key.copy_from_slice(&digest);
        yh_config_infra::aead::decrypt_if_encrypted(value, &key)
    }

    async fn validate_db_cert_for_input(&self, input: &SiteUpsertInput) -> Result<(), String> {
        if !input.tls_enabled {
            return Ok(());
        }
        let Some(cert_id) = &input.tls_acme_cert_id else {
            return Ok(());
        };

        let cert = domain_certificate::Entity::find_by_id(cert_id)
            .one(self.db.as_ref())
            .await
            .map_err(|e| format!("load domain certificate failed: {}", e))?
            .ok_or_else(|| "domain certificate not found".to_string())?;

        let cert_pem_available = matches!(&cert.fullchain_pem, Some(pem) if !pem.trim().is_empty())
            || matches!(&cert.cert_pem, Some(pem) if !pem.trim().is_empty());
        let key_pem_available =
            matches!(&cert.cert_key_pem_enc, Some(pem) if !pem.trim().is_empty());

        if !cert_pem_available || !key_pem_available {
            return Err(
                "selected domain certificate has no usable PEM data in database".to_string(),
            );
        }

        if let Some(key_pem_or_enc) = cert.cert_key_pem_enc.as_ref() {
            let key_pem = self.decrypt_domain_key_if_needed(key_pem_or_enc).await?;
            if key_pem.trim().is_empty() {
                return Err(
                    "selected domain certificate private key is empty after decrypt".to_string(),
                );
            }
        }

        Ok(())
    }

    pub fn new(
        db: Arc<DatabaseConnection>,
        journal_logger: Arc<yh_journal_log::JournalLogger>,
    ) -> Result<Self, String> {
        let strict_client = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| format!("build strict proxy client failed: {}", e))?;
        let insecure_client = Client::builder()
            .danger_accept_invalid_certs(true)
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| format!("build insecure proxy client failed: {}", e))?;
        Ok(Self {
            db,
            matcher: Arc::new(SiteMatcher::new()),
            listeners: DashMap::new(),
            refresh_lock: Mutex::new(()),
            proxy_clients: Arc::new(ProxyClients {
                strict: strict_client,
                insecure: insecure_client,
            }),
            journal_logger,
        })
    }

    pub async fn reload_from_db(&self) -> Result<(), String> {
        let _guard = self.refresh_lock.lock().await;
        if !self.is_runtime_enabled().await {
            self.matcher.replace_all(Vec::new());
            self.stop_all_listeners().await;
            return Ok(());
        }
        let models = web_site::Entity::find()
            .filter(web_site::Column::Enabled.eq(true))
            .all(self.db.as_ref())
            .await
            .map_err(|e| format!("list site failed: {}", e))?;
        let mut cert_map = HashMap::new();
        let cert_ids: Vec<&str> = models
            .iter()
            .filter_map(|m| m.tls_acme_cert_id.as_deref())
            .collect();
        if !cert_ids.is_empty() {
            let certs = domain_certificate::Entity::find()
                .filter(domain_certificate::Column::Id.is_in(cert_ids))
                .all(self.db.as_ref())
                .await
                .map_err(|e| format!("fetch domain certs failed: {}", e))?;
            for mut c in certs {
                if let Some(enc_or_plain) = c.cert_key_pem_enc.as_ref() {
                    let key_pem = self.decrypt_domain_key_if_needed(enc_or_plain).await?;
                    c.cert_key_pem_enc = Some(key_pem);
                }
                let cert_id = c.id.to_owned();
                cert_map.insert(cert_id, c);
            }
        }
        let routes = SiteMatcher::build_routes_from_models_with_domain_certs(&models, &cert_map);
        self.matcher.replace_all(routes);
        self.reconcile_listeners().await;
        Ok(())
    }

    pub async fn list_sites(&self) -> Result<Vec<web_site::Model>, String> {
        web_site::Entity::find()
            .all(self.db.as_ref())
            .await
            .map_err(|e| format!("list site failed: {}", e))
    }

    pub async fn create_site(&self, input: SiteUpsertInput) -> Result<web_site::Model, String> {
        let validated = validate_site_input(input)?;
        self.validate_db_cert_for_input(&validated).await?;
        self.validate_cross_site_conflicts(&validated, None).await?;
        let now = Utc::now();
        let bindings_json = serde_json::to_string(&validated.bindings)
            .map_err(|e| format!("serialize binding rules failed: {}", e))?;
        let listen_ips_json = serde_json::to_string(&collect_unique_ips(&validated.bindings))
            .map_err(|e| format!("serialize listen ips failed: {}", e))?;
        let listen_ports_json = serde_json::to_string(&collect_unique_ports(&validated.bindings))
            .map_err(|e| format!("serialize listen ports failed: {}", e))?;
        let model = web_site::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            name: Set(validated.name),
            enabled: Set(validated.enabled),
            listen_ips_json: Set(listen_ips_json),
            listen_ports_json: Set(listen_ports_json),
            hostnames_json: Set(bindings_json),
            tls_enabled: Set(validated.tls_enabled),
            tls_acme_cert_id: Set(validated.tls_acme_cert_id),
            tls_cert_path: Set(validated.tls_cert_path),
            tls_key_path: Set(validated.tls_key_path),
            route_mode: Set(validated.route_mode),
            static_root: Set(validated.static_root),
            proxy_upstream: Set(validated.proxy_upstream),
            proxy_tls_insecure_skip_verify: Set(validated.proxy_tls_insecure_skip_verify),
            proxy_headers_json: Set(validated.proxy_headers_json),
            created_at: Set(now),
            updated_at: Set(now),
        }
        .insert(self.db.as_ref())
        .await
        .map_err(|e| format!("create site failed: {}", e))?;
        self.reload_from_db().await?;
        Ok(model)
    }

    pub async fn update_site(
        &self,
        site_id: &str,
        input: SiteUpsertInput,
    ) -> Result<web_site::Model, String> {
        let validated = validate_site_input(input)?;
        self.validate_db_cert_for_input(&validated).await?;
        self.validate_cross_site_conflicts(&validated, Some(site_id))
            .await?;
        let Some(existing) = web_site::Entity::find_by_id(site_id.to_string())
            .one(self.db.as_ref())
            .await
            .map_err(|e| format!("load site failed: {}", e))?
        else {
            return Err("site not found".to_string());
        };
        let bindings_json = serde_json::to_string(&validated.bindings)
            .map_err(|e| format!("serialize binding rules failed: {}", e))?;
        let listen_ips_json = serde_json::to_string(&collect_unique_ips(&validated.bindings))
            .map_err(|e| format!("serialize listen ips failed: {}", e))?;
        let listen_ports_json = serde_json::to_string(&collect_unique_ports(&validated.bindings))
            .map_err(|e| format!("serialize listen ports failed: {}", e))?;
        let mut active: web_site::ActiveModel = existing.into();
        active.name = Set(validated.name);
        active.enabled = Set(validated.enabled);
        active.listen_ips_json = Set(listen_ips_json);
        active.listen_ports_json = Set(listen_ports_json);
        active.hostnames_json = Set(bindings_json);
        active.tls_enabled = Set(validated.tls_enabled);
        active.tls_acme_cert_id = Set(validated.tls_acme_cert_id);
        active.tls_cert_path = Set(validated.tls_cert_path);
        active.tls_key_path = Set(validated.tls_key_path);
        active.route_mode = Set(validated.route_mode);
        active.static_root = Set(validated.static_root);
        active.proxy_upstream = Set(validated.proxy_upstream);
        active.proxy_tls_insecure_skip_verify = Set(validated.proxy_tls_insecure_skip_verify);
        active.proxy_headers_json = Set(validated.proxy_headers_json);
        active.updated_at = Set(Utc::now());
        let model = active
            .update(self.db.as_ref())
            .await
            .map_err(|e| format!("update site failed: {}", e))?;
        self.reload_from_db().await?;
        Ok(model)
    }

    pub async fn delete_site(&self, site_id: &str) -> Result<(), String> {
        let Some(existing) = web_site::Entity::find_by_id(site_id.to_string())
            .one(self.db.as_ref())
            .await
            .map_err(|e| format!("load site failed: {}", e))?
        else {
            return Err("site not found".to_string());
        };
        let active: web_site::ActiveModel = existing.into();
        active
            .delete(self.db.as_ref())
            .await
            .map_err(|e| format!("delete site failed: {}", e))?;
        self.reload_from_db().await?;
        Ok(())
    }

    pub async fn start_refresh_scheduler(self: Arc<Self>) {
        let interval_sec = self.refresh_interval_sec().await;
        let duration = Duration::from_secs(interval_sec);
        loop {
            tokio::time::sleep(duration).await;
            if let Err(err) = self.reload_from_db().await {
                yh_console_log::yhlog("warn", &format!("web periodic refresh failed: {}", err));
            }
        }
    }

    async fn reconcile_listeners(&self) {
        let desired_bindings = self.matcher.list_bindings();
        let mut desired_keys = HashSet::new();

        for binding in &desired_bindings {
            let key = binding.key();
            if !self.listeners.contains_key(&key) {
                self.start_listener(binding).await;
            }
            desired_keys.insert(key);
        }

        let mut to_remove = Vec::new();
        for item in self.listeners.iter() {
            if !desired_keys.contains(item.key()) {
                to_remove.push(item.key().to_owned());
            }
        }
        for key in to_remove {
            if let Some((_, listener)) = self.listeners.remove(&key) {
                let _ = listener.stop_tx.send(true);

                Self::spawn_background_task(
                    "website_listener_cleanup",
                    Duration::from_secs(3),
                    async move {
                        let _ = tokio::time::timeout(Duration::from_secs(3), listener.join_handle)
                            .await;
                    },
                );
            }
        }
    }

    async fn start_listener(&self, binding: &crate::hosting::matcher::ListenerBinding) {
        let (stop_tx, stop_rx) = watch::channel(false);
        let matcher = Arc::clone(&self.matcher);
        let clients = Arc::clone(&self.proxy_clients);
        let logger = Arc::clone(&self.journal_logger);
        let binding_inner = binding.to_owned();
        let join_handle = tokio::spawn(async move {
            let result = if binding_inner.tls {
                run_tls_listener(
                    binding_inner,
                    matcher,
                    clients.as_ref().to_owned(),
                    logger,
                    stop_rx,
                )
                .await
            } else {
                run_plain_listener(
                    binding_inner,
                    matcher,
                    clients.as_ref().to_owned(),
                    logger,
                    stop_rx,
                )
                .await
            };
            if let Err(err) = result {
                yh_console_log::yhlog(
                    "error",
                    &format!("website listener stopped with error: {}", err),
                );
            }
        });
        self.listeners.insert(
            binding.key(),
            ListenerHandle {
                stop_tx,
                join_handle,
            },
        );
    }

    async fn stop_all_listeners(&self) {
        let keys: Vec<String> = self
            .listeners
            .iter()
            .map(|item| item.key().to_owned())
            .collect();
        let mut handles = Vec::new();
        for key in keys {
            if let Some((_, listener)) = self.listeners.remove(&key) {
                let _ = listener.stop_tx.send(true);
                handles.push(listener.join_handle);
            }
        }
        for handle in handles {
            let _ = tokio::time::timeout(Duration::from_secs(3), handle).await;
        }
    }

    async fn is_runtime_enabled(&self) -> bool {
        let cfg = yh_config_infra::config_require_manager!(
            get_externalize_net_config(),
            "externalize_net"
        );
        let guard = cfg.read().await;
        guard.externalize_net.is_hosting_enabled()
    }

    async fn refresh_interval_sec(&self) -> u64 {
        let cfg = yh_config_infra::config_require_manager!(
            get_externalize_net_config(),
            "externalize_net"
        );
        let guard = cfg.read().await;
        guard.externalize_net.get_refresh_interval_sec()
    }

    async fn validate_cross_site_conflicts(
        &self,
        input: &SiteUpsertInput,
        exclude_site_id: Option<&str>,
    ) -> Result<(), String> {
        let models = web_site::Entity::find()
            .filter(web_site::Column::Enabled.eq(true))
            .all(self.db.as_ref())
            .await
            .map_err(|e| format!("list site failed: {}", e))?;
        for model in models {
            if let Some(exclude_id) = exclude_site_id
                && model.id == exclude_id
            {
                continue;
            }
            if model.tls_enabled != input.tls_enabled {
                continue;
            }
            let other_rules = crate::hosting::matcher::parse_binding_rules(
                &model.hostnames_json,
                &model.listen_ips_json,
                &model.listen_ports_json,
            );
            for current in &input.bindings {
                for other in &other_rules {
                    if current.listen_ip != other.listen_ip
                        || current.listen_port != other.listen_port
                    {
                        continue;
                    }
                    if current.is_default && other.is_default {
                        return Err(format!(
                            "default binding conflict on {}:{} with site {}",
                            current.listen_ip, current.listen_port, model.name
                        ));
                    }
                    if has_hostname_overlap(&current.hostnames, &other.hostnames) {
                        return Err(format!(
                            "hostname binding conflict on {}:{} with site {}",
                            current.listen_ip, current.listen_port, model.name
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

pub async fn init_website_runtime_manager(
    db: Arc<DatabaseConnection>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
) -> Result<Arc<WebsiteRuntimeManager>, String> {
    if let Some(existing) = get_website_runtime_manager() {
        return Ok(existing);
    }
    if let Some(existing) = WEBSITE_RUNTIME_MANAGER.get() {
        return Ok(Arc::clone(existing));
    }
    let manager = Arc::new(WebsiteRuntimeManager::new(db, journal_logger)?);
    manager.reload_from_db().await?;
    let _ = WEBSITE_RUNTIME_MANAGER.set(Arc::clone(&manager));
    let manager_for_spawn = Arc::clone(&manager);
    WebsiteRuntimeManager::spawn_background_task(
        "website_refresh_scheduler",
        WEBSITE_MANAGER_BACKGROUND_TASK_TIMEOUT,
        async move {
            manager_for_spawn.start_refresh_scheduler().await;
        },
    );
    Ok(manager)
}

fn collect_unique_ips(bindings: &[BindingRule]) -> Vec<String> {
    let mut ips: Vec<String> = bindings
        .iter()
        .map(|item| item.listen_ip.to_owned())
        .collect();
    ips.sort();
    ips.dedup();
    ips
}

fn collect_unique_ports(bindings: &[BindingRule]) -> Vec<u16> {
    let mut ports: Vec<u16> = bindings.iter().map(|item| item.listen_port).collect();
    ports.sort();
    ports.dedup();
    ports
}

fn normalize_tls_acme_cert_id(raw: &Option<String>) -> Option<String> {
    raw.as_ref()
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
}

fn normalize_safe_path(raw: &str, field_name: &str) -> Result<String, String> {
    let path = raw.trim();
    if path.is_empty() {
        return Err(format!("{} is required", field_name));
    }
    if path.contains('\0') {
        return Err(format!("{} contains null byte", field_name));
    }
    if Path::new(path)
        .components()
        .any(|item| matches!(item, Component::ParentDir))
    {
        return Err(format!(
            "{} must not contain parent path component",
            field_name
        ));
    }
    Ok(path.to_string())
}

fn validate_site_input(mut input: SiteUpsertInput) -> Result<SiteUpsertInput, String> {
    input.name = input.name.trim().to_string();
    input.route_mode = input.route_mode.trim().to_lowercase();
    input.tls_acme_cert_id = normalize_tls_acme_cert_id(&input.tls_acme_cert_id);
    if input.name.is_empty() {
        return Err("site name is required".to_string());
    }
    normalize_binding_rules(&mut input.bindings);
    if input.bindings.is_empty() {
        return Err("at least one binding rule is required".to_string());
    }
    validate_binding_rules(&input.bindings)?;
    if input.tls_enabled {
        if input.tls_acme_cert_id.is_some() {
            input.tls_cert_path = None;
            input.tls_key_path = None;
        } else {
            let cert_path_raw = match &input.tls_cert_path {
                Some(v) if !v.trim().is_empty() => v.trim(),
                _ => "",
            };
            let key_path_raw = match &input.tls_key_path {
                Some(v) if !v.trim().is_empty() => v.trim(),
                _ => "",
            };
            let cert_path = normalize_safe_path(cert_path_raw, "tls cert path")?;
            let key_path = normalize_safe_path(key_path_raw, "tls key path")?;
            if !Path::new(&cert_path).exists() {
                return Err("tls cert path does not exist".to_string());
            }
            if !Path::new(&key_path).exists() {
                return Err("tls key path does not exist".to_string());
            }
            input.tls_cert_path = Some(cert_path);
            input.tls_key_path = Some(key_path);
        }
    } else {
        input.tls_acme_cert_id = None;
        input.tls_cert_path = None;
        input.tls_key_path = None;
    }
    match input.route_mode.as_str() {
        "static" => {
            let static_root_raw = match &input.static_root {
                Some(v) if !v.trim().is_empty() => v.trim(),
                _ => "",
            };
            let static_root = normalize_safe_path(static_root_raw, "static root")?;
            input.static_root = Some(static_root);
            input.proxy_upstream = None;
        }
        "proxy" => {
            let upstream_raw = match &input.proxy_upstream {
                Some(v) => v.trim(),
                None => "",
            };
            if upstream_raw.is_empty() {
                return Err("proxy upstream is required for proxy route mode".to_string());
            }
            if !upstream_raw.starts_with("http://") && !upstream_raw.starts_with("https://") {
                return Err("proxy upstream must start with http:// or https://".to_string());
            }
            if !upstream_raw.starts_with("https://") {
                input.proxy_tls_insecure_skip_verify = false;
            }
            input.proxy_upstream = Some(upstream_raw.to_string());
            input.static_root = None;
        }
        _ => {
            return Err("route mode must be static or proxy".to_string());
        }
    }
    if input.route_mode != "proxy" {
        input.proxy_tls_insecure_skip_verify = false;
        input.proxy_headers_json = None;
    } else if let Some(json_str) = &input.proxy_headers_json {
        let trimmed = json_str.trim();
        if trimmed.is_empty() {
            input.proxy_headers_json = None;
        } else {

            serde_json::from_str::<std::collections::HashMap<String, String>>(trimmed)
                .map_err(|e| format!("invalid proxy headers JSON: {}", e))?;
            input.proxy_headers_json = Some(trimmed.to_string());
        }
    }
    Ok(input)
}

fn validate_binding_rules(bindings: &[BindingRule]) -> Result<(), String> {
    let mut default_counter: HashMap<(&str, u16), usize> = HashMap::new();
    let mut hostname_counter: HashSet<(&str, u16, &str)> = HashSet::new();
    for binding in bindings {
        if binding.is_default {
            let key = (binding.listen_ip.as_str(), binding.listen_port);
            let count = match default_counter.get(&key) {
                Some(v) => *v,
                None => 0,
            };
            default_counter.insert(key, count + 1);
        }
        for host in &binding.hostnames {
            let key = (
                binding.listen_ip.as_str(),
                binding.listen_port,
                host.as_str(),
            );
            if !hostname_counter.insert(key) {
                return Err(format!(
                    "duplicated hostname binding found on {}:{} for host {}",
                    binding.listen_ip, binding.listen_port, host
                ));
            }
        }
    }
    for ((ip, port), count) in default_counter {
        if count > 1 {
            return Err(format!(
                "multiple default bindings found on {}:{}, only one default binding is allowed",
                ip, port
            ));
        }
    }
    Ok(())
}

fn has_hostname_overlap(left: &[String], right: &[String]) -> bool {
    for lhs in left {
        for rhs in right {
            if lhs == rhs || lhs == "*" || rhs == "*" {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_input() -> SiteUpsertInput {
        SiteUpsertInput {
            name: "demo".to_string(),
            enabled: true,
            bindings: vec![BindingRule {
                listen_ip: "0.0.0.0".to_string(),
                listen_port: 8080,
                hostnames: vec!["example.com".to_string()],
                is_default: false,
            }],
            tls_enabled: false,
            tls_acme_cert_id: None,
            tls_cert_path: None,
            tls_key_path: None,
            route_mode: "proxy".to_string(),
            static_root: None,
            proxy_upstream: Some("http://127.0.0.1:9000".to_string()),
            proxy_tls_insecure_skip_verify: true,
            proxy_headers_json: Some("{\"x-demo\":\"1\"}".to_string()),
        }
    }

    #[test]
    fn normalize_safe_path_rejects_parent_components() {
        let result = normalize_safe_path("/var/www/../secret", "static root");
        assert!(result.is_err());
    }

    #[test]
    fn validate_site_input_proxy_mode_normalizes_fields() {
        let mut input = base_input();
        input.name = "  Demo Site  ".to_string();
        input.route_mode = "  PROXY  ".to_string();
        input.proxy_upstream = Some("http://127.0.0.1:9000  ".to_string());

        let validated = match validate_site_input(input) {
            Ok(v) => v,
            Err(e) => panic!("proxy mode validation should pass: {}", e),
        };
        assert_eq!(validated.name, "Demo Site");
        assert_eq!(validated.route_mode, "proxy");
        assert_eq!(
            validated.proxy_upstream.as_deref(),
            Some("http://127.0.0.1:9000")
        );
    }

    #[test]
    fn validate_site_input_static_mode_clears_proxy_fields() {
        let mut input = base_input();
        input.route_mode = "static".to_string();
        input.static_root = Some("/srv/www".to_string());
        input.proxy_upstream = Some("https://upstream.invalid".to_string());
        input.proxy_headers_json = Some("{\"x-foo\":\"bar\"}".to_string());
        input.proxy_tls_insecure_skip_verify = true;

        let validated = match validate_site_input(input) {
            Ok(v) => v,
            Err(e) => panic!("static mode validation should pass: {}", e),
        };
        assert_eq!(validated.route_mode, "static");
        assert_eq!(validated.static_root.as_deref(), Some("/srv/www"));
        assert!(validated.proxy_upstream.is_none());
        assert!(validated.proxy_headers_json.is_none());
        assert!(!validated.proxy_tls_insecure_skip_verify);
    }

    #[test]
    fn validate_site_input_rejects_duplicate_hostname_binding() {
        let mut input = base_input();
        input.bindings = vec![
            BindingRule {
                listen_ip: "0.0.0.0".to_string(),
                listen_port: 8080,
                hostnames: vec!["example.com".to_string()],
                is_default: false,
            },
            BindingRule {
                listen_ip: "0.0.0.0".to_string(),
                listen_port: 8080,
                hostnames: vec!["example.com".to_string()],
                is_default: false,
            },
        ];

        let err = match validate_site_input(input) {
            Ok(_) => panic!("duplicate hostname binding should be rejected"),
            Err(e) => e,
        };
        assert!(err.contains("duplicated hostname binding"));
    }
}
