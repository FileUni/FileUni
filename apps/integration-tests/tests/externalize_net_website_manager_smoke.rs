mod common;

use std::fs;

use common::TestServer;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn externalize_net_website_manager_smoke_covers_site_crud() -> Result<(), String> {
    let server = TestServer::start_feature_modules().await?;
    let admin = server.login(common::INITIAL_ADMIN_PASSWORD).await?;

    let site_root = server.runtime_dir().join("site-static");
    fs::create_dir_all(&site_root)
        .map_err(|e| format!("failed to create site root '{}': {e}", site_root.display()))?;

    let created_site = admin
        .post_json(
            "/api/v1/admin/externalize-net/sites",
            json!({
                "name": "smoke-site",
                "enabled": true,
                "bindings": [
                    {
                        "listen_ip": "127.0.0.1",
                        "listen_port": 18080,
                        "hostnames": [],
                        "is_default": true
                    }
                ],
                "tls_enabled": false,
                "tls_acme_cert_id": null,
                "tls_cert_path": null,
                "tls_key_path": null,
                "route_mode": "static",
                "static_root": site_root.to_string_lossy().to_string(),
                "proxy_upstream": null,
                "proxy_tls_insecure_skip_verify": false,
                "proxy_headers_json": null
            }),
        )
        .await?;
    let site_id = created_site["id"]
        .as_str()
        .ok_or_else(|| format!("missing website id: {created_site}"))?
        .to_string();

    let websites = admin
        .get_json("/api/v1/admin/externalize-net/sites")
        .await?;
    let website_list = websites
        .as_array()
        .ok_or_else(|| format!("unexpected website list payload: {websites}"))?;
    if !website_list
        .iter()
        .any(|site| site["id"].as_str() == Some(site_id.as_str()))
    {
        return Err(format!("created website missing in list: {websites}"));
    }

    admin
        .put_json(
            &format!("/api/v1/admin/externalize-net/sites/{site_id}"),
            json!({
                "name": "smoke-site-updated",
                "enabled": false,
                "bindings": [
                    {
                        "listen_ip": "127.0.0.1",
                        "listen_port": 18080,
                        "hostnames": [],
                        "is_default": true
                    }
                ],
                "tls_enabled": false,
                "tls_acme_cert_id": null,
                "tls_cert_path": null,
                "tls_key_path": null,
                "route_mode": "static",
                "static_root": site_root.to_string_lossy().to_string(),
                "proxy_upstream": null,
                "proxy_tls_insecure_skip_verify": false,
                "proxy_headers_json": null
            }),
        )
        .await?;

    admin
        .delete_json(
            &format!("/api/v1/admin/externalize-net/sites/{site_id}"),
            json!({}),
        )
        .await?;

    Ok(())
}
