use crate::models::*;
use crate::password_policy;
use crate::services::BlacklistService;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder,
    Set, TransactionTrait,
};
use yh_console_log::yhlog;
use yh_database::DbResult;
pub struct UserAdminService;
impl UserAdminService {

    pub async fn admin_create_user(
        db: &DatabaseConnection,
        request: CreateUserRequest,
        role_id: i16,
        operator_username: Option<&str>,
    ) -> DbResult<Model> {
        super::authz::AuthzService::ensure_user_role_exists(db, role_id).await?;
        let user =
            super::user_basic::UserBasicService::create_user(db, request, Some(role_id)).await?;
        let operator = operator_username.unwrap_or("unknown");
        yhlog(
            "audit",
            &format!(
                "ADMIN_CREATE_USER | target_user_id: {} | target_username: {} | operator: {} | role_id: {}",
                user.id, user.username, operator, role_id
            ),
        );
        Ok(user)
    }
    pub async fn admin_update_user(
        db: &DatabaseConnection,
        id: i64,
        request: UpdateUserRequest,
        operator_username: Option<&str>,
    ) -> DbResult<Option<Model>> {
        yhlog(
            "info",
            &format!("Admin user update initiated for user ID: {}", id),
        );
        if let Some(existing_user) = Entity::find_by_id(id).one(db).await? {


            let phone_patch: Option<Option<String>> = match request.phone.as_deref() {
                None => None,
                Some(raw) => {
                    let trimmed = raw.trim();
                    if trimmed.is_empty() {
                        Some(None)
                    } else {
                        Some(Some(
                            crate::utils::normalize_phone_strict(trimmed)
                                .map_err(sea_orm::DbErr::Custom)?,
                        ))
                    }
                }
            };
            if let Some(Some(phone)) = phone_patch.as_ref() {
                let is_different = match existing_user.phone.as_deref() {
                    Some(orig) => phone != orig,
                    None => true,
                };
                if is_different
                    && let Some(_existing_user) = Entity::find()
                        .filter(Expr::col(Column::Phone).eq(phone))
                        .filter(Expr::col(Column::DeletedAt).is_null())
                        .filter(Expr::col(Column::Id).ne(id))
                        .one(db)
                        .await?
                {
                    return Err(sea_orm::DbErr::Custom(
                        "Phone number is already used by another user".to_string(),
                    ));
                }
            }

            let email_patch: Option<Option<String>> = match request.email.as_deref() {
                None => None,
                Some(raw) => {
                    let trimmed = raw.trim();
                    if trimmed.is_empty() {
                        Some(None)
                    } else {
                        Some(Some(crate::utils::normalize_email(trimmed)))
                    }
                }
            };
            if let Some(Some(email)) = email_patch.as_ref() {
                let is_different = match existing_user.email.as_deref() {
                    Some(orig) => email != orig,
                    None => true,
                };
                if is_different
                    && let Some(_existing_user) = Entity::find()
                        .filter(Expr::col(Column::Email).eq(email))
                        .filter(Expr::col(Column::DeletedAt).is_null())
                        .filter(Expr::col(Column::Id).ne(id))
                        .one(db)
                        .await?
                {
                    return Err(sea_orm::DbErr::Custom(
                        "Email is already used by another user".to_string(),
                    ));
                }
            }
            use crate::utils::sanitize_html;
            let mut active_user: ActiveModel = existing_user.into();
            if let Some(full_name) = request.full_name {
                active_user.full_name = Set(sanitize_html(&full_name));
            }
            if let Some(nickname) = request.nickname {
                active_user.nickname = Set(Some(sanitize_html(&nickname)));
            }
            if let Some(bio) = request.bio {
                active_user.bio = Set(Some(sanitize_html(&bio)));
            }
            match phone_patch {
                None => {}
                Some(None) => {
                    active_user.phone = Set(None);
                    active_user.phone_verified = Set(false);
                    active_user.phone_verified_at = Set(None);
                }
                Some(Some(normalized_phone)) => {

                    crate::services::BloomService::add_user_id(id).await;
                    crate::services::BloomService::add_phone(&normalized_phone).await;
                    active_user.phone = Set(Some(normalized_phone));
                    active_user.phone_verified = Set(true);
                    active_user.phone_verified_at = Set(Some(chrono::Utc::now().into()));
                }
            }
            if let Some(phones) = &request.other_phones {
                let normalized_other_phones = crate::utils::normalize_phone_list_strict(phones)
                    .map_err(sea_orm::DbErr::Custom)?;
                match serde_json::to_string(&normalized_other_phones) {
                    Ok(json) => active_user.other_phones = Set(Some(json)),
                    Err(_) => {
                        return Err(sea_orm::DbErr::Custom(
                            "Failed to serialize phone list".to_string(),
                        ));
                    }
                }
            }
            match email_patch {
                None => {}
                Some(None) => {
                    active_user.email = Set(None);
                    active_user.email_verified = Set(false);
                    active_user.email_verified_at = Set(None);
                }
                Some(Some(normalized_email)) => {

                    crate::services::BloomService::add_user_id(id).await;
                    crate::services::BloomService::add_email(&normalized_email).await;
                    active_user.email = Set(Some(normalized_email));
                    active_user.email_verified = Set(true);
                    active_user.email_verified_at = Set(Some(chrono::Utc::now().into()));
                }
            }
            if let Some(role_id) = request.role_id {
                active_user.role_id = Set(role_id);
            }
            if let Some(status) = request.status {
                active_user.status = Set(status);
            }
            active_user.updated_at = Set(chrono::Utc::now().into());
            let updated_user = active_user.update(db).await?;
            let operator = operator_username.unwrap_or("unknown");
            yhlog(
                "audit",
                &format!(
                    "ADMIN_UPDATE_USER | target_user_id: {} | operator: {}",
                    id, operator
                ),
            );
            yhlog("info", "Admin user update successful");
            Ok(Some(updated_user))
        } else {
            yhlog("warn", "Target user not found for admin update");
            Ok(None)
        }
    }
    pub async fn admin_get_users_list(
        db: &DatabaseConnection,
        page: u64,
        page_size: u64,
        include_deleted: bool,
        keyword: Option<&str>,
        status: Option<&str>,
        role_id: Option<i16>,
    ) -> DbResult<(Vec<Model>, u64)> {

        yhlog("info", "Admin fetching user list with filters");
        let mut query = Entity::find().order_by_asc(Column::Id);
        if !include_deleted {
            query = query.filter(Expr::col(Column::DeletedAt).is_null());
        }
        if let Some(kw) = keyword
            && !kw.is_empty()
        {
            let cond = sea_orm::Condition::any()
                .add(Expr::col(Column::Username).like(format!("%{}%", kw)))
                .add(Expr::col(Column::Email).like(format!("%{}%", kw)));
            query = query.filter(cond);
        }
        if let Some(s) = status
            && !s.is_empty()
        {
            query = query.filter(Expr::col(Column::Status).eq(s));
        }
        if let Some(rid) = role_id {
            query = query.filter(Expr::col(Column::RoleId).eq(rid));
        }
        let paginator = query.paginate(db, page_size);
        let total = paginator.num_items().await?;
        let users = paginator.fetch_page(page.saturating_sub(1)).await?;
        Ok((users, total))
    }
    pub async fn admin_restore_user(
        db: &DatabaseConnection,
        id: i64,
        operator_username: Option<&str>,
    ) -> DbResult<bool> {
        let op_user = operator_username.map(|s| s.to_string());
        db.transaction::<_, bool, sea_orm::DbErr>(move |txn| {
            Box::pin(async move {
                if let Some(user) = Entity::find_by_id(id).one(txn).await? {
                    if user.deleted_at.is_none() {
                        yhlog(
                            "warn",
                            "Restore attempt skipped: user account is currently active",
                        );
                        return Ok(false);
                    }
                    let mut active_user: ActiveModel = user.into();
                    active_user.deleted_at = Set(None);
                    active_user.updated_at = Set(chrono::Utc::now().into());
                    active_user.update(txn).await?;
                    let user_id_str = id.to_string();
                    let _ = BlacklistService::remove_from_blacklist(
                        txn,
                        "blacklist",
                        "user_id",
                        &user_id_str,
                    )
                    .await?;
                    let operator = op_user.as_deref().unwrap_or("unknown");
                    yhlog(
                        "audit",
                        &format!(
                            "ADMIN_RESTORE_USER | target_user_id: {} | operator: {}",
                            id, operator
                        ),
                    );
                    Ok(true)
                } else {
                    yhlog("warn", "Restore failed: target user ID not found");
                    Ok(false)
                }
            })
        })
        .await
        .map_err(|e| match e {
            sea_orm::TransactionError::Connection(e) => e,
            sea_orm::TransactionError::Transaction(e) => e,
        })
    }
    pub async fn admin_reset_password(
        db: &DatabaseConnection,
        id: i64,
        new_password: &str,
        operator_id: Option<i64>,
        operator_username: Option<&str>,
    ) -> DbResult<bool> {
        let operator_info = match operator_username {
            Some(v) => v.to_string(),
            None => "unknown".to_string(),
        };
        if let Some(user) = Entity::find_by_id(id).one(db).await? {
            if new_password.len() < 6 {
                yhlog(
                    "warn",
                    "Admin reset password failed: validation error (password too short)",
                );
                return Err(sea_orm::DbErr::Custom(
                    "New password must be at least 6 characters long".to_string(),
                ));
            }
            let new_password_record = password_policy::hash_frontend_password_digest(new_password)
                .await
                .map_err(|e| {
                    sea_orm::DbErr::Custom(format!("New password encryption failed: {}", e))
                })?;
            let mut active_user: ActiveModel = user.into();
            active_user.password_hash = Set(new_password_record.password_hash);
            active_user.password_type = Set(new_password_record.password_type.storage_value());
            active_user.updated_at = Set(chrono::Utc::now().into());
            active_user.update(db).await?;
            yhlog(
                "audit",
                &format!(
                    "ADMIN_PASSWORD_RESET | target_user_id: {} | operator_id: {:?} | operator_username: {} | timestamp: {}",
                    id,
                    operator_id,
                    operator_info,
                    chrono::Utc::now().to_rfc3339()
                ),
            );
            yhlog("info", "User password reset successful via admin");
            Ok(true)
        } else {
            yhlog("warn", "Password reset failed: target user not found");
            Ok(false)
        }
    }
    pub async fn admin_update_user_role(
        db: &DatabaseConnection,
        id: i64,
        new_role_id: i16,
        operator_username: Option<&str>,
    ) -> DbResult<bool> {
        yhlog("info", &format!("Admin updating role for user ID: {}", id));
        super::authz::AuthzService::ensure_user_role_exists(db, new_role_id).await?;
        if let Some(user) = Entity::find_by_id(id).one(db).await? {
            if user.deleted_at.is_some() {
                yhlog("warn", "Cannot update role: target account is soft-deleted");
                return Ok(false);
            }
            let mut active_user: ActiveModel = user.into();
            active_user.role_id = Set(new_role_id);
            active_user.updated_at = Set(chrono::Utc::now().into());
            active_user.update(db).await?;
            let operator = operator_username.unwrap_or("unknown");
            yhlog(
                "audit",
                &format!(
                    "ADMIN_UPDATE_ROLE | target_user_id: {} | new_role_id: {} | operator: {}",
                    id, new_role_id, operator
                ),
            );
            yhlog("info", "User role updated successfully via admin");
            Ok(true)
        } else {
            yhlog("warn", "Role update failed: target user not found");
            Ok(false)
        }
    }

