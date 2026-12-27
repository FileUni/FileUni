use crate::hosting::matcher::{ListenerBinding, SiteMatcher, SiteRouteMode};
use axum::body::Body;
use dashmap::DashMap;
use http::{HeaderMap, Request, Response, StatusCode};
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use percent_encoding::percent_decode_str;
use reqwest::Client;
use std::convert::Infallible;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio_util::io::ReaderStream;
use yh_rust_crypto::rustls::ServerConfig;
use yh_rust_crypto::rustls::server::{ClientHello, ResolvesServerCert};
use yh_rust_crypto::rustls::sign::CertifiedKey;
use yh_rust_crypto::tokio_rustls::TlsAcceptor;

const WEBSITE_LOG_TASK_TIMEOUT: Duration = Duration::from_secs(30);

fn spawn_log_task<F>(task: F)
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    tokio::spawn(async move {
        if tokio::time::timeout(WEBSITE_LOG_TASK_TIMEOUT, task)
            .await
            .is_err()
        {
            yh_console_log::yhlog("warn", "Website log task timed out");
        }
    });
}

#[derive(Clone)]
pub struct ProxyClients {
    pub strict: Client,
    pub insecure: Client,
}

fn plain_response(status: StatusCode, message: &str) -> Response<Body> {
    match Response::builder()
        .status(status)
        .body(Body::from(message.to_string()))
    {
        Ok(resp) => resp,
        Err(_) => Response::new(Body::from("response build failed")),
    }
}

fn get_request_host(headers: &HeaderMap) -> String {
    if let Some(host) = headers.get("host")
        && let Ok(host_str) = host.to_str()
    {
        return SiteMatcher::normalize_host(host_str);
    }
    "*".to_string()
}

fn safe_join_static_path(root: &str, request_path: &str) -> Result<PathBuf, String> {
    let root_path = Path::new(root);
    let mut resolved = PathBuf::from(root_path);
    let decoded_path = percent_decode_str(request_path)
        .decode_utf8()
        .map_err(|e| e.to_string())?;
    let relative_path = if decoded_path == "/" {
        "index.html"
    } else {
        decoded_path.trim_start_matches('/')
    };
    for component in Path::new(relative_path).components() {
        match component {
            Component::Normal(part) => resolved.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::Prefix(_) | Component::RootDir => {
                return Err("path traversal is forbidden".to_string());
            }
        }
    }
    Ok(resolved)
}

async fn serve_static(route_root: &str, request_path: &str) -> Response<Body> {
    let mut final_path = match safe_join_static_path(route_root, request_path) {
        Ok(v) => v,
        Err(_) => return plain_response(StatusCode::FORBIDDEN, "forbidden"),
    };
    if let Ok(meta) = tokio::fs::metadata(&final_path).await
        && meta.is_dir()
    {
        final_path = final_path.join("index.html");
    }
    match tokio::fs::File::open(&final_path).await {
        Ok(file) => {
            let mime = mime_guess::from_path(&final_path).first_or_octet_stream();
            let stream = ReaderStream::new(file);
            let body = Body::from_stream(stream);
            match Response::builder()
                .status(StatusCode::OK)
                .header("content-type", mime.as_ref())
                .body(body)
            {
                Ok(resp) => resp,
                Err(_) => {
                    plain_response(StatusCode::INTERNAL_SERVER_ERROR, "response build failed")
                }
            }
        }
        Err(_) => plain_response(StatusCode::NOT_FOUND, "not found"),
    }
}

async fn handle_site_request(
    matcher: Arc<SiteMatcher>,
    clients: Arc<ProxyClients>,
    logger: Arc<yh_journal_log::JournalLogger>,
    binding: Arc<ListenerBinding>,
    mut req: Request<Incoming>,
) -> Response<Body> {
    let host = get_request_host(req.headers());
    let path_for_log = req.uri().path().to_string();
    let method_for_log = req.method().as_str().to_string();
    let request_id = uuid::Uuid::now_v7().to_string();
    let request_id_arc: Arc<str> = request_id.as_str().into();
    let request_id_header = http::HeaderValue::from_str(request_id_arc.as_ref()).ok();


    if let Some(hv) = request_id_header.as_ref() {
        req.headers_mut().insert("X-Request-ID", hv.clone());
    }

    let matched = matcher.match_route(&binding.ip, binding.port, binding.tls, &host);
    let Some(found) = matched else {
        return plain_response(StatusCode::NOT_FOUND, "site not found");
    };
    let start = std::time::Instant::now();
    let site_id: Arc<str> = Arc::from(found.route.site_id.as_str());


    let src_info: Arc<str> = format!("{} ({})", binding.ip, host).into();
    let action: Arc<str> = format!("WEB:ACCESS:{}", found.route.site_name).into();

    let mut response = match found.route.route_mode {
        SiteRouteMode::Static => {
            let Some(root) = found.route.static_root.as_deref() else {
                return plain_response(StatusCode::INTERNAL_SERVER_ERROR, "static root is missing");
            };
            serve_static(root, req.uri().path()).await
        }
        SiteRouteMode::Proxy => {
            let Some(upstream) = found.route.proxy_upstream.as_deref() else {
                return plain_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "proxy upstream is missing",
                );
            };
            let client = if found.route.proxy_tls_insecure_skip_verify {
                &clients.insecure
            } else {
                &clients.strict
            };
            crate::hosting::proxy::handle_proxy_request(
                client,
                upstream,
                req,
                &found.route,
                &binding,
            )
            .await
        }
    };
    let duration = start.elapsed();
    let status = response.status().as_u16();


    if let Some(hv) = request_id_header {
        response.headers_mut().insert("X-Request-ID", hv);
    }


    spawn_log_task(async move {
        let dst_info: Arc<str> = format!(
            "{} {} -> {} ({}ms, ID: {})",
            method_for_log,
            path_for_log,
            status,
            duration.as_millis(),
            request_id_arc
        )
        .into();

        logger
            .log_event_simple(
                site_id,
                action,
                src_info,
                Some(dst_info),
                status < 400,
                if status >= 400 {
                    Some(Arc::<str>::from(format!("HTTP {}", status)))
                } else {
                    None
                },
            )
            .await;
    });
    response
}

