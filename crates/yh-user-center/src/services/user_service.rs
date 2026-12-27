use crate::models::JwtTokens;
use crate::services::authz::{AuthzService, EntitlementsData};
use crate::services::blacklist::BlacklistService;
use crate::services::database::DatabaseService;
use crate::services::session;
use crate::services::session::SessionService;
use crate::services::user_admin::UserAdminService;
use crate::services::user_basic::UserBasicService;
use crate::services::user_delete::UserDeleteService;
use crate::services::user_security::UserSecurityService;
use crate::services::user_update::UserUpdateService;
use crate::services::user_verification::UserVerificationService;
use std::sync::Arc;

pub struct UserService;

impl UserService {
    pub async fn create_users_table(db: &sea_orm::DatabaseConnection) -> yh_database::DbResult<()> {
        DatabaseService::create_users_table(db).await
    }
    pub async fn create_blacklist_table(
        db: &sea_orm::DatabaseConnection,
    ) -> yh_database::DbResult<()> {
        DatabaseService::create_blacklist_table(db).await
    }
    pub async fn create_authz_tables(
        db: &sea_orm::DatabaseConnection,
    ) -> yh_database::DbResult<()> {
        AuthzService::create_authz_tables(db).await
    }
    pub async fn sync_missing_roles_from_users(
        db: &sea_orm::DatabaseConnection,
    ) -> yh_database::DbResult<()> {
        AuthzService::sync_missing_roles_from_users(db).await
    }
    pub async fn ensure_role_exists_for_user(
        db: &sea_orm::DatabaseConnection,
        role_id: i16,
    ) -> yh_database::DbResult<()> {
        AuthzService::ensure_user_role_exists(db, role_id).await
    }
    pub async fn has_permission(
        db: &sea_orm::DatabaseConnection,
        user_id: &str,
        role_id: i16,
        permission_key: &str,
    ) -> yh_database::DbResult<bool> {
        AuthzService::has_permission(db, user_id, role_id, permission_key).await
    }
    pub async fn resolve_entitlements(
        db: &sea_orm::DatabaseConnection,
        user_id: &str,
        role_id: i16,
    ) -> yh_database::DbResult<EntitlementsData> {
        AuthzService::resolve_entitlements(db, user_id, role_id).await
    }
    pub async fn list_roles_with_permissions(
        db: &sea_orm::DatabaseConnection,
    ) -> yh_database::DbResult<Vec<crate::models::RolePermissionView>> {
        AuthzService::list_roles_with_permissions(db).await
    }
    pub async fn list_permissions(
        db: &sea_orm::DatabaseConnection,
    ) -> yh_database::DbResult<Vec<crate::models::PermissionModel>> {
        AuthzService::list_permissions(db).await
    }
    pub async fn update_role_permissions(
        db: &sea_orm::DatabaseConnection,
        role_id: i16,
        request: &crate::models::UpdateRolePermissionsRequest,
    ) -> yh_database::DbResult<()> {
        AuthzService::update_role_permissions(db, role_id, request).await
    }
    pub async fn get_role_default_storage_quota(
        db: &sea_orm::DatabaseConnection,
        role_id: i16,
    ) -> yh_database::DbResult<Option<i64>> {
        AuthzService::get_default_storage_quota_by_role(db, role_id).await
    }
    pub async fn list_user_permission_overrides(
        db: &sea_orm::DatabaseConnection,
        user_id: &str,
    ) -> yh_database::DbResult<Vec<crate::models::UserPermissionModel>> {
        AuthzService::list_user_permission_overrides(db, user_id).await
    }
    pub async fn replace_user_permission_overrides(
        db: &sea_orm::DatabaseConnection,
        user_id: &str,
        overrides: &[(String, i16)],
        assigned_by: Option<&str>,
    ) -> yh_database::DbResult<()> {
        AuthzService::replace_user_permission_overrides(db, user_id, overrides, assigned_by).await
    }

