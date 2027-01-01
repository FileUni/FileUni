use crate::models::*;
use crate::password_policy;
use sea_orm::sea_query::Expr;
use sea_orm::{ActiveModelTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use yh_console_log::yhlog;
use yh_database::DbResult;
pub struct UserUpdateService;
impl UserUpdateService {

    pub async fn update_user(
        db: &DatabaseConnection,
        id: i64,
        request: UpdateUserRequest,
    ) -> DbResult<Option<Model>> {
        yhlog("info", &format!("Updating user record, ID: {}", id));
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
            let mut active_user: ActiveModel = existing_user.into();
            if let Some(full_name) = request.full_name {
                active_user.full_name = Set(full_name);
            }
            if let Some(nickname) = request.nickname {
                active_user.nickname = Set(Some(nickname));
            }
            if let Some(bio) = request.bio {
                active_user.bio = Set(Some(bio));
            }
            match phone_patch {
                None => {}
                Some(None) => {
                    active_user.phone = Set(None);
                    active_user.phone_verified = Set(false);
                    active_user.phone_verified_at = Set(None);
                }
                Some(Some(normalized_phone)) => {
                    active_user.phone = Set(Some(normalized_phone));
                    active_user.phone_verified = Set(true);
                    active_user.phone_verified_at = Set(Some(chrono::Utc::now().into()));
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
                    active_user.email = Set(Some(normalized_email));
                    active_user.email_verified = Set(true);
                    active_user.email_verified_at = Set(Some(chrono::Utc::now().into()));
                }
            }
            if let Some(status) = request.status {
                active_user.status = Set(status);
            }

            active_user.updated_at = Set(chrono::Utc::now().into());
            let updated_user = active_user.update(db).await?;
            yhlog("info", "User record updated successfully");
            Ok(Some(updated_user))
        } else {
            yhlog("warn", "Target user not found, update operation aborted");
            Ok(None)
        }
    }
    pub async fn update_username(
        db: &DatabaseConnection,
        id: i64,
        new_username: &str,
    ) -> DbResult<bool> {
        yhlog("info", &format!("Updating username for user ID: {}", id));
        if new_username.len() < 3 || new_username.len() > 20 {
            yhlog("warn", "Username length validation failed");
            return Ok(false);
        }
        if Entity::find()
            .filter(Expr::col(Column::Username).eq(new_username))
            .filter(Expr::col(Column::DeletedAt).is_null())
            .filter(Expr::col(Column::Id).ne(id))
            .one(db)
            .await?
            .is_some()
        {
            yhlog("warn", "Username already in use by another active account");
            return Ok(false);
        }
        if let Some(user) = Entity::find_by_id(id).one(db).await? {
            let mut active_user: ActiveModel = user.into();
            active_user.username = Set(new_username.to_string());
            active_user.updated_at = Set(chrono::Utc::now().into());
            let updated_user = active_user.update(db).await?;
            yhlog("info", "Username updated successfully");

            crate::services::BloomService::add_user_id(updated_user.id).await;
            crate::services::BloomService::add_username(new_username).await;
            Ok(true)
        } else {
            yhlog("warn", "User not found, username update failed");
            Ok(false)
        }
    }
    pub async fn invalidate_all_user_tokens(
        db: &DatabaseConnection,
        user_id: &str,
    ) -> DbResult<()> {
        yhlog(
            "info",
            &format!("Invalidating all tokens for user ID: {}", user_id),
        );

        let reason = Some("Username changed, security measure - please log in again".to_string());
        let expires_at = Some((chrono::Utc::now() + chrono::Duration::days(30)).into());
        if let Ok(parsed_id) = crate::utils::parse_user_id(user_id) {

            crate::services::BlacklistService::add_to_blacklist(
                db,
                "blacklist",
                "user_id",
                user_id,
                parsed_id,
                reason.as_deref(),
                expires_at,
            )
            .await?;
            yhlog(
                "info",
                &format!("Successfully invalidated all tokens for user: {}", user_id),
            );
            Ok(())
        } else {
            yhlog("warn", &format!("Invalid user ID format: {}", user_id));
            Err(sea_orm::DbErr::Custom("Invalid user ID format".to_string()))
        }
    }
    pub async fn change_password(
        db: &DatabaseConnection,
        id: i64,
        request: ChangePasswordRequest,
    ) -> DbResult<bool> {
        yhlog(
            "info",
            &format!("Attempting to change password for user ID: {}", id),
        );
        let user = Entity::find_by_id(id).one(db).await?;
        let Some(existing_user) = user else {
            yhlog("warn", "Target user not found, password change failed");
            return Ok(false);
        };
        if !password_policy::verify_frontend_password_digest(
            &request.old_password,
            existing_user.password_type,
            &existing_user.password_hash,
        )
        .await
        .map_err(|e| sea_orm::DbErr::Custom(format!("Password verification failed: {}", e)))?
        .valid
        {
            yhlog("warn", "Authentication failed: incorrect old password");
            return Ok(false);
        }
        if request.new_password.len() < 6 {
            yhlog("warn", "Password validation failed: too short");
            return Err(sea_orm::DbErr::Custom(
                "New password must be at least 6 characters long".to_string(),
            ));
        }
        let new_password_record = password_policy::hash_frontend_password_digest(&request.new_password)
            .await
            .map_err(|e| {
                sea_orm::DbErr::Custom(format!("New password encryption failed: {}", e))
            })?;
        use sea_orm::TransactionTrait;
        db.transaction::<_, bool, sea_orm::DbErr>(move |txn| {
            Box::pin(async move {
                let mut active_user: ActiveModel = existing_user.into();
                active_user.password_hash = Set(new_password_record.password_hash);
                active_user.password_type = Set(new_password_record.password_type.storage_value());
                active_user.updated_at = Set(chrono::Utc::now().into());
                active_user.update(txn).await?;
                yhlog(
                    "info",
                    "Password updated successfully in secure transaction",
                );
                Ok(true)
            })
        })
        .await
        .map_err(|e| match e {
            sea_orm::TransactionError::Connection(e) => e,
            sea_orm::TransactionError::Transaction(e) => e,
        })
    }
    pub async fn update_profile(
        db: &DatabaseConnection,
        id: i64,
        request: UpdateProfileRequest,
    ) -> DbResult<Option<Model>> {
        yhlog("info", &format!("Updating user profile, ID: {}", id));
        if let Some(existing_user) = Entity::find_by_id(id).one(db).await? {
            if let Some(phone) = &request.phone {
                match existing_user.phone.as_deref() {
                    Some(old_phone) if phone == old_phone => {}
                    Some(_) | None => {
                        return Err(sea_orm::DbErr::Custom("Phone number cannot be modified directly, please use the bind phone feature".to_string()));
                    }
                }
            }
            if let Some(email) = &request.email {
                match existing_user.email.as_deref() {
                    Some(old_email) if email == old_email => {}
                    Some(_) | None => {
                        return Err(sea_orm::DbErr::Custom(
                            "Email cannot be modified directly, please use the bind email feature"
                                .to_string(),
                        ));
                    }
                }
            }
            let mut active_user: ActiveModel = existing_user.into();
            use crate::utils::sanitize_html;
            if let Some(full_name) = request.full_name {
                active_user.full_name = Set(sanitize_html(&full_name));
            }
            if let Some(nickname) = request.nickname {
                active_user.nickname = Set(Some(sanitize_html(&nickname)));
            } else {
                active_user.nickname = Set(None);
            }
            if let Some(bio) = request.bio {
                active_user.bio = Set(Some(sanitize_html(&bio)));
            } else {
                active_user.bio = Set(None);
            }


            if let Some(phones) = request.other_phones {
                let normalized_other_phones = crate::utils::normalize_phone_list_strict(&phones)
                    .map_err(sea_orm::DbErr::Custom)?;
                match serde_json::to_string(&normalized_other_phones) {
                    Ok(json) => active_user.other_phones = Set(Some(json)),
                    Err(_) => {
                        return Err(sea_orm::DbErr::Custom(
                            "Failed to serialize phone list".to_string(),
                        ));
                    }
                }
            } else {
                active_user.other_phones = Set(None);
            }
            active_user.updated_at = Set(chrono::Utc::now().into());

            let updated_user = active_user.update(db).await?;
            yhlog("info", "User profile updated successfully");
            Ok(Some(updated_user))
        } else {
            yhlog("warn", "Target user not found, profile update aborted");
            Ok(None)
        }
    }
}
