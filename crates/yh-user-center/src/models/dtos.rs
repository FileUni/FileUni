use super::client_passwords::Model as ClientPasswordModel;
use super::users::{Model as UserModel, UserStatus};
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use utoipa::{IntoParams, ToSchema};
use yh_captcha_code::captcha_service::CaptchaDifficulty;
use yh_safeaccess_guard::RiskLevel;
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CreateUserRequest {
    pub username: String,
    pub email: Option<String>,
    pub password: String,
    pub full_name: String,
    pub nickname: Option<String>,
    pub bio: Option<String>,
    pub phone: Option<String>,
    pub other_phones: Option<Vec<String>>,
    pub security_question: Option<String>,
    pub security_answer: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RegisterUserRequest {
    pub method: Option<String>,
    pub username: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub password: String,
    pub verification_token: Option<String>,
    pub verification_code: Option<String>,
    pub captcha_token: Option<String>,
    pub captcha_code: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UpdateUserRequest {
    pub full_name: Option<String>,
    pub nickname: Option<String>,
    pub bio: Option<String>,
    pub phone: Option<String>,
    pub other_phones: Option<Vec<String>>,
    pub email: Option<String>,
    pub status: Option<String>,
    pub role_id: Option<i16>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UpdateProfileRequest {
    pub full_name: Option<String>,
    pub nickname: Option<String>,
    pub bio: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub other_phones: Option<Vec<String>>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct LoginRequest {
    pub username_or_email_or_phone_or_uid: String,
    pub password: String,
    #[serde(default)]
    pub totp_code: Option<String>,

    pub captcha_token: Option<String>,

    pub captcha_code: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct TotpStatusResponse {
    pub enabled: bool,
    pub backup_remaining: usize,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct TotpBeginRequest {
    pub password: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct TotpBeginResponse {
    pub secret: String,
    pub otpauth_url: String,
    pub setup_token: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct TotpConfirmRequest {
    pub setup_token: String,
    pub code: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct TotpCodeRequest {
    pub code: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct TotpBackupCodesResponse {
    pub backup_codes: Vec<String>,
}
#[derive(Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct AdminResetTotpRequest {
    #[serde(default)]
    pub totp_code: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CreateClientPasswordRequest {
    pub name: String,
    pub password: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ClientPasswordItem {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
}
impl From<ClientPasswordModel> for ClientPasswordItem {
    fn from(item: ClientPasswordModel) -> Self {
        ClientPasswordItem {
            id: item.id,
            name: item.name,
            created_at: item.created_at.to_rfc3339(),
            last_used_at: item.last_used_at.map(|dt| dt.to_rfc3339()),
        }
    }
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ClientPasswordListResponse {
    pub items: Vec<ClientPasswordItem>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ClientPasswordCreatedResponse {
    pub id: String,
    pub name: String,
    pub password: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ChangePasswordRequest {
    pub old_password: String,
    pub new_password: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct DeleteAccountRequest {
    pub password: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UserResponse {
    pub id: String,
    pub username: String,
    pub email: Option<String>,
    pub full_name: String,
    pub nickname: Option<String>,
    pub bio: Option<String>,
    pub phone: Option<String>,
    pub other_phones: Option<Vec<String>>,
    pub email_verified: bool,
    pub phone_verified: bool,
    pub role_id: i16,
    pub status: UserStatus,
    pub created_at: String,
    pub updated_at: String,
    pub last_login_at: Option<String>,
    pub is_deleted: bool,
}
impl From<UserModel> for UserResponse {
    fn from(user: UserModel) -> Self {

        let other_phones: Option<Vec<String>> = match &user.other_phones {
            Some(json_str) => serde_json::from_str::<Vec<String>>(json_str).ok(),
            None => None,
        };
        UserResponse {
            id: user.id.to_string(),
            username: user.username,
            email: user.email,
            full_name: user.full_name,
            nickname: user.nickname,
            bio: user.bio,
            phone: user.phone,
            other_phones,
            email_verified: user.email_verified,
            phone_verified: user.phone_verified,
            role_id: user.role_id,
            status: match UserStatus::from_str(&user.status) {
                Ok(status) => status,
                Err(_) => UserStatus::Inactive("inactive".to_string()),
            },
            created_at: user.created_at.to_rfc3339(),
            updated_at: user.updated_at.to_rfc3339(),
            last_login_at: user.last_login_at.map(|dt| dt.to_rfc3339()),
            is_deleted: user.deleted_at.is_some(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct JwtTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub at_expires_in: i64,
    pub rt_expires_in: i64,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct LoginResponse {
    pub user: UserResponse,
    pub tokens: JwtTokens,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RefreshTokenRequest {
    pub refresh_token: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RefreshTokenResponse {
    pub tokens: JwtTokens,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UserQueryParams {
    pub username: Option<String>,
    pub email: Option<String>,
    pub status: Option<UserStatus>,
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UpdateUsernameRequest {
    pub new_username: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ForgotPasswordRequest {
    pub username_or_email_or_phone_or_uid: String,

    pub captcha_token: Option<String>,

    pub captcha_code: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ForgotPasswordOptionsResponse {
    pub user_id: String,
    pub username: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub has_security_question: bool,
    pub security_question: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ResetPasswordRequest {
    pub user_id: String,
    pub token: String,
    pub new_password: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct AdminCreateUserRequest {
    pub username: String,
    pub email: Option<String>,
    pub password: String,
    pub full_name: String,
    pub nickname: Option<String>,
    pub bio: Option<String>,
    pub phone: Option<String>,
    pub other_phones: Option<Vec<String>>,
    pub security_question: Option<String>,
    pub security_answer: Option<String>,
    pub role_id: i16,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct AdminUpdateUserRequest {
    pub full_name: Option<String>,
    pub nickname: Option<String>,
    pub bio: Option<String>,
    pub phone: Option<String>,
    pub other_phones: Option<Vec<String>>,
    pub email: Option<String>,
    pub status: Option<String>,
    pub role_id: Option<i16>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema, IntoParams)]
pub struct AdminUserListQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub include_deleted: Option<bool>,
    pub keyword: Option<String>,
    pub status: Option<String>,
    pub role_id: Option<i16>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ResetPasswordBySecurityRequest {
    pub username_or_email_or_phone_or_uid: String,
    pub security_question: String,
    pub security_answer: String,
    pub new_password: String,
    pub captcha_token: Option<String>,
    pub captcha_code: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct VerifySecurityQuestionRequest {
    pub username_or_email_or_phone_or_uid: String,
    pub security_question: String,
    pub security_answer: String,
    pub captcha_token: Option<String>,
    pub captcha_code: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UpdateSecurityQuestionRequest {
    pub security_question: String,
    pub security_answer: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct VerifySecurityQuestionResponse {
    pub success: bool,
    pub message: String,
    pub user_id: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct AdminUpdateSecurityInfoRequest {
    pub security_question: Option<String>,
    pub security_answer: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct AdminResetPasswordRequest {
    pub new_password: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct SendVerificationCodeRequest {
    pub user_id: Option<String>,
    pub target: Option<String>,
    pub target_type: String,
    pub scene: Option<String>,
    pub captcha_token: Option<String>,
    pub captcha_code: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct VerifyCaptchaCodeRequest {
    pub token: String,
    pub code: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct SendCaptchaCodeResponse {
    pub token: String,
    pub target: String,
    pub target_type: String,
    pub message: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CaptchaPolicyRequest {
    pub scene: String,
    pub risk_target: Option<String>,
    pub risk_target_type: Option<String>,
    pub risk_user_id: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CaptchaPolicyResponse {
    pub require_captcha: bool,
    pub deny_request: bool,
    pub risk_level: RiskLevel,
    pub difficulty: CaptchaDifficulty,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct VerifyCaptchaCodeResponse {
    pub success: bool,
    pub message: String,
    pub user_id: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct AddBlacklistRequest {
    pub guard_type: Option<String>,
    pub blacklist_type: String,
    pub value: String,
    pub reason: Option<String>,
    pub expires_at: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RemoveBlacklistRequest {
    pub guard_type: Option<String>,
    pub blacklist_type: String,
    pub value: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema, IntoParams)]
pub struct BlacklistQuery {
    pub guard_type: Option<String>,
    pub blacklist_type: Option<String>,
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct BlacklistItemResponse {
    pub id: i32,
    pub guard_type: String,
    pub blacklist_type: String,
    pub value: String,
    pub created_by: String,
    pub created_at: String,
    pub reason: Option<String>,
    pub expires_at: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct BlacklistResponse {
    pub items: Vec<BlacklistItemResponse>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}


#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UserSession {
    pub id: String,
    pub user_id: String,
    pub client_id: String,
    pub device_name: Option<String>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub is_current: bool,
    pub created_at: String,
    pub last_accessed_at: String,
    pub expires_at: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CreateSessionRequest {
    pub client_id: String,
    pub device_name: Option<String>,
    pub user_agent: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct LogoutSessionRequest {
    pub session_id: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct BatchLogoutSessionsRequest {
    pub session_ids: Vec<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct SessionListResponse {
    pub sessions: Vec<UserSession>,
    pub total: u64,
    pub max_devices: u64,
    pub can_add_more: bool,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct SessionStats {
    pub total_sessions: u64,
    pub max_devices: u64,
    pub current_device_count: u64,
    pub can_add_more: bool,
    pub oldest_session: Option<String>,
    pub newest_session: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct PermissionCatalogItem {
    pub perm_key: String,
    pub module_key: String,
    pub desc_zh: String,
    pub desc_en: String,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RolePermissionView {
    pub role_id: i16,
    pub role_key: String,
    pub name: String,
    pub description: Option<String>,
    pub is_system: bool,
    pub default_storage_quota: i64,
    pub permission_keys: Vec<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UpdateRolePermissionsRequest {
    pub permission_keys: Vec<String>,
    pub default_storage_quota: Option<i64>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UserEntitlementsResponse {
    pub user_id: String,
    pub role_id: i16,
    pub effective_permissions: Vec<String>,
    pub allow_overrides: Vec<String>,
    pub deny_overrides: Vec<String>,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UserPermissionOverrideItem {
    pub perm_key: String,
    pub effect: i16,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UpdateUserPermissionsRequest {
    pub overrides: Vec<UserPermissionOverrideItem>,
}
