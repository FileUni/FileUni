mod common;

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use common::TestServer;
use serde_json::{Value, json};

const WEBHOOK_WAIT_TIMEOUT: Duration = Duration::from_secs(15);

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acme_ddns_callback_smoke_covers_test_dns_plan_and_run_all() -> Result<(), String> {
    let server = TestServer::start_feature_modules().await?;
    let admin = server.login(common::INITIAL_ADMIN_PASSWORD).await?;
    let webhook = FakeWebhookServer::start()?;

    let provider_account = admin
        .post_json(
            "/api/v1/admin/externalize-net/providers/accounts",
            json!({
                "name": "callback-provider",
                "provider_key": "callback",
                "credential_json_enc": format!(r#"{{"url":"{}","method":"POST"}}"#, webhook.url()),
                "config_json": "{}",
                "enabled": true
            }),
        )
        .await?;
    let provider_account_id = provider_account["id"]
        .as_str()
        .ok_or_else(|| format!("missing callback provider id: {provider_account}"))?
        .to_string();

    let auth_test = admin
        .post_json(
            &format!(
                "/api/v1/admin/externalize-net/providers/accounts/{}/test-auth",
                provider_account_id
            ),
            json!({}),
        )
        .await?;
    if auth_test["status"].as_str() != Some("success")
        || auth_test["message"].as_str() != Some("skipped")
    {
        return Err(format!(
            "unexpected callback provider auth test result: {auth_test}"
        ));
    }

    let dns_test = admin
        .post_json(
            &format!(
                "/api/v1/admin/externalize-net/providers/accounts/{}/test-dns",
                provider_account_id
            ),
            json!({
                "zone": "example.com",
                "host": "verify"
            }),
        )
        .await?;
    if dns_test["status"].as_str() != Some("success") {
        return Err(format!(
            "unexpected callback provider dns test result: {dns_test}"
        ));
    }
    let dns_upsert_request = webhook.wait_for_request()?;
    let dns_upsert_payload = parse_request_body(&dns_upsert_request)?;
    if dns_upsert_payload["action"].as_str() != Some("upsert_record")
        || dns_upsert_payload["kind"].as_str() != Some("TXT")
        || dns_upsert_payload["zone"].as_str() != Some("example.com")
    {
        return Err(format!(
            "unexpected test-dns upsert payload: {dns_upsert_payload}"
        ));
    }
    let dns_delete_request = webhook.wait_for_request()?;
    let dns_delete_payload = parse_request_body(&dns_delete_request)?;
    if dns_delete_payload["action"].as_str() != Some("delete_record")
        || dns_delete_payload["kind"].as_str() != Some("TXT")
    {
        return Err(format!(
            "unexpected test-dns delete payload: {dns_delete_payload}"
        ));
    }

    let ddns_entry = admin
        .post_json(
            "/api/v1/admin/externalize-net/ddns/entries",
            json!({
                "name": "callback-ddns",
                "enabled": true,
                "provider_account_id": provider_account_id.clone(),
                "zone": "example.com",
                "host": "home",
                "fqdn": "home.example.com",
                "ttl": 120,
                "proxied": false,
                "ipv4_enabled": true,
                "ipv6_enabled": false,
                "ipv4_source_json": r#"{"type":"static","value":"8.8.8.8"}"#,
                "ipv6_source_json": "{}",
                "webhook_json": r#"{"trace_id":"smoke-ddns"}"#,
                "force_update": true
            }),
        )
        .await?;
    let ddns_entry_id = ddns_entry["id"]
        .as_str()
        .ok_or_else(|| format!("missing ddns entry id: {ddns_entry}"))?
        .to_string();

    let ddns_entry_ipv6 = admin
        .post_json(
            "/api/v1/admin/externalize-net/ddns/entries",
            json!({
                "name": "callback-ddns-ipv6",
                "enabled": true,
                "provider_account_id": provider_account_id.clone(),
                "zone": "example.com",
                "host": "home-v6",
                "fqdn": "home-v6.example.com",
                "ttl": 120,
                "proxied": false,
                "ipv4_enabled": false,
                "ipv6_enabled": true,
                "ipv4_source_json": "{}",
                "ipv6_source_json": r#"{"type":"static","value":"2001:db8::8"}"#,
                "webhook_json": r#"{"trace_id":"smoke-ddns-ipv6"}"#,
                "force_update": true
            }),
        )
        .await?;
    let ddns_entry_ipv6_id = ddns_entry_ipv6["id"]
        .as_str()
        .ok_or_else(|| format!("missing ipv6 ddns entry id: {ddns_entry_ipv6}"))?
        .to_string();

    let check_ipv4 = admin
        .post_json(
            &format!(
                "/api/v1/admin/externalize-net/ddns/entries/{}/check",
                ddns_entry_id
            ),
            json!({}),
        )
        .await?;
    if check_ipv4["id"].as_str() != Some(ddns_entry_id.as_str())
        || check_ipv4["need_update_ipv4"].as_bool() != Some(true)
    {
        return Err(format!("unexpected ddns check result: {check_ipv4}"));
    }

    let inspect_ipv4 = admin
        .post_json(
            &format!(
                "/api/v1/admin/externalize-net/ddns/entries/{}/inspect",
                ddns_entry_id
            ),
            json!({}),
        )
        .await?;
    if inspect_ipv4["id"].as_str() != Some(ddns_entry_id.as_str())
        || inspect_ipv4["detected_ipv4"].as_str() != Some("8.8.8.8")
        || inspect_ipv4["need_update_v4"].as_bool() != Some(true)
    {
        return Err(format!("unexpected ddns inspect result: {inspect_ipv4}"));
    }

    let check_ipv6 = admin
        .post_json(
            &format!(
                "/api/v1/admin/externalize-net/ddns/entries/{}/check",
                ddns_entry_ipv6_id
            ),
            json!({}),
        )
        .await?;
    if check_ipv6["id"].as_str() != Some(ddns_entry_ipv6_id.as_str())
        || check_ipv6["need_update_ipv6"].as_bool() != Some(true)
    {
        return Err(format!("unexpected ipv6 ddns check result: {check_ipv6}"));
    }

    let inspect_ipv6 = admin
        .post_json(
            &format!(
                "/api/v1/admin/externalize-net/ddns/entries/{}/inspect",
                ddns_entry_ipv6_id
            ),
            json!({}),
        )
        .await?;
    if inspect_ipv6["id"].as_str() != Some(ddns_entry_ipv6_id.as_str())
        || inspect_ipv6["detected_ipv6"].as_str() != Some("2001:db8::8")
        || inspect_ipv6["need_update_v6"].as_bool() != Some(true)
    {
        return Err(format!(
            "unexpected ipv6 ddns inspect result: {inspect_ipv6}"
        ));
    }

    let plan_result = admin
        .post_json(
            "/api/v1/admin/externalize-net/ddns/plan",
            json!({
                "ids": [ddns_entry_id.clone(), ddns_entry_ipv6_id.clone()],
                "limit": 10
            }),
        )
        .await?;
    if plan_result["total"].as_u64() != Some(2)
        || plan_result["items"].as_array().is_none_or(|items| {
            items.len() != 2
                || !items
                    .iter()
                    .any(|item| item["id"].as_str() == Some(ddns_entry_id.as_str()))
                || !items
                    .iter()
                    .any(|item| item["id"].as_str() == Some(ddns_entry_ipv6_id.as_str()))
        })
    {
        return Err(format!("unexpected ddns plan result: {plan_result}"));
    }

    let run_result = admin
        .post_json("/api/v1/admin/externalize-net/ddns/run-all", json!({}))
        .await?;
    let run_items = run_result
        .as_array()
        .ok_or_else(|| format!("unexpected ddns run-all result: {run_result}"))?;
    if run_items.len() != 2
        || !run_items.iter().any(|item| {
            item["id"].as_str() == Some(ddns_entry_id.as_str())
                && item["status"].as_str() == Some("success")
        })
        || !run_items.iter().any(|item| {
            item["id"].as_str() == Some(ddns_entry_ipv6_id.as_str())
                && item["status"].as_str() == Some("success")
        })
    {
        return Err(format!("unexpected ddns run result: {run_result}"));
    }

    let request = webhook.wait_for_request()?;
    if request.method != "POST" || request.path != "/hook" {
        return Err(format!(
            "unexpected webhook request line: method={} path={}",
            request.method, request.path
        ));
    }
    let payload: Value = serde_json::from_str(&request.body).map_err(|e| {
        format!(
            "failed to parse webhook body as JSON: {e}; body={}",
            request.body
        )
    })?;
    if payload["zone"].as_str() != Some("example.com")
        || payload["host"].as_str() != Some("home")
        || payload["fqdn"].as_str() != Some("home.example.com")
        || payload["ipv4"].as_str() != Some("8.8.8.8")
        || payload["trace_id"].as_str() != Some("smoke-ddns")
    {
        return Err(format!("unexpected webhook payload: {payload}"));
    }

    let request_ipv6 = webhook.wait_for_request()?;
    let payload_ipv6 = parse_request_body(&request_ipv6)?;
    if payload_ipv6["zone"].as_str() != Some("example.com")
        || payload_ipv6["host"].as_str() != Some("home-v6")
        || payload_ipv6["fqdn"].as_str() != Some("home-v6.example.com")
        || payload_ipv6["ipv6"].as_str() != Some("2001:db8::8")
        || payload_ipv6["trace_id"].as_str() != Some("smoke-ddns-ipv6")
    {
        return Err(format!("unexpected ipv6 webhook payload: {payload_ipv6}"));
    }

    let run_result_second = admin
        .post_json("/api/v1/admin/externalize-net/ddns/run-all", json!({}))
        .await?;
    let run_items_second = run_result_second
        .as_array()
        .ok_or_else(|| format!("unexpected second ddns run-all result: {run_result_second}"))?;
    if run_items_second.len() != 2 {
        return Err(format!(
            "unexpected second ddns run-all result: {run_result_second}"
        ));
    }
    let request_second = webhook.wait_for_request()?;
    let payload_second = parse_request_body(&request_second)?;
    let request_second_ipv6 = webhook.wait_for_request()?;
    let payload_second_ipv6 = parse_request_body(&request_second_ipv6)?;
    let seen_ipv4_second = payload_second["trace_id"].as_str() == Some("smoke-ddns")
        || payload_second_ipv6["trace_id"].as_str() == Some("smoke-ddns");
    let seen_ipv6_second = payload_second["trace_id"].as_str() == Some("smoke-ddns-ipv6")
        || payload_second_ipv6["trace_id"].as_str() == Some("smoke-ddns-ipv6");
    if !seen_ipv4_second || !seen_ipv6_second {
        return Err(format!(
            "second run-all did not emit both callback payloads: first={payload_second}, second={payload_second_ipv6}"
        ));
    }

    admin
        .delete_json(
            &format!("/api/v1/admin/externalize-net/ddns/entries/{ddns_entry_id}"),
            json!({}),
        )
        .await?;
    admin
        .delete_json(
            &format!(
                "/api/v1/admin/externalize-net/ddns/entries/{}",
                ddns_entry_ipv6_id
            ),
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

fn parse_request_body(request: &CapturedWebhookRequest) -> Result<Value, String> {
    serde_json::from_str(&request.body).map_err(|e| {
        format!(
            "failed to parse webhook body as JSON: {e}; body={}",
            request.body
        )
    })
}

struct CapturedWebhookRequest {
    method: String,
    path: String,
    body: String,
}

struct FakeWebhookServer {
    receiver: Receiver<CapturedWebhookRequest>,
    _join_handle: thread::JoinHandle<()>,
    url: String,
}

impl FakeWebhookServer {
    fn start() -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("failed to bind fake webhook server: {e}"))?;
        let port = listener
            .local_addr()
            .map(|addr| addr.port())
            .map_err(|e| format!("failed to read fake webhook server port: {e}"))?;
        let (sender, receiver) = channel();
        let join_handle = thread::spawn(move || {
            while let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
                if let Ok(request) = read_http_request(&mut stream) {
                    let _ = sender.send(request);
                    let _ = stream.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK",
                    );
                }
            }
        });

        Ok(Self {
            receiver,
            _join_handle: join_handle,
            url: format!("http://127.0.0.1:{port}/hook"),
        })
    }

    fn url(&self) -> &str {
        &self.url
    }

    fn wait_for_request(&self) -> Result<CapturedWebhookRequest, String> {
        self.receiver
            .recv_timeout(WEBHOOK_WAIT_TIMEOUT)
            .map_err(|e| format!("timed out waiting for callback webhook request: {e}"))
    }
}

