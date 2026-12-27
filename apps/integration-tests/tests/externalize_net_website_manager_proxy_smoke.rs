mod common;

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use common::TestServer;
use reqwest::Client;
use serde_json::json;

const WEBSITE_WAIT_TIMEOUT: Duration = Duration::from_secs(15);

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn externalize_net_website_manager_proxy_smoke_covers_real_upstream_proxying()
-> Result<(), String> {
    let server = TestServer::start_feature_modules().await?;
    let admin = server.login(common::INITIAL_ADMIN_PASSWORD).await?;

    let upstream = FakeUpstreamServer::start()?;
    let upstream_test_ok = admin
        .post_json(
            "/api/v1/admin/externalize-net/test-upstream",
            json!({
                "upstream": upstream.url()
            }),
        )
        .await?;
    if upstream_test_ok["success"].as_bool() != Some(true) {
        return Err(format!(
            "unexpected successful test-upstream result: {upstream_test_ok}"
        ));
    }
    let site_port = reserve_local_port()?;
    let site = admin
        .post_json(
            "/api/v1/admin/externalize-net/sites",
            json!({
                "name": "proxy-site",
                "enabled": true,
                "bindings": [
                    {
                        "listen_ip": "127.0.0.1",
                        "listen_port": site_port,
                        "hostnames": [],
                        "is_default": true
                    }
                ],
                "tls_enabled": false,
                "tls_acme_cert_id": null,
                "tls_cert_path": null,
                "tls_key_path": null,
                "route_mode": "proxy",
                "static_root": null,
                "proxy_upstream": upstream.url(),
                "proxy_tls_insecure_skip_verify": false,
                "proxy_headers_json": "{\"x-proxy-tag\":\"site-proxy\"}"
            }),
        )
        .await?;
    let site_id = site["id"]
        .as_str()
        .ok_or_else(|| format!("missing proxy website id: {site}"))?
        .to_string();

    let client = Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| format!("failed to build website proxy client: {e}"))?;
    let request_url = format!("http://127.0.0.1:{site_port}/proxy-check?foo=bar");

    let deadline = Instant::now() + WEBSITE_WAIT_TIMEOUT;
    let response = loop {
        match client.get(&request_url).send().await {
            Ok(response) if response.status().is_success() => break response,
            Ok(_) | Err(_) => {
                if Instant::now() >= deadline {
                    return Err(
                        "timed out waiting for website proxy listener to become ready".to_string(),
                    );
                }
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
        }
    };
    let request_id = response
        .headers()
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| "missing X-Request-ID header from website proxy response".to_string())?
        .to_string();
    let body = response
        .text()
        .await
        .map_err(|e| format!("failed to read website proxy response body: {e}"))?;
    if !body.contains("proxied-ok") {
        return Err(format!("unexpected website proxy body: {body}"));
    }

    let captured = upstream.wait_for_request()?;
    if captured.path != "/proxy-check?foo=bar" {
        return Err(format!("unexpected upstream path: {}", captured.path));
    }
    let forwarded_request_id = captured.headers.get("x-request-id").ok_or_else(|| {
        format!(
            "missing forwarded X-Request-ID in upstream headers: {:?}",
            captured.headers
        )
    })?;
    if forwarded_request_id != &request_id {
        return Err(format!(
            "forwarded X-Request-ID mismatch: expected {}, got {}",
            request_id, forwarded_request_id
        ));
    }
    if captured.headers.get("x-proxy-tag") != Some(&"site-proxy".to_string()) {
        return Err(format!(
            "missing rewritten proxy header in upstream request: {:?}",
            captured.headers
        ));
    }

    let not_found_response = client
        .get(format!("http://127.0.0.1:{site_port}/proxy-404"))
        .send()
        .await
        .map_err(|e| format!("failed to GET proxied 404 route: {e}"))?;
    if not_found_response.status() != reqwest::StatusCode::NOT_FOUND {
        return Err(format!(
            "expected proxied 404 status, got {}",
            not_found_response.status()
        ));
    }
    let not_found_body = not_found_response
        .text()
        .await
        .map_err(|e| format!("failed to read proxied 404 body: {e}"))?;
    if !not_found_body.contains("upstream-404") {
        return Err(format!("unexpected proxied 404 body: {not_found_body}"));
    }
    let not_found_captured = upstream.wait_for_request()?;
    if not_found_captured.path != "/proxy-404" {
        return Err(format!(
            "unexpected upstream 404 path: {}",
            not_found_captured.path
        ));
    }

    let server_error_response = client
        .get(format!("http://127.0.0.1:{site_port}/proxy-500"))
        .send()
        .await
        .map_err(|e| format!("failed to GET proxied 500 route: {e}"))?;
    if server_error_response.status() != reqwest::StatusCode::INTERNAL_SERVER_ERROR {
        return Err(format!(
            "expected proxied 500 status, got {}",
            server_error_response.status()
        ));
    }
    let server_error_body = server_error_response
        .text()
        .await
        .map_err(|e| format!("failed to read proxied 500 body: {e}"))?;
    if !server_error_body.contains("upstream-500") {
        return Err(format!("unexpected proxied 500 body: {server_error_body}"));
    }
    let server_error_captured = upstream.wait_for_request()?;
    if server_error_captured.path != "/proxy-500" {
        return Err(format!(
            "unexpected upstream 500 path: {}",
            server_error_captured.path
        ));
    }

    let bad_site_port = reserve_local_port()?;
    let bad_site = admin
        .post_json(
            "/api/v1/admin/externalize-net/sites",
            json!({
                "name": "proxy-site-bad-gateway",
                "enabled": true,
                "bindings": [
                    {
                        "listen_ip": "127.0.0.1",
                        "listen_port": bad_site_port,
                        "hostnames": [],
                        "is_default": true
                    }
                ],
                "tls_enabled": false,
                "tls_acme_cert_id": null,
                "tls_cert_path": null,
                "tls_key_path": null,
                "route_mode": "proxy",
                "static_root": null,
                "proxy_upstream": "http://127.0.0.1:9",
                "proxy_tls_insecure_skip_verify": false,
                "proxy_headers_json": null
            }),
        )
        .await?;
    let bad_site_id = bad_site["id"]
        .as_str()
        .ok_or_else(|| format!("missing bad gateway website id: {bad_site}"))?
        .to_string();

    let upstream_test_bad = admin
        .post_json(
            "/api/v1/admin/externalize-net/test-upstream",
            json!({
                "upstream": "http://127.0.0.1:9"
            }),
        )
        .await?;
    if upstream_test_bad["success"].as_bool() != Some(false) {
        return Err(format!(
            "unexpected failed test-upstream result: {upstream_test_bad}"
        ));
    }

    let bad_gateway_response = client
        .get(format!(
            "http://127.0.0.1:{bad_site_port}/proxy-unavailable"
        ))
        .send()
        .await
        .map_err(|e| format!("failed to GET proxied 502 route: {e}"))?;
    if bad_gateway_response.status() != reqwest::StatusCode::BAD_GATEWAY {
        return Err(format!(
            "expected proxied 502 status, got {}",
            bad_gateway_response.status()
        ));
    }
    let bad_gateway_body = bad_gateway_response
        .text()
        .await
        .map_err(|e| format!("failed to read proxied 502 body: {e}"))?;
    if !bad_gateway_body.contains("upstream unavailable") {
        return Err(format!("unexpected proxied 502 body: {bad_gateway_body}"));
    }

    admin
        .delete_json(
            &format!("/api/v1/admin/externalize-net/sites/{site_id}"),
            json!({}),
        )
        .await?;
    admin
        .delete_json(
            &format!("/api/v1/admin/externalize-net/sites/{bad_site_id}"),
            json!({}),
        )
        .await?;

    Ok(())
}

