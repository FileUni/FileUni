use axum::{
    Router,
    body::Body,
    http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, uri::PathAndQuery},
    response::{IntoResponse, Response},
};
use tower::ServiceExt;
use yh_api_middlewares::RequestContext;
use yh_console_log::yhlog;
use yh_file_manager_serv_webdav::nextcloud::alias::{
    dav_options_response, rewrite_webdav_href_response,
};

pub fn is_nextcloud_webdav_alias_path(path: &str) -> bool {


    matches!(
        path,
        "/remote.php/dav" | "/remote.php/dav/" | "/remote.php/webdav" | "/remote.php/webdav/"
    )
}

pub fn nextcloud_dav_options_response() -> Response {
    dav_options_response(
        "1",
        "OPTIONS, PROPFIND, PROPPATCH, GET, HEAD, PUT, DELETE, MKCOL, COPY, MOVE, REPORT, SEARCH",
    )
}

struct AliasRouteTriplet<'a> {
    root: &'a str,
    slash: String,
    path: String,
}

fn alias_route_triplet(route_base: &str) -> AliasRouteTriplet<'_> {
    AliasRouteTriplet {
        root: route_base,
        slash: format!("{}/", route_base.trim_end_matches('/')),
        path: format!("{}/{{*path}}", route_base.trim_end_matches('/')),
    }
}

fn alias_prefix(alias_base: &str, segment: &str) -> String {
    format!("{}/{}", alias_base, segment)
}

pub fn mount_nextcloud_webdav_aliases(
    router: Router,
    webdav_router: Router,
    public_webdav_router: Router,
) -> Router {
    let router = mount_static_webdav_alias_triplet(
        router,
        webdav_router.clone(),
        "/remote.php/webdav",
        "/remote.php/webdav",
    );
    let router = mount_user_webdav_alias_triplet(
        router,
        webdav_router,
        "/remote.php/dav/files/{user}",
        "/remote.php/dav/files",
    );
    mount_public_share_webdav_alias_triplet(
        router,
        public_webdav_router,
        "/public.php/dav/files/{token}",
        "/public.php/dav/files",
    )
}

fn mount_static_webdav_alias_triplet(
    router: Router,
    webdav_router: Router,
    route_base: &str,
    alias_prefix: &str,
) -> Router {
    let routes = alias_route_triplet(route_base);
    let root_prefix = alias_prefix.to_string();
    let slash_prefix = root_prefix.clone();
    let path_prefix = root_prefix.clone();
    let root_router = webdav_router.clone();
    let slash_router = webdav_router.clone();
    let path_router = webdav_router;

    router
        .route(
            routes.root,
            axum::routing::any(move |req: axum::http::Request<Body>| {
                let webdav_router = root_router.clone();
                let alias_prefix = root_prefix.clone();
                async move { forward_webdav_alias(req, webdav_router, alias_prefix).await }
            }),
        )
        .route(
            routes.slash.as_str(),
            axum::routing::any(move |req: axum::http::Request<Body>| {
                let webdav_router = slash_router.clone();
                let alias_prefix = slash_prefix.clone();
                async move { forward_webdav_alias(req, webdav_router, alias_prefix).await }
            }),
        )
        .route(
            routes.path.as_str(),
            axum::routing::any(move |req: axum::http::Request<Body>| {
                let webdav_router = path_router.clone();
                let alias_prefix = path_prefix.clone();
                async move { forward_webdav_alias(req, webdav_router, alias_prefix).await }
            }),
        )
}