async fn serve_connection<S>(
    stream: S,
    matcher: Arc<SiteMatcher>,
    clients: Arc<ProxyClients>,
    logger: Arc<yh_journal_log::JournalLogger>,
    binding: Arc<ListenerBinding>,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let service = service_fn(move |req| {
        let matcher = Arc::clone(&matcher);
        let clients = Arc::clone(&clients);
        let logger = Arc::clone(&logger);
        let binding = Arc::clone(&binding);
        async move {
            Ok::<_, Infallible>(handle_site_request(matcher, clients, logger, binding, req).await)
        }
    });
    let io = TokioIo::new(stream);
    let result = hyper::server::conn::http1::Builder::new()
        .keep_alive(true)
        .serve_connection(io, service)
        .await;
    if let Err(err) = result {
        yh_console_log::yhlog("warn", &format!("web connection failed: {}", err));
    }
}

#[derive(Debug)]
struct SiteCertResolver {
    matcher: Arc<SiteMatcher>,
    binding: Arc<ListenerBinding>,
    certs: DashMap<String, Arc<CertifiedKey>>,
}

impl ResolvesServerCert for SiteCertResolver {
    fn resolve(&self, client_hello: ClientHello) -> Option<Arc<CertifiedKey>> {
        let host = client_hello.server_name().map_or("*", |name| name);
        let host = if host.is_empty() { "*" } else { host };
        let matched =
            self.matcher
                .match_route(&self.binding.ip, self.binding.port, self.binding.tls, host);
        if let Some(found) = matched {

            if found.route.tls_cert_pem.is_some() {
                let cache_key = format!("pem:{}", found.route.site_id);
                if let Some(cert) = self.certs.get(&cache_key) {
                    return Some(Arc::clone(cert.value()));
                }
            }

            if let Some(cert_path) = found.route.tls_cert_path.as_ref() {
                let cache_key = format!("file:{}", cert_path);
                if let Some(cert) = self.certs.get(&cache_key) {
                    return Some(Arc::clone(cert.value()));
                }
            }
        }
        if self.certs.len() == 1 {
            return self
                .certs
                .iter()
                .next()
                .map(|cert| Arc::clone(cert.value()));
        }
        None
    }
}

async fn load_certified_key(cert_path: &str, key_path: &str) -> Result<Arc<CertifiedKey>, String> {
    let cert_bytes = tokio::fs::read(cert_path)
        .await
        .map_err(|e| format!("read cert failed: {}", e))?;
    let key_bytes = tokio::fs::read(key_path)
        .await
        .map_err(|e| format!("read key failed: {}", e))?;
    let mut cert_cursor = std::io::Cursor::new(cert_bytes);
    let certs = rustls_pemfile::certs(&mut cert_cursor)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("parse cert failed: {}", e))?;
    let mut key_cursor = std::io::Cursor::new(key_bytes);
    let key_der = rustls_pemfile::private_key(&mut key_cursor)
        .map_err(|e| format!("parse key failed: {}", e))?
        .ok_or_else(|| "private key not found".to_string())?;
    let key = yh_rust_crypto::load_signing_key(key_der)
        .map_err(|e| format!("invalid private key: {}", e))?;
    Ok(Arc::new(CertifiedKey::new(certs, key)))
}

async fn load_certified_key_from_pem(
    cert_pem: &str,
    key_pem: &str,
) -> Result<Arc<CertifiedKey>, String> {
    let mut cert_cursor = std::io::Cursor::new(cert_pem.as_bytes());
    let certs = rustls_pemfile::certs(&mut cert_cursor)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("parse cert failed: {}", e))?;
    let mut key_cursor = std::io::Cursor::new(key_pem.as_bytes());
    let key_der = rustls_pemfile::private_key(&mut key_cursor)
        .map_err(|e| format!("parse key failed: {}", e))?
        .ok_or_else(|| "private key not found".to_string())?;
    let key = yh_rust_crypto::load_signing_key(key_der)
        .map_err(|e| format!("invalid private key: {}", e))?;
    Ok(Arc::new(CertifiedKey::new(certs, key)))
}

