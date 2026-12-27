use base64::{Engine as _, engine::general_purpose::STANDARD};
pub struct YhBaseAuth {
    pub username: String,
    pub password: String,
}
impl YhBaseAuth {
    pub fn new(username: &str, password: &str) -> Self {
        Self {
            username: username.to_string(),
            password: password.to_string(),
        }
    }
    pub async fn run(&self, headers: &http::HeaderMap) -> Result<(), String> {
        let auth_header = headers
            .get("authorization")
            .ok_or("Missing Authorization header")?
            .to_str()
            .map_err(|_| "Invalid Authorization header")?;
        let Some(payload) = auth_header.strip_prefix("Basic ") else {
            return Err("Invalid Authorization scheme".to_string());
        };
        let decoded = STANDARD.decode(payload).map_err(|_| "Invalid Base64")?;
        let credentials = String::from_utf8(decoded).map_err(|_| "Invalid UTF-8")?;
        let Some((username, password)) = credentials.split_once(':') else {
            return Err("Invalid credentials format".to_string());
        };
        if username != self.username || password != self.password {
            return Err("Invalid username or password".to_string());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use http::HeaderMap;
    use http::header::HeaderValue;

    fn create_auth_header(username: &str, password: &str) -> String {
        let credentials = format!("{}:{}", username, password);
        format!("Basic {}", STANDARD.encode(credentials))
    }

    fn parse_header_value(raw: &str) -> Option<HeaderValue> {
        raw.parse::<HeaderValue>().ok()
    }

    #[tokio::test]
    async fn test_valid_credentials() {
        let auth = YhBaseAuth::new("admin", "secret123");
        let mut headers = HeaderMap::new();
        let hv_opt = parse_header_value(&create_auth_header("admin", "secret123"));
        assert!(hv_opt.is_some());
        if let Some(hv) = hv_opt {
            headers.insert("authorization", hv);
        }

        let result = auth.run(&headers).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_invalid_username() {
        let auth = YhBaseAuth::new("admin", "secret123");
        let mut headers = HeaderMap::new();
        let hv_opt = parse_header_value(&create_auth_header("wronguser", "secret123"));
        assert!(hv_opt.is_some());
        if let Some(hv) = hv_opt {
            headers.insert("authorization", hv);
        }

        let result = auth.run(&headers).await;
        assert!(result.is_err());
        if let Err(msg) = result {
            assert_eq!(msg, "Invalid username or password");
        }
    }

    #[tokio::test]
    async fn test_invalid_password() {
        let auth = YhBaseAuth::new("admin", "secret123");
        let mut headers = HeaderMap::new();
        let hv_opt = parse_header_value(&create_auth_header("admin", "wrongpass"));
        assert!(hv_opt.is_some());
        if let Some(hv) = hv_opt {
            headers.insert("authorization", hv);
        }

        let result = auth.run(&headers).await;
        assert!(result.is_err());
        if let Err(msg) = result {
            assert_eq!(msg, "Invalid username or password");
        }
    }

    #[tokio::test]
    async fn test_missing_authorization_header() {
        let auth = YhBaseAuth::new("admin", "secret123");
        let headers = HeaderMap::new();

        let result = auth.run(&headers).await;
        assert!(result.is_err());
        if let Err(msg) = result {
            assert_eq!(msg, "Missing Authorization header");
        }
    }

    #[tokio::test]
    async fn test_invalid_auth_scheme() {
        let auth = YhBaseAuth::new("admin", "secret123");
        let mut headers = HeaderMap::new();
        let hv_opt = parse_header_value("Bearer token123");
        assert!(hv_opt.is_some());
        if let Some(hv) = hv_opt {
            headers.insert("authorization", hv);
        }

        let result = auth.run(&headers).await;
        assert!(result.is_err());
        if let Err(msg) = result {
            assert_eq!(msg, "Invalid Authorization scheme");
        }
    }

    #[tokio::test]
    async fn test_invalid_base64() {
        let auth = YhBaseAuth::new("admin", "secret123");
        let mut headers = HeaderMap::new();
        let hv_opt = parse_header_value("Basic !!invalid-base64!!");
        assert!(hv_opt.is_some());
        if let Some(hv) = hv_opt {
            headers.insert("authorization", hv);
        }

        let result = auth.run(&headers).await;
        assert!(result.is_err());
        if let Err(msg) = result {
            assert_eq!(msg, "Invalid Base64");
        }
    }

    #[tokio::test]
    async fn test_missing_colon_in_credentials() {
        let auth = YhBaseAuth::new("admin", "secret123");
        let mut headers = HeaderMap::new();

        let hv_opt = parse_header_value("Basic YWRtaW5zZWNyZXQxMjM=");
        assert!(hv_opt.is_some());
        if let Some(hv) = hv_opt {
            headers.insert("authorization", hv);
        }

        let result = auth.run(&headers).await;
        assert!(result.is_err());
        if let Err(msg) = result {
            assert_eq!(msg, "Invalid credentials format");
        }
    }

    #[tokio::test]
    async fn test_empty_password() {
        let auth = YhBaseAuth::new("admin", "");
        let mut headers = HeaderMap::new();
        let hv_opt = parse_header_value(&create_auth_header("admin", ""));
        assert!(hv_opt.is_some());
        if let Some(hv) = hv_opt {
            headers.insert("authorization", hv);
        }

        let result = auth.run(&headers).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_special_characters_in_password() {
        let auth = YhBaseAuth::new("admin", "p@ss:w&rd!");
        let mut headers = HeaderMap::new();
        let hv_opt = parse_header_value(&create_auth_header("admin", "p@ss:w&rd!"));
        assert!(hv_opt.is_some());
        if let Some(hv) = hv_opt {
            headers.insert("authorization", hv);
        }

        let result = auth.run(&headers).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_colon_in_password() {
        let auth = YhBaseAuth::new("admin", "pass:word");
        let mut headers = HeaderMap::new();
        let hv_opt = parse_header_value(&create_auth_header("admin", "pass:word"));
        assert!(hv_opt.is_some());
        if let Some(hv) = hv_opt {
            headers.insert("authorization", hv);
        }

        let result = auth.run(&headers).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_unicode_credentials() {
        let auth = YhBaseAuth::new("用户", "密码123");
        let mut headers = HeaderMap::new();
        let hv_opt = parse_header_value(&create_auth_header("用户", "密码123"));
        assert!(hv_opt.is_some());
        if let Some(hv) = hv_opt {
            headers.insert("authorization", hv);
        }

        let result = auth.run(&headers).await;
        assert!(result.is_ok());
    }
}
