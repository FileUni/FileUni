use crate::models::*;
use crate::password_policy;
use sea_orm::sea_query::Expr;
use sea_orm::{ActiveModelTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use yh_console_log::yhlog;
use yh_database::DbResult;
pub struct UserSecurityService;


async fn update_security_answer_after_verify(
    db: &DatabaseConnection,
    user: &Model,
    upgrade_hash: Option<&str>,
    upgrade_type: Option<i16>,
) -> DbResult<Model> {
    let mut active_user: ActiveModel = user.clone().into();
    if let Some(hash) = upgrade_hash {
        active_user.security_answer = Set(Some(hash.to_string()));
    }
    if let Some(answer_type) = upgrade_type {
        active_user.security_answer_type = Set(Some(answer_type));
    }
    active_user.updated_at = Set(chrono::Utc::now().into());
    active_user.update(db).await
}

impl UserSecurityService {

    pub async fn update_security_question(
        db: &DatabaseConnection,
        id: i64,
        question: &str,
        answer: &str,
    ) -> DbResult<bool> {
        yhlog("info", &format!("Update security question, ID: {}", id));
        if let Some(existing_user) = Entity::find_by_id(id).one(db).await? {
            let answer_record = password_policy::hash_security_answer(answer)
                .await
                .map_err(|e| {
                    sea_orm::DbErr::Custom(format!("Security answer encryption failed: {}", e))
                })?;
            let mut active_user: ActiveModel = existing_user.into();
            active_user.security_question = Set(Some(question.to_string()));
            active_user.security_answer = Set(Some(answer_record.password_hash));
            active_user.security_answer_type =
                Set(Some(answer_record.password_type.storage_value()));
            active_user.updated_at = Set(chrono::Utc::now().into());
            active_user.update(db).await?;
            yhlog("info", "Security question updated successfully");
            Ok(true)
        } else {
            yhlog("warn", "User not found, security question update failed");
            Ok(false)
        }
    }

    pub async fn verify_user_by_security_question(
        db: &DatabaseConnection,
        username_or_email: &str,
        question: &str,
        answer: &str,
    ) -> DbResult<Option<Model>> {
        yhlog(
            "info",
            &format!(
                "Verify user by security question for: {}",
                username_or_email
            ),
        );

        let user = if username_or_email.contains('@') {
            Entity::find()
                .filter(Expr::col(Column::Email).eq(username_or_email))
                .filter(Expr::col(Column::DeletedAt).is_null())
                .one(db)
                .await?
        } else {
            let mut conditions = sea_orm::Condition::any()
                .add(Expr::col(Column::Username).eq(username_or_email))
                .add(Expr::col(Column::Phone).eq(username_or_email));
            if let Ok(user_id) = crate::utils::parse_user_id(username_or_email) {
                conditions = conditions.add(Expr::col(Column::Id).eq(user_id));
            }
            Entity::find()
                .filter(conditions)
                .filter(Expr::col(Column::DeletedAt).is_null())
                .one(db)
                .await?
        };
        if let Some(user) = user {
            if user.security_question.as_ref() == Some(&question.to_string())
                && let Some(ref stored_answer) = user.security_answer
                && let Some(stored_answer_type) = user.security_answer_type
                && password_policy::verify_security_answer(answer, stored_answer_type, stored_answer)
                    .await
                    .map_err(|e| {
                        sea_orm::DbErr::Custom(format!("Password verification failed: {}", e))
                    })?
                    .valid
            {
                let password_config = password_policy::current_password_hash_config()
                    .await
                    .map_err(sea_orm::DbErr::Custom)?;
                let verification = password_policy::verify_security_answer_with_config(
                    answer,
                    stored_answer_type,
                    stored_answer,
                    &password_config,
                )
                .await
                .map_err(|e| {
                    sea_orm::DbErr::Custom(format!("Password verification failed: {}", e))
                })?;
                if password_config.auto_upgrade && verification.needs_rehash {
                    match password_policy::hash_security_answer_with_config(answer, &password_config)
                        .await
                    {
                        Ok(record) => {
                            if let Err(error) = update_security_answer_after_verify(
                                db,
                                &user,
                                Some(&record.password_hash),
                                Some(record.password_type.storage_value()),
                            )
                            .await
                            {
                                yhlog(
                                    "warn",
                                    &format!(
                                        "Security answer auto-upgrade write failed for user {}: {}",
                                        user.username, error
                                    ),
                                );
                            } else {
                                yhlog(
                                    "info",
                                    &format!(
                                        "Security answer hash auto-upgraded for user {}",
                                        user.username
                                    ),
                                );
                            }
                        }
                        Err(error) => {
                            yhlog(
                                "warn",
                                &format!(
                                    "Security answer auto-upgrade skipped for user {}: {}",
                                    user.username, error
                                ),
                            );
                        }
                    }
                }
                yhlog("info", "Security question verification successful");
                return Ok(Some(user));
            }
            yhlog("warn", "Security question or answer is incorrect");
            Ok(None)
        } else {
            Ok(None)
        }
    }
    pub async fn reset_password_by_security(
        db: &DatabaseConnection,
        username_or_email: &str,
        question: &str,
        answer: &str,
        new_password: &str,
    ) -> DbResult<bool> {
        yhlog(
            "info",
            &format!(
                "Reset password by security question for: {}",
                username_or_email
            ),
        );
        let user =
            Self::verify_user_by_security_question(db, username_or_email, question, answer).await?;
        if let Some(user) = user {
            if new_password.len() < 6 {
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
            yhlog("info", "Password reset by security question successful");
            Ok(true)
        } else {
            yhlog("warn", "Security question verification failed");
            Ok(false)
        }
    }
    pub async fn reset_password(
        db: &DatabaseConnection,
        user_id: i64,
        new_password: &str,
    ) -> DbResult<bool> {
        if new_password.len() < 6 {
            return Err(sea_orm::DbErr::Custom(
                "New password must be at least 6 characters long".to_string(),
            ));
        }
        if let Some(user) = Entity::find_by_id(user_id).one(db).await? {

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
            yhlog("info", "Password reset successful");
            Ok(true)
        } else {
            yhlog("warn", "User not found, password reset failed");
            Ok(false)
        }
    }
}
