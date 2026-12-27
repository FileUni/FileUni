use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AcmeRunResult {
    #[schema(value_type = String)]
    pub id: Arc<str>,
    #[schema(value_type = String)]
    pub status: Arc<str>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DdnsRunResult {
    #[schema(value_type = String)]
    pub id: Arc<str>,
    #[schema(value_type = String)]
    pub status: Arc<str>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DdnsEntryInspectResult {
    #[schema(value_type = String)]
    pub id: Arc<str>,
    #[schema(value_type = String)]
    pub fqdn: Arc<str>,
    pub ipv4_enabled: bool,
    pub ipv6_enabled: bool,
    #[schema(value_type = Option<String>)]
    pub detected_ipv4: Option<Arc<str>>,
    pub detect_error_v4: Option<String>,
    #[schema(value_type = Option<String>)]
    pub detected_ipv6: Option<Arc<str>>,
    pub detect_error_v6: Option<String>,
    #[schema(value_type = Option<String>)]
    pub last_ipv4: Option<Arc<str>>,
    #[schema(value_type = Option<String>)]
    pub last_ipv6: Option<Arc<str>>,
    #[schema(value_type = Vec<String>)]
    pub dns_ipv4: Vec<Arc<str>>,
    pub dns_error_v4: Option<String>,
    #[schema(value_type = Vec<String>)]
    pub dns_ipv6: Vec<Arc<str>>,
    pub dns_error_v6: Option<String>,
    #[schema(value_type = Option<String>)]
    pub dns_used_server: Option<Arc<str>>,
    pub need_update_v4: bool,
    pub need_update_v6: bool,
    pub last_status: Option<String>,
    pub last_error: Option<String>,
    pub last_run_at: Option<chrono::DateTime<chrono::Utc>>,
}
