use std::sync::Arc;
#[derive(Debug, Clone)]
pub struct UserInfo {
    pub user_id: Arc<str>,
    pub username: Option<Arc<str>>,
    pub role_id: i16,
    pub session_id: Option<Arc<str>>,
    pub status: Option<Arc<str>>,
}
#[derive(Clone, Debug)]
pub struct RequestContext {

    pub request_id: Arc<str>,

    pub user_id: Option<Arc<str>>,

    pub client_ip: Arc<str>,

    pub token: Option<Arc<str>>,

    pub user_info: Option<UserInfo>,

    pub client_id: Option<Arc<str>>,
}
impl Default for RequestContext {
    fn default() -> Self {
        Self {
            request_id: "".into(),
            user_id: None,
            client_ip: "".into(),
            token: None,
            user_info: None,
            client_id: None,
        }
    }
}
impl RequestContext {

    pub fn new(
        request_id: impl Into<Arc<str>>,
        user_id: Option<Arc<str>>,
        client_ip: impl Into<Arc<str>>,
        token: Option<Arc<str>>,
    ) -> Self {
        Self {
            request_id: request_id.into(),
            user_id,
            client_ip: client_ip.into(),
            token,
            user_info: None,
            client_id: None,
        }
    }

    pub fn is_admin(&self) -> bool {
        if let Some(user) = &self.user_info {
            user.role_id == 0
        } else {
            false
        }
    }
}