    pub async fn create_user(
        db: &sea_orm::DatabaseConnection,
        request: crate::models::CreateUserRequest,
        role_id: Option<i16>,
    ) -> yh_database::DbResult<crate::models::Model> {
        UserBasicService::create_user(db, request, role_id).await
    }
    pub async fn register_user(
        db: &sea_orm::DatabaseConnection,
        request: crate::models::RegisterUserRequest,
    ) -> yh_database::DbResult<crate::models::Model> {
        UserBasicService::register_user(db, request).await
    }
    pub async fn get_user_by_id(
        db: &sea_orm::DatabaseConnection,
        id: i64,
    ) -> yh_database::DbResult<Option<crate::models::Model>> {
        UserBasicService::get_user_by_id(db, id).await
    }
    pub async fn get_user_by_username(
        db: &sea_orm::DatabaseConnection,
        username: &str,
    ) -> yh_database::DbResult<Option<crate::models::Model>> {
        UserBasicService::get_user_by_username(db, username).await
    }
    pub async fn get_user_by_id_or_username(
        db: &sea_orm::DatabaseConnection,
        identifier: &str,
    ) -> yh_database::DbResult<Option<crate::models::Model>> {
        UserBasicService::get_user_by_id_or_username(db, identifier).await
    }
    pub async fn get_user_by_email(
        db: &sea_orm::DatabaseConnection,
        email: &str,
    ) -> yh_database::DbResult<Option<crate::models::Model>> {
        UserBasicService::get_user_by_email(db, email).await
    }
    pub async fn get_user_by_phone(
        db: &sea_orm::DatabaseConnection,
        phone: &str,
    ) -> yh_database::DbResult<Option<crate::models::Model>> {
        UserBasicService::get_user_by_phone(db, phone).await
    }
    pub async fn get_users_by_identifiers(
        db: &sea_orm::DatabaseConnection,
        identifiers: Vec<&str>,
    ) -> yh_database::DbResult<Vec<Option<crate::models::Model>>> {
        UserBasicService::get_users_by_identifiers(db, identifiers).await
    }
    pub async fn login(
        db: &sea_orm::DatabaseConnection,
        request: crate::models::LoginRequest,
        client_id: Option<&str>,
        ip_address: Option<&str>,
        user_agent: Option<&str>,
    ) -> yh_database::DbResult<Option<(crate::models::Model, JwtTokens)>> {
        UserBasicService::login(db, request, client_id, ip_address, user_agent).await
    }
    pub async fn check_username_exists(
        db: &sea_orm::DatabaseConnection,
        username: &str,
    ) -> yh_database::DbResult<bool> {
        UserBasicService::check_username_exists(db, username).await
    }
    pub async fn check_email_exists(
        db: &sea_orm::DatabaseConnection,
        email: &str,
    ) -> yh_database::DbResult<bool> {
        UserBasicService::check_email_exists(db, email).await
    }
    pub async fn check_phone_exists(
        db: &sea_orm::DatabaseConnection,
        phone: &str,
    ) -> yh_database::DbResult<bool> {
        UserBasicService::check_phone_exists(db, phone).await
    }
    pub async fn check_multiple_identifiers_exist(
        db: &sea_orm::DatabaseConnection,
        identifiers: Vec<&str>,
    ) -> yh_database::DbResult<Vec<bool>> {
        UserBasicService::check_multiple_identifiers_exist(db, identifiers).await
    }
    pub async fn find_user_for_password_reset(
        db: &sea_orm::DatabaseConnection,
        username_or_email_or_phone_or_uid: &str,
    ) -> yh_database::DbResult<Option<crate::models::Model>> {
        UserBasicService::find_user_for_password_reset(db, username_or_email_or_phone_or_uid).await
    }
    pub fn is_admin(role_id: i16) -> bool {
        UserBasicService::is_admin(role_id)
    }
    pub fn is_super_admin(role_id: i16) -> bool {
        UserBasicService::is_super_admin(role_id)
    }

    pub async fn update_user(
        db: &sea_orm::DatabaseConnection,
        id: i64,
        request: crate::models::UpdateUserRequest,
    ) -> yh_database::DbResult<Option<crate::models::Model>> {
        UserUpdateService::update_user(db, id, request).await
    }
    pub async fn update_username(
        db: &sea_orm::DatabaseConnection,
        id: i64,
        new_username: &str,
    ) -> yh_database::DbResult<bool> {
        UserUpdateService::update_username(db, id, new_username).await
    }
    pub async fn invalidate_all_user_tokens(
        db: &sea_orm::DatabaseConnection,
        user_id: &str,
    ) -> yh_database::DbResult<()> {
        UserUpdateService::invalidate_all_user_tokens(db, user_id).await
    }
    pub async fn change_password(
        db: &sea_orm::DatabaseConnection,
        id: i64,
        request: crate::models::ChangePasswordRequest,
    ) -> yh_database::DbResult<bool> {
        UserUpdateService::change_password(db, id, request).await
    }
    pub async fn update_profile(
        db: &sea_orm::DatabaseConnection,
        id: i64,
        request: crate::models::UpdateProfileRequest,
    ) -> yh_database::DbResult<Option<crate::models::Model>> {
        UserUpdateService::update_profile(db, id, request).await
    }

