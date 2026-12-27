mod common;

use std::fs;

use common::TestServer;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn externalize_net_acme_ddns_smoke_covers_provider_ddns_and_cert_crud() -> Result<(), String>
{
    let server = TestServer::start_feature_modules().await?;
    let admin = server.login(common::INITIAL_ADMIN_PASSWORD).await?;

    let provider_profiles = admin
        .get_json("/api/v1/admin/externalize-net/providers/profiles")
        .await?;
    let profiles = provider_profiles
        .as_array()
        .ok_or_else(|| format!("unexpected provider profiles payload: {provider_profiles}"))?;
    if profiles.is_empty() {
        return Err("externalize-net provider profiles should not be empty".to_string());
    }

    let provider_account = admin
        .post_json(
            "/api/v1/admin/externalize-net/providers/accounts",
            json!({
                "name": "smoke-aws",
                "provider_key": "aws",
                "credential_json_enc": r#"{"access_key_id":"akid","secret_access_key":"secret","hosted_zone_id":"Z123456789"}"#,
                "config_json": "{}",
                "enabled": true
            }),
        )
        .await?;
    let provider_account_id = provider_account["id"]
        .as_str()
        .ok_or_else(|| format!("missing provider account id: {provider_account}"))?
        .to_string();

    let ddns_entry = admin
        .post_json(
            "/api/v1/admin/externalize-net/ddns/entries",
            json!({
                "name": "smoke-ddns",
                "enabled": true,
                "provider_account_id": provider_account_id.clone(),
                "zone": "example.com",
                "host": "home",
                "fqdn": "home.example.com",
                "ttl": 60,
                "proxied": false,
                "ipv4_enabled": true,
                "ipv6_enabled": false,
                "ipv4_source_json": "{}",
                "ipv6_source_json": "{}",
                "webhook_json": "{}",
                "force_update": false
            }),
        )
        .await?;
    let ddns_entry_id = ddns_entry["id"]
        .as_str()
        .ok_or_else(|| format!("missing ddns entry id: {ddns_entry}"))?
        .to_string();

    admin
        .put_json(
            &format!("/api/v1/admin/externalize-net/ddns/entries/{ddns_entry_id}"),
            json!({
                "name": "smoke-ddns-updated",
                "enabled": false,
                "provider_account_id": provider_account_id.clone(),
                "zone": "example.com",
                "host": "home",
                "fqdn": "home.example.com",
                "ttl": 60,
                "proxied": false,
                "ipv4_enabled": true,
                "ipv6_enabled": false,
                "ipv4_source_json": "{}",
                "ipv6_source_json": "{}",
                "webhook_json": "{}",
                "force_update": true
            }),
        )
        .await?;

    admin
        .delete_json(
            &format!("/api/v1/admin/externalize-net/ddns/entries/{ddns_entry_id}"),
            json!({}),
        )
        .await?;

    let cert_webroot = server.runtime_dir().join("acme-webroot");
    let cert_export = server.runtime_dir().join("acme-export");
    fs::create_dir_all(&cert_webroot).map_err(|e| {
        format!(
            "failed to create acme webroot '{}': {e}",
            cert_webroot.display()
        )
    })?;
    fs::create_dir_all(&cert_export).map_err(|e| {
        format!(
            "failed to create acme export '{}': {e}",
            cert_export.display()
        )
    })?;

    let cert = admin
        .post_json(
            "/api/v1/admin/externalize-net/certs",
            json!({
                "name": "smoke-cert",
                "enabled": true,
                "auto_renew": true,
                "ca_provider": "letsencrypt-staging",
                "challenge_type": "http01",
                "domains_json": r#"["example.com"]"#,
                "provider_account_id": null,
                "dns_config_json": format!(r#"{{"webroot":"{}"}}"#, cert_webroot.to_string_lossy()),
                "account_email": "admin@example.com",
                "export_path": cert_export.to_string_lossy().to_string()
            }),
        )
        .await?;
    let cert_id = cert["id"]
        .as_str()
        .ok_or_else(|| format!("missing cert id: {cert}"))?
        .to_string();

    admin
        .put_json(
            &format!("/api/v1/admin/externalize-net/certs/{cert_id}"),
            json!({
                "name": "smoke-cert-updated",
                "enabled": false,
                "auto_renew": false,
                "ca_provider": "letsencrypt-staging",
                "challenge_type": "http01",
                "domains_json": r#"["example.com"]"#,
                "provider_account_id": null,
                "dns_config_json": format!(r#"{{"webroot":"{}"}}"#, cert_webroot.to_string_lossy()),
                "account_email": "admin@example.com",
                "export_path": cert_export.to_string_lossy().to_string()
            }),
        )
        .await?;

    admin
        .delete_json(
            &format!("/api/v1/admin/externalize-net/certs/{cert_id}"),
            json!({}),
        )
        .await?;

    admin
        .delete_json(
            &format!(
                "/api/v1/admin/externalize-net/providers/accounts/{}",
                provider_account_id
            ),
            json!({}),
        )
        .await?;

    Ok(())
}
