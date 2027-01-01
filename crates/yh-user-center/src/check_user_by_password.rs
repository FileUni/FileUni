use crate::models::{
    ActiveModel as UserActiveModel, Column as UserColumn, Entity as UserEntity, Model,
};
use crate::password_policy;
use sea_orm::ActiveModelTrait;
use sea_orm::Set;
use sea_orm::{ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter};
use serde::{Deserialize, Serialize};
use yh_password_hash::PasswordHashRecord;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckUserByPasswordRequest {
    pub identifier: String,
    pub password: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckUserByPasswordResponse {
    pub valid: bool,
    pub user: Option<Model>,
}
pub struct CheckUserByPasswordService;


async fn update_user_after_login(
    db: &DatabaseConnection,
    user: &Model,
    upgrade: Option<&PasswordHashRecord>,
) -> Result<Model, DbErr> {
    let mut active_user: UserActiveModel = user.clone().into();
    active_user.last_login_at = Set(Some(chrono::Utc::now().into()));
    if let Some(upgrade) = upgrade {
        active_user.password_hash = Set(upgrade.password_hash.clone());
        active_user.password_type = Set(upgrade.password_type.storage_value());
    }
    active_user.update(db).await
}

impl CheckUserByPasswordService {


    pub async fn check_user_by_password(
        db: &DatabaseConnection,
        identifier: &str,
        password: &str,
    ) -> Result<Option<Model>, DbErr> {
        password_policy::require_frontend_password_digest(password).map_err(DbErr::Custom)?;
        let user = Self::find_user_by_identifier(db, identifier).await?;
        let Some(user_model) = user else {
            return Ok(None);
        };
        Self::verify_account_password_digest(db, &user_model, password).await
    }

    pub(crate) async fn find_user_by_identifier(
        db: &DatabaseConnection,
        identifier: &str,
    ) -> Result<Option<Model>, DbErr> {
        yh_console_log::yhlog(
            "info",
            &format!(
                "Password verification attempt for identifier: {}",
                identifier
            ),
        );
        use sea_orm::sea_query::Expr;

        let normalized_email = crate::utils::normalize_email(identifier);
        let normalized_phone = crate::utils::normalize_phone(identifier);
        let (enable_email_auth, enable_mobile_auth) =
            if let Some(config_manager) = crate::config::get_user_center_config_manager() {
                let config_arc = config_manager.get_config_arc();
                let config_read = config_arc.read().await;
                (
                    config_read.user_center.is_enable_email_auth(),
                    config_read.user_center.is_enable_mobile_auth(),
                )
            } else {
                (true, true)
            };

        let mut conditions = Expr::col(UserColumn::Username).eq(identifier);
        if enable_email_auth {
            conditions = conditions.or(Expr::col(UserColumn::Email)
                .eq(&normalized_email)
                .and(Expr::col(UserColumn::EmailVerified).eq(true)));
        }
        if enable_mobile_auth && !normalized_phone.is_empty() {
            conditions = conditions
                .or(Expr::col(UserColumn::Phone)
                    .eq(identifier)
                    .and(Expr::col(UserColumn::PhoneVerified).eq(true)))
                .or(Expr::col(UserColumn::Phone)
                    .eq(&normalized_phone)
                    .and(Expr::col(UserColumn::PhoneVerified).eq(true)));
        }
        if let Ok(user_id) = crate::utils::parse_user_id(identifier) {
            conditions = conditions.or(Expr::col(UserColumn::Id).eq(user_id));
        }
        let user = UserEntity::find()
            .filter(conditions)
            .filter(UserColumn::DeletedAt.is_null())
            .one(db)
            .await?;
        if user.is_none() {
            yh_console_log::yhlog("warn", "User not found");
        } else {
            yh_console_log::yhlog("info", "User found, about to verify password");
        }
        Ok(user)
    }

    pub(crate) async fn verify_account_password_digest(
        db: &DatabaseConnection,
        user_model: &Model,
        password: &str,
    ) -> Result<Option<Model>, DbErr> {
        if user_model.role_id == -1 {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "User {} has role_id -1, password verification denied",
                    user_model.username
                ),
            );
            return Ok(None);
        }
        yh_console_log::yhlog("info", "About to verify password");
        let password_config = password_policy::current_password_hash_config()
            .await
            .map_err(|e| DbErr::Custom(format!("Password config load failed: {}", e)))?;
        match password_policy::verify_frontend_password_digest_with_config(
            password,
            user_model.password_type,
            &user_model.password_hash,
            &password_config,
        )
        .await
        {
            Ok(verification) => {
                if verification.valid {
                    yh_console_log::yhlog("info", "Password verification successful");
                    let upgrade_record =
                        if password_config.auto_upgrade && verification.needs_rehash {
                            match password_policy::hash_frontend_password_digest_with_config(
                                password,
                                &password_config,
                            )
                            .await
                            {
                                Ok(record) => Some(record),
                                Err(error) => {
                                    yh_console_log::yhlog(
                                        "warn",
                                        &format!(
                                            "Silent password rehash skipped for user {}: {}",
                                            user_model.username, error
                                        ),
                                    );
                                    None
                                }
                            }
                        } else {
                            None
                        };
                    let upgraded = upgrade_record.is_some();
                    let updated_user =
                        match update_user_after_login(db, user_model, upgrade_record.as_ref())
                            .await
                        {
                            Ok(updated_user) => updated_user,
                            Err(error) if upgraded => {
                                yh_console_log::yhlog(
                                    "warn",
                                    &format!(
                                        "Silent password rehash write failed for user {}: {}",
                                        user_model.username, error
                                    ),
                                );
                                update_user_after_login(db, user_model, None).await?
                            }
                            Err(error) => return Err(error),
                        };
                    if upgraded {
                        yh_console_log::yhlog(
                            "info",
                            &format!(
                                "Password hash auto-upgraded for user {}",
                                updated_user.username
                            ),
                        );
                    }
                    Ok(Some(updated_user))
                } else {
                    yh_console_log::yhlog("warn", "Password verification failed");
                    Ok(None)
                }
            }
            Err(e) => {
                yh_console_log::yhlog("error", &format!("Password verification error: {}", e));
                Err(DbErr::Custom(format!(
                    "Password verification failed: {}",
                    e
                )))
            }
        }
    }

    pub(crate) async fn verify_account_password_protocol(
        db: &DatabaseConnection,
        user_model: &Model,
        password: &str,
    ) -> Result<Option<Model>, DbErr> {
        let digest = password_policy::derive_frontend_password_digest_async(password)
            .await
            .map_err(DbErr::Custom)?;
        if let Some(user) = Self::verify_account_password_digest(db, user_model, &digest).await? {
            return Ok(Some(user));
        }
        if password_policy::is_frontend_password_digest(password) {
            return Self::verify_account_password_digest(db, user_model, password).await;
        }
        Ok(None)
    }

    pub async fn get_user_by_id(
        db: &DatabaseConnection,
        user_id: &str,
    ) -> Result<Option<Model>, DbErr> {
        yh_console_log::yhlog("debug", &format!("Getting user for user ID: {}", user_id));
        let parsed_id = match crate::utils::parse_user_id(user_id) {
            Ok(user_id) => user_id,
            Err(_) => {
                yh_console_log::yhlog(
                    "warn",
                    &format!("Invalid user ID format for user ID: {}", user_id),
                );
                return Ok(None);
            }
        };
        crate::services::UserBasicService::get_user_by_id(db, parsed_id).await
    }
}
