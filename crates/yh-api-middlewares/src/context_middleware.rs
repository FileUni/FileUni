use crate::request_context::RequestContext;
use axum::body::Body;
use axum::middleware::Next;
use axum::response::Response;
use http::Request;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone)]
pub struct ContextMiddleware {
    pub request_id_header: String,
    pub client_id_header: String,
    pub ip_headers: Vec<String>,
}
impl Default for ContextMiddleware {
    fn default() -> Self {
        Self {
            request_id_header: "x-request-id".to_string(),
            client_id_header: "x-client-id".to_string(),
            ip_headers: vec!["x-forwarded-for".to_string(), "x-real-ip".to_string()],
        }
    }
}
impl ContextMiddleware {

    pub fn new(
        request_id_header: String,
        client_id_header: String,
        ip_headers: Vec<String>,
    ) -> Self {
        Self {
            request_id_header,
            client_id_header,
            ip_headers,
        }
    }

    pub async fn run(&self, req: Request<Body>, next: Next) -> Response {

        let request_id = generate_request_id();

        let mut client_ip: Arc<str> = "127.0.0.1".into();
        for header_name in &self.ip_headers {
            if let Some(ip_val) = req.headers().get(header_name.as_str())
                && let Ok(ip_str) = ip_val.to_str()
            {

                if header_name.eq_ignore_ascii_case("x-forwarded-for") {
                    if let Some(first_ip) = ip_str.split(',').next() {
                        client_ip = first_ip.trim().into();
                        break;
                    }
                } else {
                    client_ip = ip_str.into();
                    break;
                }
            }
        }

        let mut client_id = None;
        if let Some(cid_val) = req.headers().get(&self.client_id_header)
            && let Ok(cid_str) = cid_val.to_str()
        {
            client_id = Some(cid_str.into());
        }
        let user_info = req
            .extensions()
            .get::<RequestContext>()
            .and_then(|existing_context| existing_context.user_info.as_ref().cloned());
        let context = RequestContext {
            client_ip,
            request_id: request_id.as_str().into(),
            client_id,
            user_info,
            user_id: None,
            token: None,
        };
        let mut req = req;
        req.extensions_mut().insert(context);

        let mut response = next.run(req).await;

        if response.status().as_u16() == 101 {
            return response;
        }

        if let (Ok(hn), Ok(hv)) = (
            http::header::HeaderName::try_from(&self.request_id_header),
            http::HeaderValue::from_str(&request_id),
        ) {
            response.headers_mut().insert(hn, hv);
        }
        response
    }
}

fn generate_request_id() -> String {
    let now = chrono::Utc::now();
    let date_str = now.format("%Y%m%d").to_string();
    let time_str = now.format("%H%M%S").to_string();

    let random_suffix: String = Uuid::new_v4()
        .simple()
        .to_string()
        .chars()
        .take(8)
        .collect();
    format!("{}-{}-{}", date_str, time_str, random_suffix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_request_id_format() {
        let id = generate_request_id();

        let mut parts = id.splitn(3, '-');
        let date_part = parts.next().map_or("", |v| v);
        let time_part = parts.next().map_or("", |v| v);
        let random_part = parts.next().map_or("", |v| v);

        assert!(!date_part.is_empty(), "date part should exist");
        assert!(!time_part.is_empty(), "time part should exist");
        assert!(!random_part.is_empty(), "random suffix should exist");


        assert_eq!(date_part.len(), 8, "Date part should be 8 characters");
        assert!(
            date_part.chars().all(|c| c.is_ascii_digit()),
            "Date part should be all digits"
        );


        assert_eq!(time_part.len(), 6, "Time part should be 6 characters");
        assert!(
            time_part.chars().all(|c| c.is_ascii_digit()),
            "Time part should be all digits"
        );


        assert_eq!(random_part.len(), 8, "Random suffix should be 8 characters");
    }

    #[test]
    fn test_generate_request_id_uniqueness() {
        let id1 = generate_request_id();
        let id2 = generate_request_id();

        assert_ne!(id1, id2, "Request IDs should be unique");
    }

    #[test]
    fn test_context_middleware_default() {
        let middleware = ContextMiddleware::default();
        assert_eq!(middleware.request_id_header, "x-request-id");
        assert_eq!(middleware.client_id_header, "x-client-id");
        assert_eq!(middleware.ip_headers, vec!["x-forwarded-for", "x-real-ip"]);
    }

    #[test]
    fn test_context_middleware_new() {
        let middleware = ContextMiddleware::new(
            "x-custom-rid".to_string(),
            "x-custom-cid".to_string(),
            vec!["cf-connecting-ip".to_string()],
        );
        assert_eq!(middleware.request_id_header, "x-custom-rid");
        assert_eq!(middleware.client_id_header, "x-custom-cid");
        assert_eq!(middleware.ip_headers, vec!["cf-connecting-ip"]);
    }

    #[test]
    fn test_request_context_default() {
        let context = RequestContext::default();

        assert!(context.request_id.is_empty());
        assert!(context.client_ip.is_empty());
        assert!(context.user_id.is_none());
        assert!(context.token.is_none());
        assert!(context.client_id.is_none());
        assert!(context.user_info.is_none());
    }

    #[test]
    fn test_ip_extraction_from_x_forwarded_for() {

        let xff_value = "192.168.1.1, 10.0.0.1, 172.16.0.1";
        let first_ip = match xff_value.split(',').next() {
            Some(ip) => ip.trim(),
            None => "",
        };
        assert_eq!(first_ip, "192.168.1.1");
    }

    #[test]
    fn test_ip_extraction_single_ip() {
        let xff_value = "192.168.1.1";
        let first_ip = match xff_value.split(',').next() {
            Some(ip) => ip.trim(),
            None => "",
        };
        assert_eq!(first_ip, "192.168.1.1");
    }

    #[test]
    fn test_ip_extraction_with_spaces() {
        let xff_value = "  192.168.1.1 , 10.0.0.1 ";
        let first_ip = match xff_value.split(',').next() {
            Some(ip) => ip.trim(),
            None => "",
        };
        assert_eq!(first_ip, "192.168.1.1");
    }

    #[test]
    fn test_client_id_header_case_sensitivity() {

        let header_name = "X-Client-Id";
        let lower_name = header_name.to_lowercase();

        assert_eq!(lower_name, "x-client-id");
    }

    #[test]
    fn test_request_id_contains_date_components() {
        let id = generate_request_id();
        let now = chrono::Utc::now();
        let expected_date_prefix = now.format("%Y%m%d").to_string();

        assert!(
            id.starts_with(&expected_date_prefix),
            "Request ID should start with current date"
        );
    }
}
