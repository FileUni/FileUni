use axum::body::Body;
use axum::http::HeaderValue;
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde_json::Value as JsonValue;
use std::sync::Arc;
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
pub struct Resp {
    pub success: bool,
    pub code: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>)]
    pub biz_code: Option<Arc<str>>,
    #[serde(skip_serializing_if = "is_arc_str_empty")]
    #[schema(value_type = String)]
    pub msg: Arc<str>,
    #[schema(value_type = Object)]
    pub data: Option<JsonValue>,
    #[serde(skip_serializing_if = "is_arc_str_empty")]
    #[schema(value_type = String)]
    pub req_id: Arc<str>,
    #[serde(skip_serializing_if = "is_arc_str_empty")]
    #[schema(value_type = String)]
    pub cip: Arc<str>,
}

fn is_arc_str_empty(s: &Arc<str>) -> bool {
    s.is_empty()
}

const OK_MSG: &str = "ok";
impl Default for Resp {
    fn default() -> Self {
        Self {
            success: true,
            code: 0,
            biz_code: None,
            msg: Arc::from(OK_MSG),
            data: None,
            req_id: Arc::from(""),
            cip: Arc::from(""),
        }
    }
}

impl Resp {
    pub fn ok(req_id: impl Into<Arc<str>>, cip: impl Into<Arc<str>>, data: JsonValue) -> Self {
        Self {
            success: true,
            code: 0,
            biz_code: None,
            msg: Arc::from(OK_MSG),
            data: Some(data),
            req_id: req_id.into(),
            cip: cip.into(),
        }
    }
    pub fn ok_with(
        req_id: impl Into<Arc<str>>,
        cip: impl Into<Arc<str>>,
        data: Option<JsonValue>,
    ) -> Self {
        Self {
            success: true,
            code: 0,
            biz_code: None,
            msg: Arc::from(OK_MSG),
            data,
            req_id: req_id.into(),
            cip: cip.into(),
        }
    }
    pub fn ok_msg(
        req_id: impl Into<Arc<str>>,
        cip: impl Into<Arc<str>>,
        msg: impl Into<Arc<str>>,
        data: Option<JsonValue>,
    ) -> Self {
        Self {
            success: true,
            code: 0,
            biz_code: None,
            msg: msg.into(),
            data,
            req_id: req_id.into(),
            cip: cip.into(),
        }
    }
    pub fn ok_empty(req_id: impl Into<Arc<str>>, cip: impl Into<Arc<str>>) -> Self {
        Self {
            success: true,
            code: 0,
            biz_code: None,
            msg: Arc::from(OK_MSG),
            data: None,
            req_id: req_id.into(),
            cip: cip.into(),
        }
    }
    pub fn ok_default() -> Self {
        Self::default()
    }
    pub fn err(
        code: u16,
        req_id: impl Into<Arc<str>>,
        cip: impl Into<Arc<str>>,
        msg: impl Into<Arc<str>>,
    ) -> Self {
        Self {
            success: false,
            code,
            biz_code: None,
            msg: msg.into(),
            data: None,
            req_id: req_id.into(),
            cip: cip.into(),
        }
    }
    pub fn err_biz(
        code: u16,
        biz_code: impl Into<Arc<str>>,
        req_id: impl Into<Arc<str>>,
        cip: impl Into<Arc<str>>,
        msg: impl Into<Arc<str>>,
    ) -> Self {
        Self {
            success: false,
            code,
            biz_code: Some(biz_code.into()),
            msg: msg.into(),
            data: None,
            req_id: req_id.into(),
            cip: cip.into(),
        }
    }
    pub fn ok_biz(
        code: u16,
        biz_code: impl Into<Arc<str>>,
        req_id: impl Into<Arc<str>>,
        cip: impl Into<Arc<str>>,
        msg: impl Into<Arc<str>>,
    ) -> Self {
        Self {
            success: true,
            code,
            biz_code: Some(biz_code.into()),
            msg: msg.into(),
            data: None,
            req_id: req_id.into(),
            cip: cip.into(),
        }
    }

    pub fn err_with_data<T: Serialize>(
        req_id: impl Into<Arc<str>>,
        cip: impl Into<Arc<str>>,
        biz_code: impl Into<Arc<str>>,
        msg: impl Into<Arc<str>>,
        value: T,
    ) -> Self {
        let data = serde_json::to_value(value).ok();
        Self {
            success: false,
            code: 400,
            biz_code: Some(biz_code.into()),
            msg: msg.into(),
            data,
            req_id: req_id.into(),
            cip: cip.into(),
        }
    }

    pub fn not_found(req_id: impl Into<Arc<str>>, cip: impl Into<Arc<str>>) -> Self {
        Self {
            success: false,
            code: 404,
            biz_code: Some(Arc::from("NOT_FOUND")),
            msg: Arc::from("Not Found"),
            data: None,
            req_id: req_id.into(),
            cip: cip.into(),
        }
    }

    pub fn ok_with_data<T: Serialize>(
        req_id: impl Into<Arc<str>>,
        cip: impl Into<Arc<str>>,
        value: T,
    ) -> Self {
        match serde_json::to_value(value) {
            Ok(data) => Self::ok(req_id, cip, data),
            Err(e) => {
                yh_console_log::yhlog(
                    "error",
                    &format!("Serialization failed in ok_with_data: {}", e),
                );
                Self::err_biz(
                    500,
                    Arc::from("SERIALIZATION_ERROR"),
                    req_id,
                    cip,
                    Arc::from("Failed to serialize response data"),
                )
            }
        }
    }
}


