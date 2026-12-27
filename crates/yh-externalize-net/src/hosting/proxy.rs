use crate::hosting::matcher::{ListenerBinding, SiteRoute};
use axum::body::Body;
use futures_util::StreamExt;
use http::{Method, Request, Response, StatusCode};
use http_body_util::{BodyStream, Empty};
use hyper::body::{Bytes, Incoming};
use hyper_util::rt::TokioIo;
use reqwest::Client;
use std::sync::Arc;

fn plain_response(status: StatusCode, message: &str) -> Response<Body> {
    match Response::builder()
        .status(status)
        .body(Body::from(message.to_string()))
    {
        Ok(resp) => resp,
        Err(_) => Response::new(Body::from("response build failed")),
    }
}

pub async fn handle_proxy_request(
    client: &Client,
    upstream_base: &str,
    req: Request<Incoming>,
    route: &Arc<SiteRoute>,
    binding: &ListenerBinding,
) -> Response<Body> {
    if is_websocket_upgrade(&req) {
        return handle_websocket_proxy(client, upstream_base, req).await;
    }
    handle_http_proxy(client, upstream_base, req, route, binding).await
}

fn is_websocket_upgrade(req: &Request<Incoming>) -> bool {
    if req.method() != Method::GET {
        return false;
    }
    if let Some(conn) = req.headers().get("connection") {
        if let Ok(conn_s) = conn.to_str()
            && !conn_s
                .split(',')
                .any(|s| s.trim().eq_ignore_ascii_case("upgrade"))
        {
            return false;
        }
    } else {
        return false;
    }
    if let Some(upgrade) = req.headers().get("upgrade")
        && let Ok(upgrade_s) = upgrade.to_str()
    {
        return upgrade_s.eq_ignore_ascii_case("websocket");
    }
    false
}

async fn handle_websocket_proxy(
    client: &Client,
    upstream_base: &str,
    req: Request<Incoming>,
) -> Response<Body> {
    let uri = req.uri();
    let path = uri.path();
    let query = match uri.query() {
        Some(v) => {
            let mut s = String::with_capacity(v.len() + 1);
            s.push('?');
            s.push_str(v);
            s
        }
        None => String::new(),
    };
    let target_url = format!("{}{}{}", upstream_base.trim_end_matches('/'), path, query);
    let mut request_builder = client.get(&target_url);
    for (key, value) in req.headers() {
        if key.as_str().eq_ignore_ascii_case("host") {
            continue;
        }
        request_builder = request_builder.header(key, value);
    }
    let (parts, _body) = req.into_parts();
    let req_for_upgrade = Request::from_parts(parts, Empty::<Bytes>::new());
    let upgrade_future = hyper::upgrade::on(req_for_upgrade);
    let upstream_req = request_builder
        .header("connection", "upgrade")
        .header("upgrade", "websocket")
        .send();
    let upstream_response = match upstream_req.await {
        Ok(res) => res,
        Err(e) => {
            return plain_response(
                StatusCode::BAD_GATEWAY,
                &format!("upstream connect failed: {}", e),
            );
        }
    };
    if upstream_response.status() != StatusCode::SWITCHING_PROTOCOLS {
        return plain_response(
            upstream_response.status(),
            "upstream did not switch protocols",
        );
    }
    let mut response_builder = Response::builder()
        .status(StatusCode::SWITCHING_PROTOCOLS)
        .header("connection", "upgrade")
        .header("upgrade", "websocket");
    for (k, v) in upstream_response.headers() {
        response_builder = response_builder.header(k, v);
    }
    tokio::spawn(async move {
        match upstream_response.upgrade().await {
            Ok(upstream_io) => match upgrade_future.await {
                Ok(downstream_io) => {
                    let mut upstream_io = upstream_io;
                    let mut downstream_io = TokioIo::new(downstream_io);
                    if let Err(e) =
                        tokio::io::copy_bidirectional(&mut downstream_io, &mut upstream_io).await
                    {
                        yh_console_log::yhlog("debug", &format!("websocket proxy closed: {}", e));
                    }
                }
                Err(e) => {
                    yh_console_log::yhlog("error", &format!("downstream upgrade failed: {}", e));
                }
            },
            Err(e) => {
                yh_console_log::yhlog("error", &format!("upstream upgrade failed: {}", e));
            }
        }
    });
    match response_builder.body(Body::empty()) {
        Ok(resp) => resp,
        Err(_) => plain_response(StatusCode::INTERNAL_SERVER_ERROR, "response build failed"),
    }
}

async fn handle_http_proxy(
    client: &Client,
    upstream_base: &str,
    req: Request<Incoming>,
    route: &Arc<SiteRoute>,
    binding: &ListenerBinding,
) -> Response<Body> {
    let method = match Method::from_bytes(req.method().as_str().as_bytes()) {
        Ok(v) => v,
        Err(_) => return plain_response(StatusCode::BAD_REQUEST, "invalid request method"),
    };
    let uri = req.uri();
    let path = uri.path();
    let query = match uri.query() {
        Some(v) => {
            let mut s = String::with_capacity(v.len() + 1);
            s.push('?');
            s.push_str(v);
            s
        }
        None => String::new(),
    };
    let target_url = format!("{}{}{}", upstream_base.trim_end_matches('/'), path, query);
    let mut request_builder = client.request(method, target_url);
    for (key, value) in req.headers() {
        if key.as_str().eq_ignore_ascii_case("host") {
            continue;
        }
        request_builder = request_builder.header(key, value);
    }
    request_builder = request_builder.header("X-Real-IP", &binding.ip);

    let xff = match req
        .headers()
        .get("X-Forwarded-For")
        .and_then(|v| v.to_str().ok())
    {
        Some(v) => {
            let mut s = String::with_capacity(v.len() + binding.ip.len() + 2);
            s.push_str(v);
            s.push_str(", ");
            s.push_str(&binding.ip);
            s
        }
        None => binding.ip.to_string(),
    };
    request_builder = request_builder.header("X-Forwarded-For", xff);
    request_builder = request_builder.header(
        "X-Forwarded-Proto",
        if binding.tls { "https" } else { "http" },
    );
    if let Some(host) = req.headers().get("host") {
        request_builder = request_builder.header("X-Forwarded-Host", host);
    }
    if let Some(custom_headers) = &route.proxy_headers {
        for (key, value) in custom_headers {
            request_builder = request_builder.header(key, value);
        }
    }
    let body_stream = BodyStream::new(req.into_body()).filter_map(|res| async move {
        match res {
            Ok(frame) => frame.into_data().ok().map(Ok),
            Err(e) => Some(Err(std::io::Error::other(e))),
        }
    });
    let req_body = reqwest::Body::wrap_stream(body_stream);
    request_builder = request_builder.body(req_body);
    let upstream_response = match request_builder.send().await {
        Ok(res) => res,
        Err(_) => return plain_response(StatusCode::BAD_GATEWAY, "upstream unavailable"),
    };
    let status = upstream_response.status();
    let response_headers: Vec<(http::header::HeaderName, http::HeaderValue)> = upstream_response
        .headers()
        .iter()
        .filter(|(key, _)| !key.as_str().eq_ignore_ascii_case("transfer-encoding"))
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect();
    let stream = upstream_response.bytes_stream();
    let body = Body::from_stream(stream);
    let mut builder = Response::builder().status(status);
    for (key, value) in response_headers {
        builder = builder.header(key, value);
    }
    match builder.body(body) {
        Ok(resp) => resp,
        Err(_) => plain_response(StatusCode::INTERNAL_SERVER_ERROR, "response build failed"),
    }
}
