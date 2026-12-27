mod common;

use std::fs;
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use common::{AuthenticatedClient, TestServer, TestServerOptions};
use serde_json::json;

const REAL_TEST_ENABLE_ENV: &str = "FILEUNI_RUN_REAL_DOMAIN_TESTS";
const CLOUDFLARE_TOKEN_ENV: &str = "TOKEN_CF";
const ZEROSSL_EAB_KID_ENV: &str = "TOKEN_ZEROSS_EAB_KID";
const ZEROSSL_EAB_KEY_ENV: &str = "TOKEN_ZEROSS_EAB_KEY";

const DDNS_FQDN: &str = "ddns-cicd-intergraton-test.fileuni.nascore.eu.org";
const STATIC_FQDN: &str = "acme-static-cicd-test.fileuni.nascore.eu.org";
const PROXY_FQDN: &str = "acme-proxy-cicd-test.fileuni.nascore.eu.org";
const CERT_ACCOUNT_EMAIL: &str = "cicd-test@nascore.eu.org";

const DDNS_WAIT_TIMEOUT: Duration = Duration::from_secs(240);
const HTTPS_WAIT_TIMEOUT: Duration = Duration::from_secs(60);

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires real Cloudflare/ZeroSSL credentials and external DNS"]
async fn real_ddns_cloudflare_updates_domain_and_prints_ping() -> Result<(), String> {
    if !real_domain_tests_enabled() {
        eprintln!(
            "skipped real ddns integration test: set {}=1 to enable",
            REAL_TEST_ENABLE_ENV
        );
        return Ok(());
    }

    let cloudflare_token = required_env(CLOUDFLARE_TOKEN_ENV)?;
    let managed_zone =
        discover_cloudflare_managed_zone(cloudflare_token.as_str(), DDNS_FQDN).await?;
    let ddns_host = derive_record_host(&managed_zone, DDNS_FQDN)?;
    let server = TestServer::start_with_options(
        TestServerOptions::feature_modules().with_client_timeout_secs(180),
    )
    .await?;
    let admin = server.login(common::INITIAL_ADMIN_PASSWORD).await?;

    let provider_account_id =
        create_cloudflare_provider_account(&admin, "real-cf-ddns", cloudflare_token.as_str())
            .await?;

    let ddns_entry = admin
        .post_json(
            "/api/v1/admin/externalize-net/ddns/entries",
            json!({
                "name": "real-ddns-cloudflare",
                "enabled": true,
                "provider_account_id": provider_account_id,
                "zone": managed_zone,
                "host": ddns_host,
                "fqdn": DDNS_FQDN,
                "ttl": 60,
                "proxied": false,
                "ipv4_enabled": true,
                "ipv6_enabled": false,
                "ipv4_source_json": r#"{"type":"url","urls":["https://api.ipify.org","https://ipv4.icanhazip.com"]}"#,
                "ipv6_source_json": "{}",
                "webhook_json": "{}",
                "force_update": true
            }),
        )
        .await?;
    let ddns_entry_id = ddns_entry["id"]
        .as_str()
        .ok_or_else(|| format!("missing ddns entry id: {ddns_entry}"))?
        .to_string();

    let run_result = admin
        .post_json(
            &format!("/api/v1/admin/externalize-net/ddns/entries/{ddns_entry_id}/run"),
            json!({}),
        )
        .await?;
    println!("real ddns run result: {run_result}");

    let check = wait_for_ddns_alignment(&admin, ddns_entry_id.as_str(), DDNS_WAIT_TIMEOUT).await?;
    let desired_ipv4 = check["desired_ipv4"]
        .as_str()
        .ok_or_else(|| format!("missing desired_ipv4 in ddns check result: {check}"))?;
    let dns_ipv4 = check["dns_ipv4"]
        .as_array()
        .ok_or_else(|| format!("missing dns_ipv4 array in ddns check result: {check}"))?
        .iter()
        .filter_map(|item| item.as_str())
        .collect::<Vec<_>>();
    if !dns_ipv4.contains(&desired_ipv4) {
        return Err(format!(
            "real ddns dns result does not contain desired IPv4 {}: {:?}",
            desired_ipv4, dns_ipv4
        ));
    }

    print_ping_output(DDNS_FQDN)?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires real Cloudflare/ZeroSSL credentials and external DNS"]
async fn real_zerossl_cloudflare_certificate_can_be_used_by_externalize_net_website_manager()
-> Result<(), String> {
    if !real_domain_tests_enabled() {
        eprintln!(
            "skipped real acme integration test: set {}=1 to enable",
            REAL_TEST_ENABLE_ENV
        );
        return Ok(());
    }

    let cloudflare_token = required_env(CLOUDFLARE_TOKEN_ENV)?;
    let zerossl_eab_kid = required_env(ZEROSSL_EAB_KID_ENV)?;
    let zerossl_eab_key = required_env(ZEROSSL_EAB_KEY_ENV)?;
    let managed_zone =
        discover_cloudflare_managed_zone(cloudflare_token.as_str(), STATIC_FQDN).await?;

    let server = TestServer::start_with_options(
        TestServerOptions::feature_modules().with_client_timeout_secs(600),
    )
    .await?;
    let admin = server.login(common::INITIAL_ADMIN_PASSWORD).await?;

    let provider_account_id =
        create_cloudflare_provider_account(&admin, "real-cf-acme", cloudflare_token.as_str())
            .await?;
    let zerossl_account_id = create_zerossl_account(
        &admin,
        "real-zerossl-eab",
        zerossl_eab_kid.as_str(),
        zerossl_eab_key.as_str(),
    )
    .await?;

    let cert = admin
        .post_json(
            "/api/v1/admin/externalize-net/certs",
            json!({
                "name": "real-zerossl-cloudflare-cert",
                "enabled": true,
                "auto_renew": false,
                "ca_provider": "zerossl",
                "challenge_type": "dns01",
                "domains_json": format!(r#"["{}","{}"]"#, STATIC_FQDN, PROXY_FQDN),
                "provider_account_id": provider_account_id,
                "dns_config_json": format!(r#"{{"dns_zone":"{}","zerossl_account_id":"{}"}}"#, managed_zone, zerossl_account_id),
                "account_email": CERT_ACCOUNT_EMAIL,
                "export_path": ""
            }),
        )
        .await?;
    let cert_id = cert["id"]
        .as_str()
        .ok_or_else(|| format!("missing certificate id: {cert}"))?
        .to_string();

    let preflight = admin
        .post_json(
            &format!("/api/v1/admin/externalize-net/certs/{cert_id}/check"),
            json!({}),
        )
        .await?;
    if preflight["overall_status"].as_str() != Some("ok") {
        return Err(format!(
            "unexpected certificate preflight result: {preflight}"
        ));
    }

    let dns01_test = admin
        .post_json(
            &format!("/api/v1/admin/externalize-net/certs/{cert_id}/test-dns01"),
            json!({}),
        )
        .await?;
    if dns01_test["status"].as_str() != Some("success") {
        return Err(format!("unexpected dns01 test result: {dns01_test}"));
    }

    let run_response = admin
        .post_json_raw(
            &format!("/api/v1/admin/externalize-net/certs/{cert_id}/run"),
            json!({}),
        )
        .await?;
    let run_status = run_response.status();
    let run_body = run_response
        .text()
        .await
        .map_err(|e| format!("failed to read real acme run response body: {e}"))?;
    let run_result: serde_json::Value = serde_json::from_str(&run_body).map_err(|e| {
        format!("failed to parse real acme run response JSON: {e}; body={run_body}")
    })?;
    if !run_status.is_success() {
        let is_transient_zerossl_response = run_result["biz_code"].as_str()
            == Some("OPERATION_NOT_SUPPORTED")
            && run_result["msg"]
                .as_str()
                .is_some_and(|msg| msg.contains("failed to (de)serialize JSON"));
        if is_transient_zerossl_response {
            eprintln!(
                "skipped real acme issuance after ZeroSSL returned a non-JSON upstream response: {}",
                run_result
            );
            return Ok(());
        }
        return Err(format!(
            "real acme run failed with status {}: {}",
            run_status, run_result
        ));
    }
    println!("real acme run result: {run_result}");

    let certificate_material = admin
        .get_json(&format!(
            "/api/v1/admin/externalize-net/certs/{cert_id}/download"
        ))
        .await?;
    let fullchain = certificate_material["fullchain_pem"]
        .as_str()
        .ok_or_else(|| format!("missing fullchain pem after acme run: {certificate_material}"))?;
    if !fullchain.contains("BEGIN CERTIFICATE") {
        return Err("acme certificate download does not contain PEM certificate".to_string());
    }
    if certificate_material["has_private_key"].as_bool() != Some(true) {
        return Err(format!(
            "acme certificate private key missing after run: {certificate_material}"
        ));
    }

    let static_root = server.runtime_dir().join("real-acme-static-site");
    fs::create_dir_all(&static_root).map_err(|e| {
        format!(
            "failed to create static website root '{}': {e}",
            static_root.display()
        )
    })?;
    fs::write(
        static_root.join("index.html"),
        "fileuni real acme static site ok",
    )
    .map_err(|e| {
        format!(
            "failed to write static site content under '{}': {e}",
            static_root.display()
        )
    })?;

    let static_port = reserve_local_port()?;
    let static_site = admin
        .post_json(
            "/api/v1/admin/externalize-net/sites",
            json!({
                "name": "real-acme-static-site",
                "enabled": true,
                "bindings": [
                    {
                        "listen_ip": "127.0.0.1",
                        "listen_port": static_port,
                        "hostnames": [STATIC_FQDN],
                        "is_default": false
                    }
                ],
                "tls_enabled": true,
                "tls_acme_cert_id": cert_id,
                "tls_cert_path": null,
                "tls_key_path": null,
                "route_mode": "static",
                "static_root": static_root.to_string_lossy().to_string(),
                "proxy_upstream": null,
                "proxy_tls_insecure_skip_verify": false,
                "proxy_headers_json": null
            }),
        )
        .await?;
    let static_site_id = static_site["id"]
        .as_str()
        .ok_or_else(|| format!("missing static website id: {static_site}"))?
        .to_string();
    wait_for_curl_https_body(
        STATIC_FQDN,
        static_port,
        "/",
        "fileuni real acme static site ok",
        HTTPS_WAIT_TIMEOUT,
    )
    .map_err(|e| format!("{}\nserver logs:\n{}", e, server.server_logs()))?;

    let proxy_root = server.runtime_dir().join("real-acme-proxy-site");
    fs::create_dir_all(&proxy_root).map_err(|e| {
        format!(
            "failed to create proxy website root '{}': {e}",
            proxy_root.display()
        )
    })?;
    fs::write(
        proxy_root.join("proxy-target.txt"),
        "fileuni real acme proxy site ok",
    )
    .map_err(|e| {
        format!(
            "failed to write proxy site content under '{}': {e}",
            proxy_root.display()
        )
    })?;
    let python_server = PythonHttpServer::start(&proxy_root)?;
    python_server.wait_until_ready(Duration::from_secs(10))?;

    let upstream_test = admin
        .post_json(
            "/api/v1/admin/externalize-net/test-upstream",
            json!({ "upstream": python_server.url() }),
        )
        .await?;
    if upstream_test["success"].as_bool() != Some(true) {
        return Err(format!(
            "unexpected proxy upstream test result: {upstream_test}"
        ));
    }

    let proxy_port = reserve_local_port()?;
    let proxy_site = admin
        .post_json(
            "/api/v1/admin/externalize-net/sites",
            json!({
                "name": "real-acme-proxy-site",
                "enabled": true,
                "bindings": [
                    {
                        "listen_ip": "127.0.0.1",
                        "listen_port": proxy_port,
                        "hostnames": [PROXY_FQDN],
                        "is_default": false
                    }
                ],
                "tls_enabled": true,
                "tls_acme_cert_id": cert_id,
                "tls_cert_path": null,
                "tls_key_path": null,
                "route_mode": "proxy",
                "static_root": null,
                "proxy_upstream": python_server.url(),
                "proxy_tls_insecure_skip_verify": false,
                "proxy_headers_json": null
            }),
        )
        .await?;
    let proxy_site_id = proxy_site["id"]
        .as_str()
        .ok_or_else(|| format!("missing proxy website id: {proxy_site}"))?
        .to_string();
    wait_for_curl_https_body(
        PROXY_FQDN,
        proxy_port,
        "/proxy-target.txt",
        "fileuni real acme proxy site ok",
        HTTPS_WAIT_TIMEOUT,
    )
    .map_err(|e| format!("{}\nserver logs:\n{}", e, server.server_logs()))?;

    let reload = admin
        .post_json("/api/v1/admin/externalize-net/reload", json!({}))
        .await?;
    println!("website runtime reload result: {reload}");
    wait_for_curl_https_body(
        STATIC_FQDN,
        static_port,
        "/",
        "fileuni real acme static site ok",
        HTTPS_WAIT_TIMEOUT,
    )
    .map_err(|e| format!("{}\nserver logs:\n{}", e, server.server_logs()))?;
    wait_for_curl_https_body(
        PROXY_FQDN,
        proxy_port,
        "/proxy-target.txt",
        "fileuni real acme proxy site ok",
        HTTPS_WAIT_TIMEOUT,
    )
    .map_err(|e| format!("{}\nserver logs:\n{}", e, server.server_logs()))?;

    admin
        .put_json(
            &format!("/api/v1/admin/externalize-net/sites/{static_site_id}"),
            json!({
                "name": "real-acme-static-site-updated",
                "enabled": true,
                "bindings": [
                    {
                        "listen_ip": "127.0.0.1",
                        "listen_port": static_port,
                        "hostnames": [STATIC_FQDN],
                        "is_default": false
                    }
                ],
                "tls_enabled": true,
                "tls_acme_cert_id": cert_id,
                "tls_cert_path": null,
                "tls_key_path": null,
                "route_mode": "static",
                "static_root": static_root.to_string_lossy().to_string(),
                "proxy_upstream": null,
                "proxy_tls_insecure_skip_verify": false,
                "proxy_headers_json": null
            }),
        )
        .await?;
    admin
        .put_json(
            &format!("/api/v1/admin/externalize-net/sites/{proxy_site_id}"),
            json!({
                "name": "real-acme-proxy-site-updated",
                "enabled": true,
                "bindings": [
                    {
                        "listen_ip": "127.0.0.1",
                        "listen_port": proxy_port,
                        "hostnames": [PROXY_FQDN],
                        "is_default": false
                    }
                ],
                "tls_enabled": true,
                "tls_acme_cert_id": cert_id,
                "tls_cert_path": null,
                "tls_key_path": null,
                "route_mode": "proxy",
                "static_root": null,
                "proxy_upstream": python_server.url(),
                "proxy_tls_insecure_skip_verify": false,
                "proxy_headers_json": null
            }),
        )
        .await?;

    wait_for_curl_https_body(
        STATIC_FQDN,
        static_port,
        "/",
        "fileuni real acme static site ok",
        HTTPS_WAIT_TIMEOUT,
    )
    .map_err(|e| format!("{}\nserver logs:\n{}", e, server.server_logs()))?;
    wait_for_curl_https_body(
        PROXY_FQDN,
        proxy_port,
        "/proxy-target.txt",
        "fileuni real acme proxy site ok",
        HTTPS_WAIT_TIMEOUT,
    )
    .map_err(|e| format!("{}\nserver logs:\n{}", e, server.server_logs()))?;

    Ok(())
}

fn real_domain_tests_enabled() -> bool {
    std::env::var(REAL_TEST_ENABLE_ENV)
        .map(|value| matches!(value.trim(), "1" | "true" | "TRUE" | "yes" | "YES"))
        .unwrap_or(false)
}

fn required_env(name: &str) -> Result<String, String> {
    let value = std::env::var(name)
        .map_err(|_| format!("required environment variable '{}' is missing", name))?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(format!("required environment variable '{}' is empty", name));
    }
    Ok(trimmed.to_string())
}

async fn discover_cloudflare_managed_zone(api_token: &str, fqdn: &str) -> Result<String, String> {
    yh_rust_crypto::install_default_provider()
        .map_err(|e| format!("failed to install rustls crypto provider for zone discovery: {e}"))?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("failed to build cloudflare discovery client: {e}"))?;
    let labels = fqdn.trim_end_matches('.').split('.').collect::<Vec<_>>();
    if labels.len() < 2 {
        return Err(format!("fqdn '{}' is not valid for zone discovery", fqdn));
    }
    for start in 1..labels.len().saturating_sub(1) {
        let candidate = labels[start..].join(".");
        let url = reqwest::Url::parse_with_params(
            "https://api.cloudflare.com/client/v4/zones",
            &[("name", candidate.as_str()), ("per_page", "1")],
        )
        .map_err(|e| format!("failed to build cloudflare discovery url: {e}"))?;
        let response = client
            .get(url)
            .bearer_auth(api_token)
            .send()
            .await
            .map_err(|e| {
                format!(
                    "cloudflare zone discovery request failed for '{}': {e}",
                    candidate
                )
            })?;
        let status = response.status();
        let body: serde_json::Value = response.json().await.map_err(|e| {
            format!(
                "cloudflare zone discovery parse failed for '{}': {e}",
                candidate
            )
        })?;
        if !status.is_success() {
            return Err(format!(
                "cloudflare zone discovery returned status {} for '{}': {}",
                status, candidate, body
            ));
        }
        let matched = body
            .get("result")
            .and_then(|value| value.as_array())
            .and_then(|rows| rows.first())
            .and_then(|row| row.get("name"))
            .and_then(|value| value.as_str())
            .map(str::to_string);
        if let Some(zone_name) = matched {
            println!(
                "resolved cloudflare managed zone for {} => {}",
                fqdn, zone_name
            );
            return Ok(zone_name);
        }
    }
    Err(format!(
        "failed to discover cloudflare managed zone for '{}'",
        fqdn
    ))
}

fn derive_record_host(zone: &str, fqdn: &str) -> Result<String, String> {
    let normalized_zone = zone.trim_end_matches('.');
    let normalized_fqdn = fqdn.trim_end_matches('.');
    if normalized_fqdn == normalized_zone {
        return Ok("@".to_string());
    }
    let suffix = format!(".{}", normalized_zone);
    let host = normalized_fqdn
        .strip_suffix(&suffix)
        .ok_or_else(|| format!("fqdn '{}' does not belong to zone '{}'", fqdn, zone))?;
    if host.is_empty() {
        return Ok("@".to_string());
    }
    Ok(host.to_string())
}

async fn create_cloudflare_provider_account(
    admin: &AuthenticatedClient,
    name: &str,
    api_token: &str,
) -> Result<String, String> {
    let provider_account = admin
        .post_json(
            "/api/v1/admin/externalize-net/providers/accounts",
            json!({
                "name": name,
                "provider_key": "cloudflare",
                "credential_json_enc": serde_json::to_string(&json!({"api_token": api_token}))
                    .map_err(|e| format!("failed to serialize cloudflare credential json: {e}"))?,
                "config_json": "{}",
                "enabled": true
            }),
        )
        .await?;
    provider_account["id"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("missing cloudflare provider account id: {provider_account}"))
}

async fn create_zerossl_account(
    admin: &AuthenticatedClient,
    name: &str,
    eab_kid: &str,
    eab_hmac_key: &str,
) -> Result<String, String> {
    let account = admin
        .post_json(
            "/api/v1/admin/externalize-net/zerossl/accounts",
            json!({
                "name": name,
                "enabled": true,
                "eab_kid": eab_kid,
                "eab_hmac_key": eab_hmac_key
            }),
        )
        .await?;
    account["id"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("missing zerossl account id: {account}"))
}

async fn wait_for_ddns_alignment(
    admin: &AuthenticatedClient,
    ddns_entry_id: &str,
    timeout: Duration,
) -> Result<serde_json::Value, String> {
    let deadline = Instant::now() + timeout;
    loop {
        let check = admin
            .post_json(
                &format!("/api/v1/admin/externalize-net/ddns/entries/{ddns_entry_id}/check"),
                json!({}),
            )
            .await?;
        let desired_ipv4 = check["desired_ipv4"].as_str();
        let dns_ipv4 = check["dns_ipv4"].as_array();
        let aligned = desired_ipv4.is_some_and(|desired| {
            dns_ipv4.is_some_and(|rows| rows.iter().any(|item| item.as_str() == Some(desired)))
        });
        if aligned {
            return Ok(check);
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "timed out waiting for DDNS record '{}' to align with desired IP: {}",
                ddns_entry_id, check
            ));
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

fn print_ping_output(fqdn: &str) -> Result<(), String> {
    let output = Command::new("ping")
        .args(["-c", "2", "-W", "5", fqdn])
        .output()
        .map_err(|e| format!("failed to execute ping for '{}': {e}", fqdn))?;
    println!(
        "ping stdout for {}:\n{}",
        fqdn,
        String::from_utf8_lossy(&output.stdout)
    );
    println!(
        "ping stderr for {}:\n{}",
        fqdn,
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

fn wait_for_curl_https_body(
    host: &str,
    port: u16,
    path: &str,
    expected_body: &str,
    timeout: Duration,
) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    loop {
        match curl_resolved_https(host, port, path) {
            Ok(body) if body.contains(expected_body) => {
                println!(
                    "curl body for https://{}:{}{} => {}",
                    host, port, path, body
                );
                return Ok(());
            }
            Ok(_) | Err(_) => {
                if Instant::now() >= deadline {
                    let last = curl_resolved_https(host, port, path)
                        .unwrap_or_else(|error| format!("<curl failed: {}>", error));
                    return Err(format!(
                        "timed out waiting for https://{}:{}{} to return expected body '{}': {}",
                        host, port, path, expected_body, last
                    ));
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    }
}

fn curl_resolved_https(host: &str, port: u16, path: &str) -> Result<String, String> {
    let output = Command::new("curl")
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--insecure",
            "--noproxy",
            "*",
            "--max-time",
            "15",
            "--resolve",
            &format!("{}:{}:127.0.0.1", host, port),
            &format!("https://{}:{}{}", host, port, path),
        ])
        .output()
        .map_err(|e| {
            format!(
                "failed to execute curl for '{}:{}{}': {e}",
                host, port, path
            )
        })?;
    if !output.status.success() {
        return Err(format!(
            "curl exited with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    String::from_utf8(output.stdout).map_err(|e| {
        format!(
            "curl output is not valid UTF-8 for '{}:{}{}': {e}",
            host, port, path
        )
    })
}

fn reserve_local_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("failed to reserve local port: {e}"))?;
    listener
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|e| format!("failed to read reserved local port: {e}"))
}

struct PythonHttpServer {
    child: Child,
    url: String,
    port: u16,
}

impl PythonHttpServer {
    fn start(root: &Path) -> Result<Self, String> {
        let port = reserve_local_port()?;
        let python = find_python_command()?;
        let stdout = Stdio::null();
        let stderr = Stdio::null();
        let child = Command::new(&python)
            .args([
                "-m",
                "http.server",
                &port.to_string(),
                "--bind",
                "127.0.0.1",
                "--directory",
                root.to_string_lossy().as_ref(),
            ])
            .stdout(stdout)
            .stderr(stderr)
            .spawn()
            .map_err(|e| format!("failed to start python http.server with '{}': {e}", python))?;
        Ok(Self {
            child,
            url: format!("http://127.0.0.1:{port}"),
            port,
        })
    }

    fn url(&self) -> &str {
        &self.url
    }

    fn wait_until_ready(&self, timeout: Duration) -> Result<(), String> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if std::net::TcpStream::connect_timeout(
                &std::net::SocketAddr::from(([127, 0, 0, 1], self.port)),
                Duration::from_millis(300),
            )
            .is_ok()
            {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err(format!(
            "python http.server did not become ready on port {}",
            self.port
        ))
    }
}

impl Drop for PythonHttpServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn find_python_command() -> Result<String, String> {
    for candidate in ["python3", "python"] {
        let status = Command::new(candidate)
            .args(["--version"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if let Ok(status) = status
            && status.success()
        {
            return Ok(candidate.to_string());
        }
    }
    Err("python3/python is required for the real website proxy integration test".to_string())
}
