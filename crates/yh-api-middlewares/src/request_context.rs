use http::Request;
pub use yh_config_infra::{RequestContext, UserInfo};

pub fn get_context<T>(req: &Request<T>) -> RequestContext {
    if let Some(ctx) = req.extensions().get::<RequestContext>() {
        ctx.to_owned()
    } else {
        RequestContext::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn test_get_context_returns_default_when_missing() {
        let req = Request::new(());
        let ctx = get_context(&req);
        assert!(ctx.request_id.is_empty());
        assert!(ctx.client_ip.is_empty());
        assert!(ctx.user_info.is_none());
    }

    #[test]
    fn test_get_context_returns_existing_context() {
        let mut req = Request::new(());
        let existing = RequestContext {
            request_id: Arc::from("rid-1"),
            client_ip: Arc::from("127.0.0.1"),
            client_id: Some(Arc::from("cid-1")),
            user_info: None,
            user_id: Some(Arc::from("uid-1")),
            token: Some(Arc::from("token-1")),
        };
        req.extensions_mut().insert(existing);
        let ctx = get_context(&req);
        assert_eq!(ctx.request_id.as_ref(), "rid-1");
        assert_eq!(ctx.client_ip.as_ref(), "127.0.0.1");
        assert_eq!(ctx.client_id.as_deref(), Some("cid-1"));
        assert_eq!(ctx.user_id.as_deref(), Some("uid-1"));
        assert_eq!(ctx.token.as_deref(), Some("token-1"));
    }
}