    pub async fn soft_delete_user(
        db: &sea_orm::DatabaseConnection,
        id: i64,
        operator_username: Option<&str>,
    ) -> yh_database::DbResult<bool> {
        UserDeleteService::soft_delete_user(db, id, operator_username).await
    }
    pub async fn delete_account(
        db: &sea_orm::DatabaseConnection,
        id: i64,
        password: &str,
    ) -> yh_database::DbResult<bool> {
        UserDeleteService::delete_account(db, id, password).await
    }

    pub async fn admin_create_user(
        db: &sea_orm::DatabaseConnection,
        request: crate::models::CreateUserRequest,
        role_id: i16,
        operator_username: Option<&str>,
    ) -> yh_database::DbResult<crate::models::Model> {
        UserAdminService::admin_create_user(db, request, role_id, operator_username).await
    }
    pub async fn admin_update_user(
        db: &sea_orm::DatabaseConnection,
        id: i64,
        request: crate::models::UpdateUserRequest,
        operator_username: Option<&str>,
    ) -> yh_database::DbResult<Option<crate::models::Model>> {
        UserAdminService::admin_update_user(db, id, request, operator_username).await
    }
    pub async fn admin_get_users_list(
        db: &sea_orm::DatabaseConnection,
        page: u64,
        page_size: u64,
        include_deleted: bool,
        keyword: Option<&str>,
        status: Option<&str>,
        role_id: Option<i16>,
    ) -> yh_database::DbResult<(Vec<crate::models::Model>, u64)> {
        UserAdminService::admin_get_users_list(
            db,
            page,
            page_size,
            include_deleted,
            keyword,
            status,
            role_id,
        )
        .await
    }
    pub async fn admin_restore_user(
        db: &sea_orm::DatabaseConnection,
        id: i64,
        operator_username: Option<&str>,
    ) -> yh_database::DbResult<bool> {
        UserAdminService::admin_restore_user(db, id, operator_username).await
    }
    pub async fn admin_reset_password(
        db: &sea_orm::DatabaseConnection,
        id: i64,
        new_password: &str,
        operator_id: Option<i64>,
        operator_username: Option<&str>,
    ) -> yh_database::DbResult<bool> {
        UserAdminService::admin_reset_password(db, id, new_password, operator_id, operator_username)
            .await
    }
    pub async fn admin_update_user_role(
        db: &sea_orm::DatabaseConnection,
        id: i64,
        new_role_id: i16,
        operator_username: Option<&str>,
    ) -> yh_database::DbResult<bool> {
        UserAdminService::admin_update_user_role(db, id, new_role_id, operator_username).await
    }
    pub async fn admin_update_security_info(
        db: &sea_orm::DatabaseConnection,
        id: i64,
        question: Option<String>,
        answer: Option<String>,
        operator_username: Option<&str>,
    ) -> yh_database::DbResult<bool> {
        UserAdminService::admin_update_security_info(db, id, question, answer, operator_username)
            .await
    }

    pub async fn update_security_question(
        db: &sea_orm::DatabaseConnection,
        id: i64,
        question: &str,
        answer: &str,
    ) -> yh_database::DbResult<bool> {
        UserSecurityService::update_security_question(db, id, question, answer).await
    }
    pub async fn verify_user_by_security_question(
        db: &sea_orm::DatabaseConnection,
        username_or_email: &str,
        question: &str,
        answer: &str,
    ) -> yh_database::DbResult<Option<crate::models::Model>> {
        UserSecurityService::verify_user_by_security_question(
            db,
            username_or_email,
            question,
            answer,
        )
        .await
    }
    pub async fn reset_password_by_security(
        db: &sea_orm::DatabaseConnection,
        username_or_email: &str,
        question: &str,
        answer: &str,
        new_password: &str,
    ) -> yh_database::DbResult<bool> {
        UserSecurityService::reset_password_by_security(
            db,
            username_or_email,
            question,
            answer,
            new_password,
        )
        .await
    }
    pub async fn reset_password(
        db: &sea_orm::DatabaseConnection,
        user_id: i64,
        new_password: &str,
    ) -> yh_database::DbResult<bool> {
        UserSecurityService::reset_password(db, user_id, new_password).await
    }