struct CapturedUpstreamRequest {
    path: String,
    headers: std::collections::HashMap<String, String>,
}

struct FakeUpstreamServer {
    receiver: Receiver<CapturedUpstreamRequest>,
    _join_handle: thread::JoinHandle<()>,
    url: String,
}

impl FakeUpstreamServer {
    fn start() -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("failed to bind fake upstream server: {e}"))?;
        let port = listener
            .local_addr()
            .map(|addr| addr.port())
            .map_err(|e| format!("failed to read fake upstream port: {e}"))?;
        let (sender, receiver) = channel();
        let join_handle = thread::spawn(move || {
            while let Ok((mut stream, _)) = listener.accept() {
                if let Ok(request) = read_http_request(&mut stream) {
                    let path = request.path.clone();
                    let _ = sender.send(request);
                    let response = match path.as_str() {
                        "/proxy-404" => {
                            b"HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: 12\r\nConnection: close\r\n\r\nupstream-404".as_slice()
                        }
                        "/proxy-500" => {
                            b"HTTP/1.1 500 Internal Server Error\r\nContent-Type: text/plain\r\nContent-Length: 12\r\nConnection: close\r\n\r\nupstream-500".as_slice()
                        }
                        _ => {
                            b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 10\r\nConnection: close\r\n\r\nproxied-ok".as_slice()
                        }
                    };
                    let _ = stream.write_all(response);
                }
            }
        });
        Ok(Self {
            receiver,
            _join_handle: join_handle,
            url: format!("http://127.0.0.1:{port}"),
        })
    }

    fn url(&self) -> &str {
        &self.url
    }

    fn wait_for_request(&self) -> Result<CapturedUpstreamRequest, String> {
        self.receiver
            .recv_timeout(WEBSITE_WAIT_TIMEOUT)
            .map_err(|e| format!("timed out waiting for upstream request: {e}"))
    }
}

fn read_http_request(stream: &mut TcpStream) -> Result<CapturedUpstreamRequest, String> {
    let mut buffer = Vec::new();
    let mut temp = [0u8; 4096];
    let header_end;
    loop {
        let read = stream
            .read(&mut temp)
            .map_err(|e| format!("failed to read upstream request: {e}"))?;
        if read == 0 {
            return Err("upstream client closed connection before headers completed".to_string());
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
        .ok_or_else(|| "missing upstream request line".to_string())?;
    let mut request_parts = request_line.split_whitespace();
    let _method = request_parts.next();
    let path = request_parts
        .next()
        .ok_or_else(|| "missing upstream request path".to_string())?
        .to_string();
    let mut headers_map = std::collections::HashMap::new();
    for line in lines {
        if let Some((key, value)) = line.split_once(':') {
            headers_map.insert(key.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }
    Ok(CapturedUpstreamRequest {
        path,
        headers: headers_map,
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

fn find_header_end(buffer: &[u8]) -> Option<usize> {
    buffer.windows(4).position(|window| window == b"\r\n\r\n")
}
