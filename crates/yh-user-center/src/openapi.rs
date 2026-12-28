use crate::handlers::admin::AdminUpdateRoleQuery;
use crate::handlers::sessions::{
    BatchDeleteSessionsRequest, PublicSessionDeleteRequest, PublicSessionRequest,
};
use crate::models::{
    AddBlacklistRequest, AdminCreateUserRequest, AdminResetPasswordRequest, AdminResetTotpRequest,
    AdminUpdateUserRequest,
    AdminUserListQuery, BlacklistItemResponse, BlacklistQuery, BlacklistResponse,
    CaptchaPolicyRequest, CaptchaPolicyResponse, ChangePasswordRequest,
    ClientPasswordCreatedResponse, ClientPasswordItem, ClientPasswordListResponse,
    CreateClientPasswordRequest, DeleteAccountRequest,
    ForgotPasswordOptionsResponse, ForgotPasswordRequest, JwtTokens, LoginRequest, LoginResponse,
    PermissionCatalogItem, RegisterUserRequest, RemoveBlacklistRequest,
    ResetPasswordBySecurityRequest, ResetPasswordRequest, RolePermissionView,
    SendVerificationCodeRequest, TotpBackupCodesResponse, TotpBeginRequest, TotpBeginResponse,
    TotpCodeRequest, TotpConfirmRequest, TotpStatusResponse, UpdateProfileRequest,
    UpdateRolePermissionsRequest,
    UpdateSecurityQuestionRequest, UpdateUserPermissionsRequest, UpdateUsernameRequest,
    UserEntitlementsResponse, UserPermissionOverrideItem, UserResponse, UserStatus,
    VerifyCaptchaCodeRequest, VerifySecurityQuestionRequest, VerifySecurityQuestionResponse,
};
use utoipa::OpenApi;
use yh_response::Resp;
#[derive(OpenApi)]
#[openapi(
    paths(

        crate::handlers::auth::login,
        crate::handlers::auth::register,
        crate::handlers::auth::forgot_password,
        crate::handlers::auth::get_captcha,
        crate::handlers::auth::get_captcha_policy,

        crate::handlers::user::me,
        crate::handlers::user::me_entitlements,
        crate::handlers::user::update_security_question,
        crate::handlers::user::change_password,
        crate::handlers::user::change_username,
        crate::handlers::user::update_profile,
        crate::handlers::user::delete_account,

        crate::handlers::totp::totp_status,
        crate::handlers::totp::totp_begin,
        crate::handlers::totp::totp_confirm,
        crate::handlers::totp::totp_disable,
        crate::handlers::totp::totp_regenerate,
        crate::handlers::totp::admin_reset_totp,

        crate::handlers::client_passwords::list_client_passwords,
        crate::handlers::client_passwords::create_client_password,
        crate::handlers::client_passwords::revoke_client_password,

        crate::handlers::sessions::get_sessions,
        crate::handlers::sessions::delete_session,
        crate::handlers::sessions::batch_delete_sessions,
        crate::handlers::sessions::public_get_sessions,
        crate::handlers::sessions::public_delete_session,
        crate::handlers::sessions::public_delete_all_sessions,

        crate::handlers::admin::admin_list_users,
        crate::handlers::admin::admin_get_user,
        crate::handlers::admin::admin_create_user,
        crate::handlers::admin::admin_update_user,
        crate::handlers::admin::admin_delete_user,
        crate::handlers::admin::admin_restore_user,
        crate::handlers::admin::admin_update_user_role,
        crate::handlers::admin::admin_get_user_permissions,
        crate::handlers::admin::admin_update_user_permissions,
        crate::handlers::admin::admin_list_roles,
        crate::handlers::admin::admin_update_role_permissions,
        crate::handlers::admin::admin_reset_password,
        crate::handlers::admin::admin_add_blacklist,
        crate::handlers::admin::admin_remove_blacklist,
        crate::handlers::admin::admin_list_blacklist,

        crate::handlers::verification::send_verification_code,
        crate::handlers::verification::verify_phone,
        crate::handlers::verification::verify_email,
        crate::handlers::verification::verify_security_question,

        crate::handlers::reset_password::reset_password_by_security,

        crate::handlers::forgot_password::forgot_password_options,
        crate::handlers::forgot_password::verify_security_question_forgot,
        crate::handlers::forgot_password::verify_captcha_code_forgot,
        crate::handlers::forgot_password::forgot_password_reset,
    ),
    components(
        schemas(
            LoginRequest,
            LoginResponse,
            CaptchaPolicyRequest,
            CaptchaPolicyResponse,
            UserResponse,
            JwtTokens,
            UserStatus,
            RegisterUserRequest,
            ForgotPasswordRequest,
            ForgotPasswordOptionsResponse,
            ResetPasswordRequest,
            UpdateSecurityQuestionRequest,
            AdminUserListQuery,
            AdminCreateUserRequest,
            AdminUpdateUserRequest,
            AdminResetPasswordRequest,
            SendVerificationCodeRequest,
            VerifyCaptchaCodeRequest,
            VerifySecurityQuestionRequest,
            VerifySecurityQuestionResponse,
            ResetPasswordBySecurityRequest,
            ChangePasswordRequest,
            UpdateUsernameRequest,
            UpdateProfileRequest,
            DeleteAccountRequest,
            TotpStatusResponse,
            TotpBeginRequest,
            TotpBeginResponse,
            TotpConfirmRequest,
            TotpCodeRequest,
            TotpBackupCodesResponse,
            AdminResetTotpRequest,
            CreateClientPasswordRequest,
            ClientPasswordItem,
            ClientPasswordListResponse,
            ClientPasswordCreatedResponse,
            UserEntitlementsResponse,
            PermissionCatalogItem,
            RolePermissionView,
            UpdateRolePermissionsRequest,
            UpdateUserPermissionsRequest,
            UserPermissionOverrideItem,
            BatchDeleteSessionsRequest,
            crate::models::dtos::UserSession,
            crate::models::dtos::SessionListResponse,
            crate::models::dtos::SessionStats,
            crate::models::dtos::CreateSessionRequest,
            crate::models::dtos::LogoutSessionRequest,
            crate::models::dtos::BatchLogoutSessionsRequest,
            AdminUpdateRoleQuery,
            AddBlacklistRequest,
            RemoveBlacklistRequest,
            BlacklistQuery,
            BlacklistItemResponse,
            BlacklistResponse,
            PublicSessionRequest,
            PublicSessionDeleteRequest,
            yh_safeaccess_guard::RiskLevel,
            yh_safeaccess_guard::SubjectType,
            yh_safeaccess_guard::GuardListType,
            Resp,
        )
    ),
    tags(
        (name = "auth", description = "Authentication endpoints"),
        (name = "user", description = "User profile endpoints"),
        (name = "admin", description = "Admin endpoints"),
        (name = "verification", description = "Verification endpoints"),
    ),
    modifiers(&SecurityAddon)
)]
pub struct UserApiDoc;
impl UserApiDoc {
    pub fn openapi() -> utoipa::openapi::OpenApi {
        <Self as utoipa::OpenApi>::openapi()
    }
}
struct SecurityAddon;
impl utoipa::Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "jwt",
                utoipa::openapi::security::SecurityScheme::Http(
                    utoipa::openapi::security::HttpBuilder::new()
                        .scheme(utoipa::openapi::security::HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            );
        }
    }
}