fn read_http_request(stream: &mut TcpStream) -> Result<CapturedWebhookRequest, String> {
    let mut buffer = Vec::new();
    let mut temp = [0u8; 4096];
    let header_end;
    loop {
        let read = stream
            .read(&mut temp)
            .map_err(|e| format!("failed to read webhook request: {e}"))?;
        if read == 0 {
            return Err("webhook client closed connection before headers completed".to_string());
        }
        buffer.extend_from_slice(&temp[..read]);
        if let Some(pos) = find_header_end(&buffer) {
            header_end = pos;
            break;
        }
    }

    let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
    let mut lines = headers.lines();
    let request_line = lines
        .next()
        .ok_or_else(|| "missing webhook request line".to_string())?;
    let mut request_parts = request_line.split_whitespace();
    let method = request_parts
        .next()
        .ok_or_else(|| "missing request method".to_string())?
        .to_string();
    let path = request_parts
        .next()
        .ok_or_else(|| "missing request path".to_string())?
        .to_string();

    let mut content_length = 0usize;
    for line in lines {
        let lower = line.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("content-length:") {
            content_length = value
                .trim()
                .parse::<usize>()
                .map_err(|e| format!("invalid content-length: {e}"))?;
        }
    }

    let body_start = header_end + 4;
    while buffer.len() < body_start + content_length {
        let read = stream
            .read(&mut temp)
            .map_err(|e| format!("failed to read webhook body: {e}"))?;
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&temp[..read]);
    }
    let body =
        String::from_utf8_lossy(&buffer[body_start..body_start + content_length]).to_string();

    Ok(CapturedWebhookRequest { method, path, body })
}

fn find_header_end(buffer: &[u8]) -> Option<usize> {
    buffer.windows(4).position(|window| window == b"\r\n\r\n")
}