impl From<Resp> for Response<Body> {
    fn from(resp: Resp) -> Self {
        resp.into_response()
    }
}
impl IntoResponse for Resp {
    fn into_response(self) -> Response<Body> {
        fn build_json_response(status: StatusCode, body: impl Into<Body>) -> Response<Body> {
            let mut response = Response::new(body.into());
            *response.status_mut() = status;
            response
                .headers_mut()
                .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
            response
        }


        let body = match serde_json::to_vec(&self) {
            Ok(json) => json,
            Err(e) => {
                yh_console_log::yhlog(
                    "error",
                    &format!("Failed to serialize response to JSON: {}", e),
                );
                return build_json_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Body::from(r#"{"success":false,"code":500,"msg":"Internal Server Error"}"#),
                );
            }
        };
        let status = match self.code {
            0 => StatusCode::OK,
            400 => StatusCode::BAD_REQUEST,
            401 => StatusCode::UNAUTHORIZED,
            403 => StatusCode::FORBIDDEN,
            404 => StatusCode::NOT_FOUND,
            429 => StatusCode::TOO_MANY_REQUESTS,
            500 => StatusCode::INTERNAL_SERVER_ERROR,
            _ => match StatusCode::from_u16(self.code) {
                Ok(v) => v,
                Err(e) => {
                    yh_console_log::yhlog(
                        "warn",
                        &format!("Invalid HTTP status code {} in response: {}", self.code, e),
                    );
                    StatusCode::INTERNAL_SERVER_ERROR
                }
            },
        };
        build_json_response(status, Body::from(body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn test_resp_default() {
        let resp = Resp::default();
        assert!(resp.success);
        assert_eq!(resp.code, 0);
        assert_eq!(resp.msg.as_ref(), "ok");
        assert!(resp.data.is_none());
    }
    #[test]
    fn test_resp_ok() {
        let req_id: Arc<str> = Arc::from("req-123");
        let cip: Arc<str> = Arc::from("127.0.0.1");
        let data = json!({"id": 1});
        let resp = Resp::ok(req_id, cip, data);
        assert!(resp.success);
        assert_eq!(resp.code, 0);
        assert_eq!(resp.data, Some(json!({"id": 1})));
        assert_eq!(resp.req_id.as_ref(), "req-123");
        assert_eq!(resp.cip.as_ref(), "127.0.0.1");
    }
    #[test]
    fn test_resp_err_biz() {
        let req_id: Arc<str> = Arc::from("req-456");
        let cip: Arc<str> = Arc::from("192.168.1.1");
        let resp = Resp::err_biz(
            400,
            Arc::from("INVALID_PARAM"),
            req_id,
            cip,
            Arc::from("Invalid parameter"),
        );
        assert!(!resp.success);
        assert_eq!(resp.code, 400);
        assert_eq!(
            resp.biz_code.as_ref().map(|s| s.as_ref()),
            Some("INVALID_PARAM")
        );
        assert_eq!(resp.msg.as_ref(), "Invalid parameter");
    }
    #[test]
    fn test_resp_not_found() {
        let req_id: Arc<str> = Arc::from("req-789");
        let cip: Arc<str> = Arc::from("1.1.1.1");
        let resp = Resp::not_found(req_id, cip);
        assert!(!resp.success);
        assert_eq!(resp.code, 404);
        assert_eq!(
            resp.biz_code.as_ref().map(|s| s.as_ref()),
            Some("NOT_FOUND")
        );
    }
    #[test]
    fn test_serialization() -> Result<(), serde_json::Error> {
        let req_id: Arc<str> = Arc::from("req-abc");
        let cip: Arc<str> = Arc::from("8.8.8.8");
        let resp = Resp::ok_with_data(req_id, cip, vec![1, 2, 3]);
        let json_str = serde_json::to_string(&resp)?;
        assert!(json_str.contains("\"success\":true"));
        assert!(json_str.contains("\"data\":[1,2,3]"));
        assert!(json_str.contains("\"req_id\":\"req-abc\""));
        Ok(())
    }
    #[test]
    fn test_resp_ok_with_with_data() {
        let req_id: Arc<str> = Arc::from("req-ok-with");
        let cip: Arc<str> = Arc::from("10.0.0.1");
        let data = json!({"key": "value"});
        let resp = Resp::ok_with(req_id, cip, Some(data));
        assert!(resp.success);
        assert_eq!(resp.code, 0);
        assert_eq!(resp.data, Some(json!({"key": "value"})));
    }
    #[test]
    fn test_resp_ok_with_none_data() {
        let req_id: Arc<str> = Arc::from("req-ok-none");
        let cip: Arc<str> = Arc::from("10.0.0.2");
        let resp = Resp::ok_with(req_id, cip, None);
        assert!(resp.success);
        assert_eq!(resp.code, 0);
        assert!(resp.data.is_none());
    }
    #[test]
    fn test_resp_err_basic() {
        let req_id: Arc<str> = Arc::from("req-err");
        let cip: Arc<str> = Arc::from("10.0.0.3");
        let resp = Resp::err(401, req_id, cip, Arc::from("Unauthorized access"));
        assert!(!resp.success);
        assert_eq!(resp.code, 401);
        assert_eq!(resp.msg.as_ref(), "Unauthorized access");
        assert!(resp.data.is_none());
    }
}
