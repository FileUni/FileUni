use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, HeaderValue, Request, StatusCode, header};
use axum::response::{IntoResponse, Response};

use super::{DavPropfindMode, detect_propfind_mode};

pub fn dav_options_response(dav_level: &'static str, allow: &'static str) -> Response {
    let mut response = StatusCode::NO_CONTENT.into_response();
    let headers = response.headers_mut();
    headers.insert("DAV", HeaderValue::from_static(dav_level));
    headers.insert("Allow", HeaderValue::from_static(allow));
    headers.insert("MS-Author-Via", HeaderValue::from_static("DAV"));
    response
}

pub async fn rewrite_webdav_href_response(response: Response, alias_prefix: &str) -> Response {
    let (parts, body) = response.into_parts();
    let bytes = match to_bytes(body, 8 * 1024 * 1024).await {
        Ok(bytes) => bytes,
        Err(_) => return rebuild_response_without_content_length(parts, Body::empty()),
    };
    let text = match String::from_utf8(bytes.to_vec()) {
        Ok(text) => text,
        Err(_) => return rebuild_response_without_content_length(parts, Body::from(bytes)),
    };
    let rewritten = rewrite_href_xml(&text, alias_prefix);
    rebuild_response_without_content_length(parts, Body::from(rewritten))
}

fn rebuild_response_without_content_length(
    parts: axum::http::response::Parts,
    body: Body,
) -> Response {
    let mut response = Response::new(body);
    *response.status_mut() = parts.status;
    *response.version_mut() = parts.version;
    *response.extensions_mut() = parts.extensions;
    for (name, value) in &parts.headers {
        if name != header::CONTENT_LENGTH {
            response.headers_mut().append(name, value.clone());
        }
    }
    response
}

#[allow(clippy::result_large_err)]
pub async fn sniff_propfind_mode(
    req: Request<Body>,
    max_bytes: usize,
) -> Result<(Request<Body>, DavPropfindMode), Response> {
    if req.method().as_str() != "PROPFIND" {
        return Ok((req, DavPropfindMode::Unknown));
    }

    let (parts, body) = req.into_parts();
    let bytes = to_bytes(body, max_bytes)
        .await
        .map_err(|_| StatusCode::BAD_REQUEST.into_response())?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Ok((
        Request::from_parts(parts, Body::from(bytes)),
        detect_propfind_mode(text.as_str()),
    ))
}

pub fn resolve_alias_prefix(
    headers: &HeaderMap,
    req_path: &str,
    fallback: &str,
) -> (String, String) {
    let configured_prefix = headers
        .get("x-fileuni-webdav-alias-prefix")
        .and_then(|value| value.to_str().ok())
        .unwrap_or(fallback);
    let strip_prefix = if req_path.starts_with(configured_prefix) {
        configured_prefix
    } else {
        "/"
    };
    (configured_prefix.to_string(), strip_prefix.to_string())
}

fn rewrite_href_xml(xml: &str, alias_prefix: &str) -> String {
    let rewritten_upper = rewrite_href_tag(xml, "<D:href>", "</D:href>", alias_prefix);
    rewrite_href_tag(&rewritten_upper, "<d:href>", "</d:href>", alias_prefix)
}

fn rewrite_href_tag(xml: &str, open_tag: &str, close_tag: &str, alias_prefix: &str) -> String {
    let mut rest = xml;
    let mut output = String::with_capacity(xml.len() + 128);
    while let Some(start) = rest.find(open_tag) {
        let (before, from_open) = rest.split_at(start);
        output.push_str(before);
        let after_open = &from_open[open_tag.len()..];
        let Some(end) = after_open.find(close_tag) else {
            output.push_str(from_open);
            return output;
        };
        let (href, from_close) = after_open.split_at(end);
        output.push_str(open_tag);
        output.push_str(&rewrite_single_href(href, alias_prefix));
        output.push_str(close_tag);
        rest = &from_close[close_tag.len()..];
    }
    output.push_str(rest);
    output
}

fn rewrite_single_href(href: &str, alias_prefix: &str) -> String {
    if href.starts_with("http://") || href.starts_with("https://") || href.starts_with(alias_prefix)
    {
        return href.to_string();
    }
    if href == "/" {
        return format!("{}/", alias_prefix.trim_end_matches('/'));
    }
    if href.starts_with('/') {
        return format!("{}{}", alias_prefix.trim_end_matches('/'), href);
    }
    format!("{}/{}", alias_prefix.trim_end_matches('/'), href)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::header;

    #[test]
    fn rewrite_single_href_prefixes_relative_and_absolute_paths() {
        assert_eq!(
            rewrite_single_href("/Photos/a.jpg", "/public.php/dav/files/token"),
            "/public.php/dav/files/token/Photos/a.jpg"
        );
        assert_eq!(
            rewrite_single_href("Photos/a.jpg", "/public.php/dav/files/token"),
            "/public.php/dav/files/token/Photos/a.jpg"
        );
    }

    #[test]
    fn rewrite_single_href_keeps_prefixed_and_absolute_urls() {
        assert_eq!(
            rewrite_single_href(
                "/public.php/dav/files/token/Photos/a.jpg",
                "/public.php/dav/files/token"
            ),
            "/public.php/dav/files/token/Photos/a.jpg"
        );
        assert_eq!(
            rewrite_single_href(
                "https://example.com/public.php/dav/files/token/Photos/a.jpg",
                "/public.php/dav/files/token"
            ),
            "https://example.com/public.php/dav/files/token/Photos/a.jpg"
        );
    }

    #[test]
    fn rewrite_href_xml_updates_uppercase_href_tags() {
        let xml = concat!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>",
            "<D:multistatus xmlns:D=\"DAV:\">",
            "<D:response><D:href>/low-resource-webdav/</D:href></D:response>",
            "<D:response><D:href>/low-resource-webdav/hello.txt</D:href></D:response>",
            "</D:multistatus>"
        );
        let rewritten = rewrite_href_xml(xml, "/dav");
        assert!(rewritten.contains("<D:href>/dav/low-resource-webdav/</D:href>"));
        assert!(rewritten.contains("<D:href>/dav/low-resource-webdav/hello.txt</D:href>"));
    }

    #[tokio::test]
    async fn rewrite_webdav_href_response_updates_content_length() {
        let xml = concat!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>",
            "<D:multistatus xmlns:D=\"DAV:\">",
            "<D:response><D:href>/Docs/demo.txt</D:href></D:response>",
            "</D:multistatus>"
        );
        let response = Response::builder()
            .header(header::CONTENT_LENGTH, xml.len().to_string())
            .body(Body::from(xml))
            .expect("response should build");

        let rewritten = rewrite_webdav_href_response(response, "/dav").await;
        assert!(
            rewritten.headers().get(header::CONTENT_LENGTH).is_none(),
            "rewritten response should not keep stale content-length"
        );
        let body = to_bytes(rewritten.into_body(), 1024 * 1024)
            .await
            .expect("rewritten body should read");

        assert!(String::from_utf8_lossy(&body).contains("<D:href>/dav/Docs/demo.txt</D:href>"));
    }
}
