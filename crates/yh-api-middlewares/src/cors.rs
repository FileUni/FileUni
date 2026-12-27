use http::HeaderName;
use http::Method;
use std::str::FromStr;
use tower_http::cors::{Any, CorsLayer};

pub struct CorsMiddleware;
impl Default for CorsMiddleware {
    fn default() -> Self {
        Self::new()
    }
}
impl CorsMiddleware {
    pub fn new() -> Self {
        Self
    }

    pub fn get_layer(config: &crate::config::CorsConfig) -> CorsLayer {
        let allow_origin = if let Some(v) = config.allowed_origin.as_deref() {
            v
        } else {
            yh_console_log::yhlog("error", "CORS config missing 'allowed_origin'");
            return CorsLayer::new();
        };
        let allow_methods = if let Some(v) = config.allowed_methods.as_deref() {
            v
        } else {
            yh_console_log::yhlog("error", "CORS config missing 'allowed_methods'");
            return CorsLayer::new();
        };
        let allow_headers = if let Some(v) = config.allowed_headers.as_deref() {
            v
        } else {
            yh_console_log::yhlog("error", "CORS config missing 'allowed_headers'");
            return CorsLayer::new();
        };
        let allow_credentials = if let Some(v) = config.allow_credentials {
            v
        } else {
            yh_console_log::yhlog("error", "CORS config missing 'allow_credentials'");
            return CorsLayer::new();
        };
        let wildcard_origin = allow_origin == "*";
        let effective_allow_credentials = allow_credentials && !wildcard_origin;
        let mut layer = CorsLayer::new();

        if wildcard_origin {
            layer = layer.allow_origin(Any);
        } else {
            let origins: Vec<_> = allow_origin
                .split(',')
                .filter_map(|s: &str| match s.trim().parse() {
                    Ok(v) => Some(v),
                    Err(e) => {
                        yh_console_log::yhlog(
                            "error",
                            &format!("Invalid CORS origin '{}': {}. Origin entry ignored.", s, e),
                        );
                        None
                    }
                })
                .collect();
            if origins.is_empty() {
                yh_console_log::yhlog("error", "No valid CORS origins available after parsing");
                return CorsLayer::new();
            }
            layer = layer.allow_origin(origins);
        }

        if allow_methods == "*" {
            layer = layer.allow_methods(Any);
        } else {
            let methods: Vec<Method> = allow_methods
                .split(',')
                .filter_map(|s: &str| Method::from_str(s.trim()).ok())
                .collect();
            layer = layer.allow_methods(methods);
        }

        if allow_headers == "*" {
            layer = layer.allow_headers(Any);
        } else {
            let headers: Vec<HeaderName> = allow_headers
                .split(',')
                .filter_map(|s: &str| HeaderName::from_str(s.trim()).ok())
                .collect();
            layer = layer.allow_headers(headers);
        }

        if allow_credentials && wildcard_origin {
            yh_console_log::yhlog(
                "warn",
                "CORS credentials were disabled because wildcard origin '*' cannot be used with credentials.",
            );
        }
        if effective_allow_credentials {
            layer = layer.allow_credentials(true);
        }
        layer
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{CorsConfig, MiddlewareAppConfig};
    #[tokio::test]
    async fn test_cors_layer_generation() {
        let config = CorsConfig {
            allowed_origin: Some("*".into()),
            allowed_methods: Some("GET,POST".into()),
            allowed_headers: Some("Content-Type".into()),
            allow_credentials: Some(true),
        };
        let _layer = CorsMiddleware::get_layer(&config);

    }
    #[test]
    fn test_cors_config_with_credentials_and_wildcard_origin() {

        let mut app_config = MiddlewareAppConfig::default();
        app_config.middleware.cors.allowed_origin = Some("*".into());
        app_config.middleware.cors.allow_credentials = Some(true);

        let mut errors = Vec::new();
        app_config.validate(&mut errors);


        assert!(!errors.is_empty());
        let has_credential_error = errors
            .iter()
            .any(|e: &String| e.contains("'*'") && e.contains("credentials"));
        assert!(has_credential_error);
    }

    #[test]
    fn test_cors_config_valid_credentials() {
        let mut app_config = MiddlewareAppConfig::default();
        app_config.middleware.cors.allowed_origin = Some("https://example.com".into());
        app_config.middleware.cors.allow_credentials = Some(true);

        let mut errors = Vec::new();
        app_config.validate(&mut errors);


        let has_credential_error = errors
            .iter()
            .any(|e: &String| e.contains("'*'") && e.contains("credentials"));
        assert!(!has_credential_error);
    }
}
