use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ZeroTierProtocolKind {
    Web,
    Api,
    WebDav,
    S3,
    Sftp,
    Ftp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct ZeroTierExposurePlanItem {
    pub protocol: ZeroTierProtocolKind,
    pub enabled: bool,
    pub supported: bool,
    pub target_host: String,
    pub target_port: u16,
    pub path_hint: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct ZeroTierSupportMatrixItem {
    pub protocol: ZeroTierProtocolKind,
    pub supported: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ZeroTierRuntimeState {
    Disabled,
    ActionRequired,
    WaitingConfig,
    ReconnectPending,
    Joining,
    WaitingAssignedIp,
    Ready,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct ZeroTierRuntimeSnapshot {
    pub enabled: bool,
    pub configured: bool,
    pub started: bool,
    pub online: bool,
    pub joined: bool,
    pub runtime_state: ZeroTierRuntimeState,
    pub node_id: Option<String>,
    pub network_id: Option<String>,
    pub assigned_ip: Option<String>,
    pub last_error: Option<String>,
    pub plan: Vec<ZeroTierExposurePlanItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct ZeroTierGenerateKeypairResponse {
    pub identity_public: String,
    pub identity_secret: String,
    pub node_id: String,
}