    pub async fn verify_email(
        db: &sea_orm::DatabaseConnection,
        user_id: i64,
        email: &str,
    ) -> yh_database::DbResult<bool> {
        UserVerificationService::verify_email(db, user_id, email).await
    }
    pub async fn verify_phone(
        db: &sea_orm::DatabaseConnection,
        user_id: i64,
        phone: &str,
    ) -> yh_database::DbResult<bool> {
        UserVerificationService::verify_phone(db, user_id, phone).await
    }

    pub async fn get_user_sessions(
        db: &sea_orm::DatabaseConnection,
        user_id: &str,
        current_session_id: Option<&str>,
    ) -> yh_database::DbResult<(Vec<crate::models::UserSession>, u64, u64, bool)> {
        SessionService::get_user_sessions(db, user_id, current_session_id).await
    }
    pub async fn create_session(
        db: &sea_orm::DatabaseConnection,
        user_id: &str,
        session_id: &str,
        client_id: &str,
        ip_address: Option<&str>,
        user_agent: Option<&str>,
    ) -> yh_database::DbResult<bool> {
        let (max_devices, session_ttl) =
            if let Some(manager) = crate::config::get_user_center_config_manager() {
                let config_arc = manager.get_config_arc();
                let config_read = config_arc.read().await;
                let uc = &config_read.user_center;
                (uc.get_max_devices(), uc.get_refresh_token_expires_in())
            } else {
                (5, 2592000)
            };
        let metadata = session::SessionMetadata {
            client_id,
            ip_address,
            user_agent,
        };
        SessionService::create_session(db, user_id, session_id, metadata, max_devices, session_ttl)
            .await
    }
    pub async fn delete_session(
        db: &sea_orm::DatabaseConnection,
        user_id: &str,
        session_id: &str,
    ) -> yh_database::DbResult<bool> {
        SessionService::delete_session(db, user_id, session_id).await
    }
    pub async fn cleanup_expired_sessions(_user_id: &str) -> yh_database::DbResult<u64> {
        SessionService::cleanup_expired_sessions(_user_id).await
    }
    pub async fn batch_delete_sessions(
        db: &sea_orm::DatabaseConnection,
        user_id: &str,
        session_ids: &[String],
    ) -> yh_database::DbResult<u64> {
        SessionService::batch_delete_sessions(db, user_id, session_ids).await
    }

    pub async fn add_to_blacklist(
        db: &sea_orm::DatabaseConnection,
        guard_type: &str,
        blacklist_type: &str,
        value: &str,
        created_by: i64,
        reason: Option<&str>,
        expires_at: Option<chrono::DateTime<chrono::FixedOffset>>,
    ) -> yh_database::DbResult<bool> {
        BlacklistService::add_to_blacklist(
            db,
            guard_type,
            blacklist_type,
            value,
            created_by,
            reason,
            expires_at,
        )
        .await
    }
    pub async fn remove_from_blacklist(
        db: &sea_orm::DatabaseConnection,
        guard_type: &str,
        blacklist_type: &str,
        value: &str,
    ) -> yh_database::DbResult<bool> {
        BlacklistService::remove_from_blacklist(db, guard_type, blacklist_type, value).await
    }
    pub async fn get_blacklist(
        db: &sea_orm::DatabaseConnection,
        guard_type: Option<&str>,
        blacklist_type: Option<&str>,
        page: u64,
        page_size: u64,
    ) -> yh_database::DbResult<(Vec<crate::models::BlacklistItem>, u64)> {
        BlacklistService::get_blacklist(db, guard_type, blacklist_type, page, page_size).await
    }
    pub async fn check_blacklist(
        db: &sea_orm::DatabaseConnection,
        blacklist_type: &str,
        value: &str,
    ) -> yh_database::DbResult<bool> {
        BlacklistService::check_blacklist(db, blacklist_type, value).await
    }
    pub async fn check_ip_blacklist(
        db: &sea_orm::DatabaseConnection,
        ip: &str,
    ) -> yh_database::DbResult<bool> {
        BlacklistService::check_blacklist(db, "ip", ip).await
    }
}