fn mount_user_webdav_alias_triplet(
    router: Router,
    webdav_router: Router,
    route_base: &str,
    alias_base: &str,
) -> Router {
    let routes = alias_route_triplet(route_base);
    let root_alias_base = alias_base.to_string();
    let slash_alias_base = root_alias_base.clone();
    let path_alias_base = root_alias_base.clone();
    let root_router = webdav_router.clone();
    let slash_router = webdav_router.clone();
    let path_router = webdav_router;

    router
        .route(
            routes.root,
            axum::routing::any(
                move |axum::extract::Path(user): axum::extract::Path<String>,
                      req: axum::http::Request<Body>| {
                    let webdav_router = root_router.clone();
                    let alias_base = root_alias_base.clone();
                    async move {
                        forward_webdav_alias(
                            req,
                            webdav_router,
                            alias_prefix(alias_base.as_str(), user.as_str()),
                        )
                        .await
                    }
                },
            ),
        )
        .route(
            routes.slash.as_str(),
            axum::routing::any(
                move |axum::extract::Path(user): axum::extract::Path<String>,
                      req: axum::http::Request<Body>| {
                    let webdav_router = slash_router.clone();
                    let alias_base = slash_alias_base.clone();
                    async move {
                        forward_webdav_alias(
                            req,
                            webdav_router,
                            alias_prefix(alias_base.as_str(), user.as_str()),
                        )
                        .await
                    }
                },
            ),
        )
        .route(
            routes.path.as_str(),
            axum::routing::any(
                move |axum::extract::Path((user, _path)): axum::extract::Path<(String, String)>,
                      req: axum::http::Request<Body>| {
                    let webdav_router = path_router.clone();
                    let alias_base = path_alias_base.clone();
                    async move {
                        forward_webdav_alias(
                            req,
                            webdav_router,
                            alias_prefix(alias_base.as_str(), user.as_str()),
                        )
                        .await
                    }
                },
            ),
        )
}

fn mount_public_share_webdav_alias_triplet(
    router: Router,
    public_webdav_router: Router,
    route_base: &str,
    alias_base: &str,
) -> Router {
    let routes = alias_route_triplet(route_base);
    let root_alias_base = alias_base.to_string();
    let slash_alias_base = root_alias_base.clone();
    let path_alias_base = root_alias_base.clone();
    let root_router = public_webdav_router.clone();
    let slash_router = public_webdav_router.clone();
    let path_router = public_webdav_router;

    router
        .route(
            routes.root,
            axum::routing::any(
                move |axum::extract::Path(token): axum::extract::Path<String>,
                      req: axum::http::Request<Body>| {
                    let public_webdav_router = root_router.clone();
                    let alias_base = root_alias_base.clone();
                    async move {
                        forward_public_webdav_alias(
                            req,
                            public_webdav_router,
                            alias_prefix(alias_base.as_str(), token.as_str()),
                            token,
                        )
                        .await
                    }
                },
            ),
        )
        .route(
            routes.slash.as_str(),
            axum::routing::any(
                move |axum::extract::Path(token): axum::extract::Path<String>,
                      req: axum::http::Request<Body>| {
                    let public_webdav_router = slash_router.clone();
                    let alias_base = slash_alias_base.clone();
                    async move {
                        forward_public_webdav_alias(
                            req,
                            public_webdav_router,
                            alias_prefix(alias_base.as_str(), token.as_str()),
                            token,
                        )
                        .await
                    }
                },
            ),
        )
        .route(
            routes.path.as_str(),
            axum::routing::any(
                move |axum::extract::Path((token, _path)): axum::extract::Path<(
                    String,
                    String,
                )>,
                      req: axum::http::Request<Body>| {
                    let public_webdav_router = path_router.clone();
                    let alias_base = path_alias_base.clone();
                    async move {
                        forward_public_webdav_alias(
                            req,
                            public_webdav_router,
                            alias_prefix(alias_base.as_str(), token.as_str()),
                            token,
                        )
                        .await
                    }
                },
            ),
        )
}

async fn forward_webdav_alias(
    req: axum::http::Request<Body>,
    webdav_router: Router,
    alias_prefix: String,
) -> Response {
    forward_dav_alias(
        req,
        webdav_router,
        alias_prefix,
        Vec::new(),
        "WebDAV forward failed",
    )
    .await
}

async fn forward_public_webdav_alias(
    req: axum::http::Request<Body>,
    public_webdav_router: Router,
    alias_prefix: String,
    share_token: String,
) -> Response {
    forward_dav_alias(
        req,
        public_webdav_router,
        alias_prefix,
        vec![("x-fileuni-public-share-token", share_token)],
        "Public WebDAV forward failed",
    )
    .await
}

