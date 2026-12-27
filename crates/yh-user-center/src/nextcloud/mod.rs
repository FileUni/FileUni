use axum::http::{HeaderMap, header};
use url::{Host, Url};

pub mod auth;
pub mod login;
pub mod ocs;
pub mod router;
pub mod session_store;
pub mod status;

pub use router::create_router;

pub fn derive_nextcloud_uid(username: &str) -> String {
    username.trim().to_string()
}

pub fn infer_server_origin(headers: &HeaderMap) -> Option<String> {
    infer_origin_from_forwarded_headers(headers)
        .or_else(|| infer_origin_from_header(headers, header::ORIGIN))
        .or_else(|| infer_origin_from_header(headers, header::REFERER))
        .or_else(|| infer_origin_from_host_header(headers))
}

pub fn build_public_url(headers: &HeaderMap, absolute_path: &str) -> String {
    build_public_url_from_origin(infer_server_origin(headers).as_deref(), absolute_path)
}

pub fn build_public_url_from_origin(origin: Option<&str>, absolute_path: &str) -> String {
    origin.map_or_else(
        || absolute_path.to_string(),
        |origin| format!("{}{}", origin.trim_end_matches('/'), absolute_path),
    )
}

fn infer_origin_from_header(headers: &HeaderMap, name: header::HeaderName) -> Option<String> {
    let value = headers.get(name)?.to_str().ok()?.trim();
    let url = Url::parse(value).ok()?;
    normalized_origin_from_url(&url)
}

fn infer_origin_from_forwarded_headers(headers: &HeaderMap) -> Option<String> {
    let host = headers
        .get("x-forwarded-host")
        .and_then(|value| value.to_str().ok())
        .and_then(first_header_value)
        .and_then(normalize_authority)?;
    let scheme = headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .and_then(first_header_value)
        .and_then(normalize_scheme)?;
    Some(format!("{}://{}", scheme, host))
}

fn infer_origin_from_host_header(headers: &HeaderMap) -> Option<String> {
    let authority = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .and_then(normalize_authority)?;
    let scheme = headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .and_then(first_header_value)
        .and_then(normalize_scheme)
        .unwrap_or("http");
    Some(format!("{}://{}", scheme, authority))
}

fn first_header_value(value: &str) -> Option<&str> {
    let candidate = value.split(',').next()?.trim();
    (!candidate.is_empty()).then_some(candidate)
}

fn normalize_scheme(value: &str) -> Option<&'static str> {
    match value.trim().to_ascii_lowercase().as_str() {
        "http" => Some("http"),
        "https" => Some("https"),
        _ => None,
    }
}

fn normalize_authority(value: &str) -> Option<String> {
    let candidate = first_header_value(value)?;
    let url = Url::parse(format!("http://{}", candidate).as_str()).ok()?;
    if !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    if url.path() != "/" || url.query().is_some() || url.fragment().is_some() {
        return None;
    }
    let host = match url.host()? {
        Host::Domain(host) => host.to_string(),
        Host::Ipv4(host) => host.to_string(),
        Host::Ipv6(host) => format!("[{}]", host),
    };
    let mut authority = host;
    if let Some(port) = url.port() {
        authority.push(':');
        authority.push_str(&port.to_string());
    }
    Some(authority)
}

fn normalized_origin_from_url(url: &Url) -> Option<String> {
    let scheme = normalize_scheme(url.scheme())?;
    if !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    let host = match url.host()? {
        Host::Domain(host) => host.to_string(),
        Host::Ipv4(host) => host.to_string(),
        Host::Ipv6(host) => format!("[{}]", host),
    };
    let mut origin = format!("{}://{}", scheme, host);
    if let Some(port) = url.port() {
        origin.push(':');
        origin.push_str(&port.to_string());
    }
    Some(origin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn infer_server_origin_prefers_forwarded_headers() {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));
        headers.insert(
            "x-forwarded-host",
            HeaderValue::from_static("cloud.example.com"),
        );
        headers.insert(header::HOST, HeaderValue::from_static("127.0.0.1:19000"));

        assert_eq!(
            infer_server_origin(&headers).as_deref(),
            Some("https://cloud.example.com")
        );
    }

    #[test]
    fn infer_server_origin_can_fallback_to_origin_header() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://cloud.example.com:8443"),
        );

        assert_eq!(
            infer_server_origin(&headers).as_deref(),
            Some("https://cloud.example.com:8443")
        );
    }

    #[test]
    fn infer_server_origin_can_fallback_to_host_header() {
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, HeaderValue::from_static("127.0.0.1:19000"));

        assert_eq!(
            infer_server_origin(&headers).as_deref(),
            Some("http://127.0.0.1:19000")
        );
    }

    #[test]
    fn infer_server_origin_rejects_invalid_forwarded_host() {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));
        headers.insert(
            "x-forwarded-host",
            HeaderValue::from_static("cloud.example.com/evil"),
        );

        assert_eq!(infer_server_origin(&headers), None);
    }

    #[test]
    fn build_public_url_falls_back_to_relative_path() {
        let headers = HeaderMap::new();
        assert_eq!(
            build_public_url(&headers, "/ocs/v2.php/apps/files/api/v1/directEditing"),
            "/ocs/v2.php/apps/files/api/v1/directEditing"
        );
    }
}