async fn build_tls_acceptor(
    binding: Arc<ListenerBinding>,
    matcher: Arc<SiteMatcher>,
) -> Result<TlsAcceptor, String> {
    let routes = matcher.list_routes_for_binding(&binding);
    let certs_cache = DashMap::new();
    for route in &routes {
        if let (Some(cert_pem), Some(key_pem)) = (&route.tls_cert_pem, &route.tls_key_pem) {
            let cache_key = format!("pem:{}", route.site_id);
            if certs_cache.contains_key(&cache_key) {
                continue;
            }
            let cert_key = load_certified_key_from_pem(cert_pem, key_pem).await?;
            certs_cache.insert(cache_key, cert_key);
        } else if let (Some(cert_path), Some(key_path)) =
            (&route.tls_cert_path, &route.tls_key_path)
        {
            let cache_key = format!("file:{}", cert_path);
            if certs_cache.contains_key(&cache_key) {
                continue;
            }
            let cert_key = load_certified_key(cert_path, key_path).await?;
            certs_cache.insert(cache_key, cert_key);
        }
    }
    if certs_cache.is_empty() {
        return Err("no certificates found for tls listener".to_string());
    }
    let resolver = SiteCertResolver {
        matcher: Arc::clone(&matcher),
        binding: Arc::clone(&binding),
        certs: certs_cache,
    };
    let config = ServerConfig::builder()
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(resolver));
    Ok(TlsAcceptor::from(Arc::new(config)))
}

pub async fn run_plain_listener(
    binding: ListenerBinding,
    matcher: Arc<SiteMatcher>,
    clients: ProxyClients,
    logger: Arc<yh_journal_log::JournalLogger>,
    mut stop_rx: watch::Receiver<bool>,
) -> Result<(), String> {
    let addr = yh_config_infra::utils::socket_addr_from_ip_port(&binding.ip, binding.port)?;
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| format!("bind {} failed: {}", addr, e))?;
    let binding_arc = Arc::new(binding);
    let clients_arc = Arc::new(clients);
    yh_console_log::yhlog(
        "info",
        &format!("website plain listener started at {}", addr),
    );
    loop {
        tokio::select! {
            changed = stop_rx.changed() => {
                if changed.is_ok() && *stop_rx.borrow() {
                    break;
                }
            }
            accepted = listener.accept() => {
                let (stream, _) = match accepted {
                    Ok(v) => v,
                    Err(err) => {
                        yh_console_log::yhlog("warn", &format!("accept failed: {}", err));
                        continue;
                    }
                };
                let matcher = Arc::clone(&matcher);
                let clients = Arc::clone(&clients_arc);
                let binding = Arc::clone(&binding_arc);
                let logger = Arc::clone(&logger);
                tokio::spawn(async move {
                    serve_connection(stream, matcher, clients, logger, binding).await;
                });
            }
        }
    }
    Ok(())
}

pub async fn run_tls_listener(
    binding: ListenerBinding,
    matcher: Arc<SiteMatcher>,
    clients: ProxyClients,
    logger: Arc<yh_journal_log::JournalLogger>,
    mut stop_rx: watch::Receiver<bool>,
) -> Result<(), String> {
    let addr = yh_config_infra::utils::socket_addr_from_ip_port(&binding.ip, binding.port)?;
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| format!("bind {} failed: {}", addr, e))?;
    let binding_arc = Arc::new(binding);
    let clients_arc = Arc::new(clients);
    let acceptor =
        Arc::new(build_tls_acceptor(Arc::clone(&binding_arc), Arc::clone(&matcher)).await?);
    yh_console_log::yhlog("info", &format!("website tls listener started at {}", addr));
    loop {
        tokio::select! {
            changed = stop_rx.changed() => {
                if changed.is_ok() && *stop_rx.borrow() {
                    break;
                }
            }
            accepted = listener.accept() => {
                let (stream, _) = match accepted {
                    Ok(v) => v,
                    Err(err) => {
                        yh_console_log::yhlog("warn", &format!("accept failed: {}", err));
                        continue;
                    }
                };
                let acceptor = Arc::clone(&acceptor);
                let matcher = Arc::clone(&matcher);
                let clients = Arc::clone(&clients_arc);
                let binding = Arc::clone(&binding_arc);
                let logger = Arc::clone(&logger);
                tokio::spawn(async move {
                    match acceptor.accept(stream).await {
                        Ok(tls_stream) => {
                            serve_connection(tls_stream, matcher, clients, logger, binding).await;
                        }
                        Err(err) => {
                            yh_console_log::yhlog("warn", &format!("tls handshake failed: {}", err));
                        }
                    }
                });
            }
        }
    }
    Ok(())
}

#[allow(dead_code)]
fn _assert_tcp_stream_send_sync(_stream: TcpStream) {}