    pub async fn admin_update_security_info(
        db: &DatabaseConnection,
        id: i64,
        question: Option<String>,
        answer: Option<String>,
        operator_username: Option<&str>,
    ) -> DbResult<bool> {
        yhlog(
            "info",
            &format!("Admin updating security info for user ID: {}", id),
        );
        if let Some(user) = Entity::find_by_id(id).one(db).await? {
            let mut active_user: ActiveModel = user.into();
            if let Some(question) = question {
                active_user.security_question = Set(Some(question));
            }
            if let Some(answer) = answer {
                let answer_record =
                    password_policy::hash_security_answer(&answer)
                        .await
                        .map_err(|e| {
                            sea_orm::DbErr::Custom(format!(
                                "Security answer encryption failed: {}",
                                e
                            ))
                        })?;
                active_user.security_answer = Set(Some(answer_record.password_hash));
                active_user.security_answer_type =
                    Set(Some(answer_record.password_type.storage_value()));
            }
            active_user.updated_at = Set(chrono::Utc::now().into());
            active_user.update(db).await?;
            let operator = operator_username.unwrap_or("unknown");
            yhlog(
                "audit",
                &format!(
                    "ADMIN_UPDATE_SECURITY | target_user_id: {} | operator: {}",
                    id, operator
                ),
            );
            yhlog("info", "User security info updated successfully via admin");
            Ok(true)
        } else {
            yhlog("warn", "Security info update failed: target user not found");
            Ok(false)
        }
    }
}