async fn forward_dav_alias(
    mut req: axum::http::Request<Body>,
    router: Router,
    alias_prefix: String,
    extra_headers: Vec<(&'static str, String)>,
    error_message: &'static str,
) -> Response {
    if req.method() == Method::OPTIONS {
        return nextcloud_dav_options_response();
    }

    let original_method = req.method().clone();
    let original_path = req.uri().path().to_string();
    let request_context = req.extensions().get::<RequestContext>().cloned();
    if let Err(response) = prepare_alias_request(&mut req, alias_prefix.as_str(), &extra_headers) {
        return *response;
    }

    match router.oneshot(req).await {
        Ok(resp)
            if resp.status() == StatusCode::MULTI_STATUS
                && (original_method.as_str() == "PROPFIND"
                    || original_method.as_str() == "PROPPATCH") =>
        {
            rewrite_webdav_href_response(resp, alias_prefix.as_str()).await
        }
        Ok(resp) => resp,
        Err(err) => {
            let request_id = request_context
                .as_ref()
                .map(|ctx| ctx.request_id.as_ref())
                .unwrap_or("unknown");
            let client_ip = request_context
                .as_ref()
                .map(|ctx| ctx.client_ip.as_ref())
                .unwrap_or("unknown");
            yhlog(
                "error",
                &format!(
                    "Nextcloud WebDAV alias forward failed: method={} path={} alias_prefix={} request_id={} client_ip={} error={}",
                    original_method, original_path, alias_prefix, request_id, client_ip, err
                ),
            );
            (StatusCode::INTERNAL_SERVER_ERROR, error_message).into_response()
        }
    }
}

fn prepare_alias_request(
    req: &mut axum::http::Request<Body>,
    alias_prefix: &str,
    extra_headers: &[(&'static str, String)],
) -> Result<(), Box<Response>> {
    let relative_path = normalize_alias_relative_path(
        req.uri()
            .path()
            .strip_prefix(alias_prefix)
            .unwrap_or(req.uri().path()),
    );
    let new_paq = match req.uri().query() {
        Some(q) => format!("{}?{}", relative_path, q),
        None => relative_path.to_string(),
    };
    let paq = new_paq
        .parse::<PathAndQuery>()
        .map_err(|_| Box::new((StatusCode::BAD_REQUEST, "Invalid URI").into_response()))?;
    let mut parts = req.uri().clone().into_parts();
    parts.path_and_query = Some(paq);
    let uri = Uri::from_parts(parts)
        .map_err(|_| Box::new((StatusCode::BAD_REQUEST, "Invalid URI").into_response()))?;
    *req.uri_mut() = uri;

    insert_alias_header(
        req.headers_mut(),
        "x-fileuni-webdav-alias-prefix",
        alias_prefix,
    );
    for (name, value) in extra_headers {
        insert_alias_header(req.headers_mut(), name, value.as_str());
    }
    Ok(())
}

fn insert_alias_header(headers: &mut HeaderMap, name: &'static str, value: &str) {
    if let Ok(header_value) = HeaderValue::from_str(value) {
        headers.insert(name, header_value);
    }
}

fn normalize_alias_relative_path(path: &str) -> &str {
    if path.is_empty() { "/" } else { path }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Request;

    #[test]
    fn alias_route_triplet_builds_root_slash_and_path() {
        let routes = alias_route_triplet("/remote.php/dav/files/{user}");

        assert_eq!(routes.root, "/remote.php/dav/files/{user}");
        assert_eq!(routes.slash, "/remote.php/dav/files/{user}/");
        assert_eq!(routes.path, "/remote.php/dav/files/{user}/{*path}");
    }

    #[test]
    fn prepare_alias_request_rewrites_uri_and_headers() {
        let mut req = Request::builder()
            .uri("/public.php/dav/files/token/Docs/demo.txt?x=1")
            .body(Body::empty())
            .expect("request should build");

        prepare_alias_request(
            &mut req,
            "/public.php/dav/files/token",
            &[("x-fileuni-public-share-token", "token".to_string())],
        )
        .expect("request should rewrite");

        assert_eq!(req.uri().path(), "/Docs/demo.txt");
        assert_eq!(req.uri().query(), Some("x=1"));
        assert_eq!(
            req.headers()
                .get("x-fileuni-webdav-alias-prefix")
                .and_then(|value| value.to_str().ok()),
            Some("/public.php/dav/files/token")
        );
        assert_eq!(
            req.headers()
                .get("x-fileuni-public-share-token")
                .and_then(|value| value.to_str().ok()),
            Some("token")
        );
    }
}
