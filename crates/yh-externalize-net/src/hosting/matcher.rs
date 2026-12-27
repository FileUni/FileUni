use crate::hosting::entities::web_site;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SiteRouteMode {
    Static,
    Proxy,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ListenerBinding {
    pub ip: String,
    pub port: u16,
    pub tls: bool,
}

impl ListenerBinding {
    pub fn key(&self) -> String {
        format!(
            "{}:{}:{}",
            self.ip,
            self.port,
            if self.tls { "tls" } else { "plain" }
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BindingRule {
    pub listen_ip: String,
    pub listen_port: u16,
    pub hostnames: Vec<String>,
    pub is_default: bool,
}

#[derive(Debug, Clone)]
pub struct SiteRoute {
    pub site_id: String,
    pub site_name: String,
    pub binding: ListenerBinding,
    pub hostnames: Vec<String>,
    pub is_default_binding: bool,
    pub route_mode: SiteRouteMode,
    pub static_root: Option<String>,
    pub proxy_upstream: Option<String>,
    pub proxy_tls_insecure_skip_verify: bool,
    pub proxy_headers: Option<HashMap<String, String>>,
    pub tls_cert_pem: Option<String>,
    pub tls_key_pem: Option<String>,
    pub tls_cert_path: Option<String>,
    pub tls_key_path: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MatchResult {
    pub route: Arc<SiteRoute>,
}

#[derive(Default, Debug)]
struct MatcherInner {
    bindings: HashMap<String, ListenerBinding>,
    routes_by_binding: HashMap<String, Vec<Arc<SiteRoute>>>,
}

#[derive(Debug)]
pub struct SiteMatcher {
    inner: std::sync::RwLock<Arc<MatcherInner>>,
}

impl Default for SiteMatcher {
    fn default() -> Self {
        Self {
            inner: std::sync::RwLock::new(Arc::new(MatcherInner::default())),
        }
    }
}

impl SiteMatcher {
    pub fn new() -> Self {
        Self::default()
    }


    pub fn replace_all(&self, routes: Vec<SiteRoute>) {
        let mut new_inner = MatcherInner::default();
        for route in routes {
            let route_arc = Arc::new(route);
            let binding_key = route_arc.binding.key();
            if !new_inner.bindings.contains_key(&binding_key) {
                new_inner
                    .bindings
                    .insert(binding_key.to_owned(), route_arc.binding.to_owned());
            }
            new_inner
                .routes_by_binding
                .entry(binding_key)
                .or_default()
                .push(route_arc);
        }


        let mut guard = match self.inner.write() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        *guard = Arc::new(new_inner);
    }

    pub fn list_bindings(&self) -> Vec<ListenerBinding> {
        let guard = match self.inner.read() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        guard.bindings.values().cloned().collect()
    }

    pub fn list_routes_for_binding(&self, binding: &ListenerBinding) -> Vec<Arc<SiteRoute>> {
        let guard = match self.inner.read() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        match guard.routes_by_binding.get(&binding.key()) {
            Some(routes) => routes.iter().map(Arc::clone).collect(),
            None => Vec::new(),
        }
    }

    pub fn match_route(&self, ip: &str, port: u16, tls: bool, host: &str) -> Option<MatchResult> {
        let binding_key = format!("{}:{}:{}", ip, port, if tls { "tls" } else { "plain" });
        let host_normalized = Self::normalize_host(host);

        let current = {
            let guard = match self.inner.read() {
                Ok(g) => g,
                Err(e) => e.into_inner(),
            };
            Arc::clone(&guard)
        };
        let routes = current.routes_by_binding.get(&binding_key)?;
        let mut best: Option<(i32, Arc<SiteRoute>)> = None;
        let mut default_route: Option<Arc<SiteRoute>> = None;
        for route in routes {
            if route.is_default_binding && default_route.is_none() {
                default_route = Some(Arc::clone(route));
            }
            if let Some(score) = score_hostname_match(&host_normalized, &route.hostnames) {
                match &best {
                    Some((current_score, _)) if *current_score >= score => {}
                    _ => best = Some((score, Arc::clone(route))),
                }
            }
        }
        if let Some((_, route)) = best {
            return Some(MatchResult { route });
        }
        default_route.map(|route| MatchResult { route })
    }

    pub fn normalize_host(host: &str) -> String {
        let lowered = host.trim().to_lowercase();
        let without_port = match lowered.split_once(':') {
            Some((name, _)) => name,
            None => lowered.as_str(),
        };
        if without_port.is_empty() {
            String::from("*")
        } else {
            without_port.to_string()
        }
    }

    pub fn build_routes_from_models_with_domain_certs(
        models: &[web_site::Model],
        cert_map: &std::collections::HashMap<String, crate::entities::domain_certificate::Model>,
    ) -> Vec<SiteRoute> {
        let mut routes = Vec::new();
        for item in models {
            let mode = if item.route_mode.eq_ignore_ascii_case("proxy") {
                SiteRouteMode::Proxy
            } else {
                SiteRouteMode::Static
            };
            for binding_rule in parse_binding_rules(
                &item.hostnames_json,
                &item.listen_ips_json,
                &item.listen_ports_json,
            ) {
                let proxy_headers = item
                    .proxy_headers_json
                    .as_ref()
                    .and_then(|json| serde_json::from_str::<HashMap<String, String>>(json).ok());
                let mut tls_cert_pem = None;
                let mut tls_key_pem = None;
                if let Some(cert_id) = &item.tls_acme_cert_id
                    && let Some(cert) = cert_map.get(cert_id)
                {
                    tls_cert_pem = cert.fullchain_pem.to_owned().or(cert.cert_pem.to_owned());
                    tls_key_pem = cert.cert_key_pem_enc.to_owned();
                }
                routes.push(SiteRoute {
                    site_id: item.id.to_owned(),
                    site_name: item.name.to_owned(),
                    binding: ListenerBinding {
                        ip: binding_rule.listen_ip,
                        port: binding_rule.listen_port,
                        tls: item.tls_enabled,
                    },
                    hostnames: binding_rule.hostnames,
                    is_default_binding: binding_rule.is_default,
                    route_mode: mode,
                    static_root: item.static_root.to_owned(),
                    proxy_upstream: item.proxy_upstream.to_owned(),
                    proxy_tls_insecure_skip_verify: item.proxy_tls_insecure_skip_verify,
                    proxy_headers,
                    tls_cert_pem,
                    tls_key_pem,
                    tls_cert_path: item.tls_cert_path.to_owned(),
                    tls_key_path: item.tls_key_path.to_owned(),
                });
            }
        }
        routes
    }

    pub fn build_routes_from_models(models: &[web_site::Model]) -> Vec<SiteRoute> {
        Self::build_routes_from_models_with_domain_certs(models, &std::collections::HashMap::new())
    }
}

fn score_hostname_match(host: &str, patterns: &[String]) -> Option<i32> {
    let mut best: Option<i32> = None;
    for pattern in patterns {
        let p = pattern.trim().to_lowercase();
        if p.is_empty() {
            continue;
        }
        let score = if p == host {

            10000 + p.len() as i32
        } else if p == "*" {
            1
        } else if let Some(suffix) = p.strip_prefix("*.") {
            if !suffix.is_empty() && host.ends_with(suffix) {
                7000 + suffix.len() as i32
            } else {
                continue;
            }
        } else if let Some(prefix) = p.strip_suffix(".*") {
            if !prefix.is_empty() && host.starts_with(prefix) {
                5000 + prefix.len() as i32
            } else {
                continue;
            }
        } else {
            continue;
        };
        match best {
            Some(current) if current >= score => {}
            _ => best = Some(score),
        }
    }
    best
}

pub fn parse_hostnames(raw: &str) -> Vec<String> {
    match serde_json::from_str::<Vec<String>>(raw) {
        Ok(values) => {
            let mut out: Vec<String> = values
                .into_iter()
                .map(|item| SiteMatcher::normalize_host(&item))
                .filter(|item| !item.is_empty())
                .collect();
            if out.is_empty() {
                out.push("*".to_string());
            }
            out.sort();
            out.dedup();
            out
        }
        Err(_) => vec!["*".to_string()],
    }
}

pub fn parse_listen_ips(raw: &str) -> Vec<String> {
    match serde_json::from_str::<Vec<String>>(raw) {
        Ok(values) => {
            let mut out: Vec<String> = values
                .into_iter()
                .map(|item| item.trim().to_string())
                .filter(|item| !item.is_empty())
                .collect();
            if out.is_empty() {
                out.push("0.0.0.0".to_string());
            }
            out.sort();
            out.dedup();
            out
        }
        Err(_) => vec!["0.0.0.0".to_string()],
    }
}

pub fn parse_listen_ports(raw: &str) -> Vec<u16> {
    match serde_json::from_str::<Vec<u16>>(raw) {
        Ok(values) => {
            let mut out: Vec<u16> = values.into_iter().filter(|port| *port > 0).collect();
            if out.is_empty() {
                out.push(80);
            }
            out.sort();
            out.dedup();
            out
        }
        Err(_) => vec![80],
    }
}

pub fn parse_binding_rules(
    hostnames_json: &str,
    listen_ips_json: &str,
    listen_ports_json: &str,
) -> Vec<BindingRule> {
    if let Ok(mut rules) = serde_json::from_str::<Vec<BindingRule>>(hostnames_json) {
        normalize_binding_rules(&mut rules);
        if !rules.is_empty() {
            return rules;
        }
    }

    let hostnames = parse_hostnames(hostnames_json);
    let ips = parse_listen_ips(listen_ips_json);
    let ports = parse_listen_ports(listen_ports_json);
    let mut rules = Vec::new();
    for ip in &ips {
        for port in &ports {
            rules.push(BindingRule {
                listen_ip: ip.to_owned(),
                listen_port: *port,
                hostnames: hostnames.to_vec(),
                is_default: false,
            });
        }
    }
    normalize_binding_rules(&mut rules);
    rules
}

pub fn normalize_binding_rules(rules: &mut Vec<BindingRule>) {
    for rule in rules.iter_mut() {
        rule.listen_ip = rule.listen_ip.trim().to_string();
        if rule.listen_ip.is_empty() {
            rule.listen_ip = "0.0.0.0".to_string();
        }
        if rule.listen_port == 0 {
            rule.listen_port = 80;
        }
        let mut hostnames: Vec<String> = rule
            .hostnames
            .iter()
            .map(|item| SiteMatcher::normalize_host(item))
            .filter(|item| !item.is_empty())
            .collect();
        if hostnames.is_empty() {
            hostnames.push("*".to_string());
        }
        hostnames.sort();
        hostnames.dedup();
        rule.hostnames = hostnames;
    }
    rules.retain(|rule| !rule.listen_ip.is_empty() && rule.listen_port > 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_listener_binding_key() {

        let binding = ListenerBinding {
            ip: "192.168.1.1".to_string(),
            port: 443,
            tls: true,
        };
        assert_eq!(binding.key(), "192.168.1.1:443:tls");

        let binding2 = ListenerBinding {
            ip: "0.0.0.0".to_string(),
            port: 80,
            tls: false,
        };
        assert_eq!(binding2.key(), "0.0.0.0:80:plain");
    }

    #[test]
    fn test_normalize_host() {

        assert_eq!(SiteMatcher::normalize_host("example.com"), "example.com");

        assert_eq!(
            SiteMatcher::normalize_host("example.com:8080"),
            "example.com"
        );

        assert_eq!(SiteMatcher::normalize_host(""), "*");

        assert_eq!(SiteMatcher::normalize_host("EXAMPLE.COM"), "example.com");

        assert_eq!(
            SiteMatcher::normalize_host("EXAMPLE.COM:443"),
            "example.com"
        );
    }

    #[test]
    fn test_score_hostname_match() -> Result<(), Box<dyn std::error::Error>> {

        let result = score_hostname_match("example.com", &["example.com".to_string()]);
        let score = result.ok_or("score should exist for exact match")?;
        assert!(
            score >= 10000,
            "exact match should have score >= 10000, got {}",
            score
        );


        let result = score_hostname_match("anything.com", &["*".to_string()]);
        assert_eq!(result, Some(1));


        let result = score_hostname_match("sub.example.com", &["*.example.com".to_string()]);
        let score = result.ok_or("score should exist for prefix wildcard")?;
        assert!(
            score >= 7000,
            "prefix wildcard should have score >= 7000, got {}",
            score
        );


        let result = score_hostname_match("other.com", &["*.example.com".to_string()]);
        assert_eq!(result, None);


        let result = score_hostname_match("www.example.com", &["www.*".to_string()]);
        let score = result.ok_or("score should exist for suffix wildcard")?;
        assert!(
            score >= 5000,
            "suffix wildcard should have score >= 5000, got {}",
            score
        );


        let result = score_hostname_match("example.com", &["www.*".to_string()]);
        assert_eq!(result, None);


        let result = score_hostname_match("example.com", &["other.com".to_string()]);
        assert_eq!(result, None);
        Ok(())
    }

    #[test]
    fn test_parse_hostnames() {

        let result = parse_hostnames(r#"["example.com", "test.org"]"#);
        assert_eq!(result, vec!["example.com", "test.org"]);


        let result = parse_hostnames("not valid json");
        assert_eq!(result, vec!["*".to_string()]);


        let result = parse_hostnames("[]");
        assert_eq!(result, vec!["*".to_string()]);


        let result = parse_hostnames(r#"["example.com:8080", "test.org:443"]"#);
        assert_eq!(result, vec!["example.com", "test.org"]);
    }

    #[test]
    fn test_parse_listen_ips() {

        let result = parse_listen_ips(r#"["192.168.1.1", "10.0.0.1"]"#);
        assert_eq!(result, vec!["10.0.0.1", "192.168.1.1"]);


        let result = parse_listen_ips("not valid");
        assert_eq!(result, vec!["0.0.0.0"]);


        let result = parse_listen_ips("[]");
        assert_eq!(result, vec!["0.0.0.0"]);


        let result = parse_listen_ips(r#"[ "192.168.1.1" ]"#);
        assert_eq!(result, vec!["192.168.1.1"]);
    }

    #[test]
    fn test_parse_listen_ports() {

        let result = parse_listen_ports(r#"[80, 443, 8080]"#);
        assert_eq!(result, vec![80, 443, 8080]);


        let result = parse_listen_ports("not valid");
        assert_eq!(result, vec![80]);


        let result = parse_listen_ports("[]");
        assert_eq!(result, vec![80]);


        let result = parse_listen_ports(r#"[0, 80, 443, 0]"#);
        assert_eq!(result, vec![80, 443]);
    }

    #[test]
    fn test_normalize_binding_rules() -> Result<(), Box<dyn std::error::Error>> {

        let mut rules = vec![BindingRule {
            listen_ip: "".to_string(),
            listen_port: 80,
            hostnames: vec!["example.com".to_string()],
            is_default: false,
        }];
        normalize_binding_rules(&mut rules);
        let first_rule = rules.first().ok_or("rules should not be empty")?;
        assert_eq!(first_rule.listen_ip, "0.0.0.0");


        let mut rules = vec![BindingRule {
            listen_ip: "192.168.1.1".to_string(),
            listen_port: 0,
            hostnames: vec!["example.com".to_string()],
            is_default: false,
        }];
        normalize_binding_rules(&mut rules);
        let first_rule = rules.first().ok_or("rules should not be empty")?;
        assert_eq!(first_rule.listen_port, 80);


        let mut rules = vec![BindingRule {
            listen_ip: "192.168.1.1".to_string(),
            listen_port: 80,
            hostnames: vec!["EXAMPLE.COM".to_string(), "Test.Org:443".to_string()],
            is_default: false,
        }];
        normalize_binding_rules(&mut rules);
        let first_rule = rules.first().ok_or("rules should not be empty")?;
        assert_eq!(first_rule.hostnames, vec!["example.com", "test.org"]);
        Ok(())
    }

    #[test]
    fn test_site_matcher_integration() -> Result<(), Box<dyn std::error::Error>> {
        let matcher = SiteMatcher::new();


        let routes = vec![
            SiteRoute {
                site_id: "site1".to_string(),
                site_name: "Site 1".to_string(),
                binding: ListenerBinding {
                    ip: "0.0.0.0".to_string(),
                    port: 80,
                    tls: false,
                },
                hostnames: vec!["example.com".to_string()],
                is_default_binding: false,
                route_mode: SiteRouteMode::Static,
                static_root: Some("/var/www".to_string()),
                proxy_upstream: None,
                proxy_tls_insecure_skip_verify: false,
                proxy_headers: None,
                tls_cert_pem: None,
                tls_key_pem: None,
                tls_cert_path: None,
                tls_key_path: None,
            },
            SiteRoute {
                site_id: "site2".to_string(),
                site_name: "Site 2".to_string(),
                binding: ListenerBinding {
                    ip: "0.0.0.0".to_string(),
                    port: 80,
                    tls: false,
                },
                hostnames: vec!["default.com".to_string()],
                is_default_binding: true,
                route_mode: SiteRouteMode::Static,
                static_root: Some("/var/default".to_string()),
                proxy_upstream: None,
                proxy_tls_insecure_skip_verify: false,
                proxy_headers: None,
                tls_cert_pem: None,
                tls_key_pem: None,
                tls_cert_path: None,
                tls_key_path: None,
            },
        ];
        matcher.replace_all(routes);


        let bindings = matcher.list_bindings();
        assert_eq!(bindings.len(), 1);
        let first_binding = bindings.first().ok_or("bindings should not be empty")?;
        assert_eq!(first_binding.port, 80);


        let result = matcher.match_route("0.0.0.0", 80, false, "example.com");
        let matched = result.ok_or("exact host should match")?;
        assert_eq!(matched.route.site_id, "site1");


        let result = matcher.match_route("0.0.0.0", 80, false, "unknown.com");
        let matched = result.ok_or("fallback route should match")?;
        assert_eq!(matched.route.site_id, "site2");
        Ok(())
    }

    #[test]
    fn build_routes_allows_tls_pem_from_domain_certificate_map() {
        let now = chrono::Utc::now();
        let site = web_site::Model {
            id: "site-tls".to_string(),
            name: "site-tls".to_string(),
            enabled: true,
            listen_ips_json: "[\"0.0.0.0\"]".to_string(),
            listen_ports_json: "[443]".to_string(),
            hostnames_json: "[\"example.com\"]".to_string(),
            tls_enabled: true,
            tls_acme_cert_id: Some("cert-1".to_string()),
            tls_cert_path: None,
            tls_key_path: None,
            route_mode: "static".to_string(),
            static_root: Some("/srv/www".to_string()),
            proxy_upstream: None,
            proxy_tls_insecure_skip_verify: false,
            proxy_headers_json: None,
            created_at: now,
            updated_at: now,
        };

        let cert = crate::entities::domain_certificate::Model {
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
            account_key_pem_enc: None,
            cert_key_pem_enc: Some("KEY-PEM".to_string()),
            cert_pem: Some("CERT-PEM".to_string()),
            fullchain_pem: Some("FULLCHAIN-PEM".to_string()),
            export_path: None,
            expires_at: None,
            last_issue_at: None,
            last_renew_at: None,
            last_status: None,
            last_error: None,
            created_at: now,
            updated_at: now,
        };

        let mut cert_map = std::collections::HashMap::new();
        cert_map.insert("cert-1".to_string(), cert);

        let routes = SiteMatcher::build_routes_from_models_with_domain_certs(&[site], &cert_map);
        assert_eq!(routes.len(), 1);
        assert_eq!(routes[0].tls_cert_pem.as_deref(), Some("FULLCHAIN-PEM"));
        assert_eq!(routes[0].tls_key_pem.as_deref(), Some("KEY-PEM"));
    }
}
