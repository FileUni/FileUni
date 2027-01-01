use crate::models::*;
use crate::password_policy;
use rand::Rng;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter,
    QueryOrder, Set, TransactionTrait,
};
use yh_console_log::yhlog;
use yh_database::DbResult;

pub const DEFAULT_ADMIN_USERNAME: &str = "admin";
pub const DEFAULT_ADMIN_PASSWORD: &str = "admin888";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnsureFirstAdminAction {
    Existing,
    CreatedDefault,
    CreatedWithPassword,
    ResetPassword,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResetAdminTargetKind {
    Missing,
    ExistingAdmin,
    ExistingUser,
}

#[derive(Debug, Clone)]
pub struct ResetAdminTargetInspection {
    pub username: String,
    pub kind: ResetAdminTargetKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResetAdminByUsernameAction {
    CreatedAdmin,
    ResetExistingAdmin,
    PromotedExistingUser,
}

#[derive(Debug, Clone)]
pub struct ResetAdminByUsernameOutcome {
    pub username: String,
    pub action: ResetAdminByUsernameAction,
}

#[derive(Debug, Clone)]
pub struct EnsureFirstAdminOutcome {
    pub username: String,
    pub action: EnsureFirstAdminAction,
    pub password: Option<String>,
}
pub fn generate_random_password() -> String {
    let uppercase = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let lowercase = "abcdefghijklmnopqrstuvwxyz";
    let digits = "0123456789";
    let special = "#@.!";
    let mut rng = rand::thread_rng();
    let mut password = String::with_capacity(8);
    let mut pick = |s: &str| {
        let idx = rng.gen_range(0..s.len());
        match s.as_bytes().get(idx) {
            Some(v) => *v as char,
            None => '?',
        }
    };
    password.push(pick(uppercase));
    password.push(pick(lowercase));
    password.push(pick(digits));
    password.push(pick(special));
    let all_chars = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789#@.!";
    for _ in 0..4 {
        password.push(pick(all_chars));
    }
    let mut chars: Vec<char> = password.chars().collect();
    for i in (1..chars.len()).rev() {
        let j = rng.gen_range(0..=i);
        chars.swap(i, j);
    }
    chars.into_iter().collect()
}

fn validate_admin_username(username: &str) -> DbResult<String> {
    let trimmed = username.trim();
    if trimmed.is_empty() {
        return Err(sea_orm::DbErr::Custom(
            "Admin username cannot be empty".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

async fn hash_admin_password(password: &str) -> DbResult<yh_password_hash::PasswordHashRecord> {
    if password.len() < 8 {
        return Err(sea_orm::DbErr::Custom(
            "Admin password must be at least 8 characters long".to_string(),
        ));
    }
    password_policy::hash_plain_account_password(password)
        .await
        .map_err(|e| sea_orm::DbErr::Custom(format!("Password encryption failed: {}", e)))
}

async fn create_named_admin_account(
    db: &DatabaseConnection,
    username: &str,
    password: &str,
) -> DbResult<String> {
    let password_record = hash_admin_password(password).await?;
    let username = username.to_string();
    let password_hash = password_record.password_hash;
    let password_type = password_record.password_type.storage_value();
    let created = db
        .transaction::<_, Model, sea_orm::DbErr>(move |txn| {
            let username = username.clone();
            let password_hash = password_hash.clone();
            Box::pin(async move {
                let user_id = crate::services::UserIdService::allocate_next_user_id(txn).await?;
                let now: sea_orm::prelude::DateTimeWithTimeZone = chrono::Utc::now().into();
                let admin = ActiveModel {
                    id: Set(user_id),
                    username: Set(username),
                    email: Set(None),
                    password_hash: Set(password_hash),
                    password_type: Set(password_type),
                    full_name: Set("System Administrator".to_string()),
                    nickname: Set(Some("Admin".to_string())),
                    bio: Set(Some("System administrator account".to_string())),
                    phone: Set(None),
                    other_phones: Set(None),
                    email_verified: Set(false),
                    email_verified_at: Set(None),
                    phone_verified: Set(false),
                    phone_verified_at: Set(None),
                    security_question: Set(None),
                    security_answer: Set(None),
                    security_answer_type: Set(None),
                    role_id: Set(0),
                    status: Set(UserStatus::Active("active".to_string()).to_string()),
                    created_at: Set(now),
                    updated_at: Set(now),
                    last_login_at: Set(None),
                    deleted_at: Set(None),
                };
                admin.insert(txn).await
            })
        })
        .await
        .map_err(|e| match e {
            sea_orm::TransactionError::Connection(err) => err,
            sea_orm::TransactionError::Transaction(err) => err,
        })?;
    yhlog(
        "info",
        &format!(
            "Admin account '{}' created successfully (id={})",
            created.username, created.id
        ),
    );
    Ok(created.username)
}
pub async fn create_admin_account(
    db: &DatabaseConnection,
    username: Option<String>,
    password: Option<String>,
) -> DbResult<(String, String)> {
    let admin_username = match username {
        Some(v) => v,
        None => {
            yhlog(
                "warn",
                "Admin username is not provided, using fallback value 'admin'",
            );
            DEFAULT_ADMIN_USERNAME.to_string()
        }
    };
    if Entity::find()
        .filter(Column::Username.eq(&admin_username))
        .filter(Column::DeletedAt.is_null())
        .one(db)
        .await?
        .is_some()
    {
        yhlog(
            "warn",
            &format!(
                "Admin account '{}' already exists, skipping creation",
                admin_username
            ),
        );
        return Err(sea_orm::DbErr::Custom(format!(
            "Admin account '{}' already exists",
            admin_username
        )));
    }
    let admin_password = match password {
        Some(v) => v,
        None => {
            yhlog(
                "warn",
                "Admin password is not provided, generating a random password",
            );
            generate_random_password()
        }
    };
    let username = create_named_admin_account(db, &admin_username, &admin_password).await?;
    Ok((username, admin_password))
}

pub async fn ensure_first_admin_account(
    db: &DatabaseConnection,
    desired_password: Option<&str>,
) -> DbResult<EnsureFirstAdminOutcome> {
    match get_admin_account(db).await? {
        Some(admin) => {
            if let Some(password) = desired_password {
                let (username, password) = reset_admin_password(db, password.to_string()).await?;
                Ok(EnsureFirstAdminOutcome {
                    username,
                    action: EnsureFirstAdminAction::ResetPassword,
                    password: Some(password),
                })
            } else {
                Ok(EnsureFirstAdminOutcome {
                    username: admin.username,
                    action: EnsureFirstAdminAction::Existing,
                    password: None,
                })
            }
        }
        None => {
            let password = desired_password
                .map(str::to_string)
                .unwrap_or_else(|| DEFAULT_ADMIN_PASSWORD.to_string());
            let action = if desired_password.is_some() {
                EnsureFirstAdminAction::CreatedWithPassword
            } else {
                EnsureFirstAdminAction::CreatedDefault
            };

            match create_admin_account(
                db,
                Some(DEFAULT_ADMIN_USERNAME.to_string()),
                Some(password.clone()),
            )
            .await
            {
                Ok((username, password)) => Ok(EnsureFirstAdminOutcome {
                    username,
                    action,
                    password: Some(password),
                }),
                Err(err) => {
                    if let Some(admin) = get_admin_account(db).await? {
                        yhlog(
                            "warn",
                            &format!(
                                "ensure_first_admin_account: create failed but admin exists now: {}",
                                err
                            ),
                        );
                        return Ok(EnsureFirstAdminOutcome {
                            username: admin.username,
                            action: EnsureFirstAdminAction::Existing,
                            password: None,
                        });
                    }
                    Err(err)
                }
            }
        }
    }
}
pub async fn reset_admin_password(
    db: &DatabaseConnection,
    new_password: String,
) -> DbResult<(String, String)> {
    let admin = Entity::find()
        .filter(Column::RoleId.eq(0))
        .filter(Column::DeletedAt.is_null())
        .order_by_asc(Column::CreatedAt)
        .one(db)
        .await?;
    let admin = match admin {
        Some(admin) => admin,
        None => {
            return create_admin_account(
                db,
                Some(DEFAULT_ADMIN_USERNAME.to_string()),
                Some(new_password),
            )
            .await;
        }
    };
    let password_record = password_policy::hash_plain_account_password(&new_password)
        .await
        .map_err(|e| sea_orm::DbErr::Custom(format!("Password encryption failed: {}", e)))?;
    let mut admin_active: ActiveModel = admin.into();
    let admin_username = match std::mem::replace(&mut admin_active.username, ActiveValue::NotSet) {
        ActiveValue::Set(v) | ActiveValue::Unchanged(v) => v,
        ActiveValue::NotSet => {
            return Err(sea_orm::DbErr::Custom(
                "Admin username is missing in active model".to_string(),
            ));
        }
    };
    admin_active.password_hash = Set(password_record.password_hash);
    admin_active.password_type = Set(password_record.password_type.storage_value());
    admin_active.updated_at = Set(chrono::Utc::now().into());
    admin_active.update(db).await?;
    yhlog(
        "info",
        &format!(
            "Admin password reset successfully for user '{}'",
            admin_username
        ),
    );
    Ok((admin_username, new_password))
}

pub async fn inspect_admin_reset_target(
    db: &DatabaseConnection,
    username: &str,
) -> DbResult<ResetAdminTargetInspection> {
    let username = validate_admin_username(username)?;
    let target = Entity::find()
        .filter(Column::Username.eq(&username))
        .filter(Column::DeletedAt.is_null())
        .one(db)
        .await?;
    let kind = match target {
        Some(user) if user.role_id == 0 => ResetAdminTargetKind::ExistingAdmin,
        Some(_) => ResetAdminTargetKind::ExistingUser,
        None => ResetAdminTargetKind::Missing,
    };
    Ok(ResetAdminTargetInspection { username, kind })
}

pub async fn upsert_admin_account_by_username(
    db: &DatabaseConnection,
    username: &str,
    new_password: &str,
) -> DbResult<ResetAdminByUsernameOutcome> {
    let username = validate_admin_username(username)?;
    let password_record = hash_admin_password(new_password).await?;
    let target = Entity::find()
        .filter(Column::Username.eq(&username))
        .filter(Column::DeletedAt.is_null())
        .one(db)
        .await?;

    let action = match target {
        Some(user) if user.role_id == 0 => {
            let mut active_user: ActiveModel = user.into();
            active_user.password_hash = Set(password_record.password_hash.clone());
            active_user.password_type = Set(password_record.password_type.storage_value());
            active_user.updated_at = Set(chrono::Utc::now().into());
            active_user.update(db).await?;
            yhlog(
                "info",
                &format!("Admin password reset successfully for user '{}'", username),
            );
            ResetAdminByUsernameAction::ResetExistingAdmin
        }
        Some(user) => {
            let mut active_user: ActiveModel = user.into();
            active_user.password_hash = Set(password_record.password_hash);
            active_user.password_type = Set(password_record.password_type.storage_value());
            active_user.role_id = Set(0);
            active_user.status = Set(UserStatus::Active("active".to_string()).to_string());
            active_user.updated_at = Set(chrono::Utc::now().into());
            active_user.deleted_at = Set(None);
            active_user.update(db).await?;
            yhlog(
                "info",
                &format!(
                    "Existing user '{}' promoted to admin successfully",
                    username
                ),
            );
            ResetAdminByUsernameAction::PromotedExistingUser
        }
        None => {
            create_named_admin_account(db, &username, new_password).await?;
            ResetAdminByUsernameAction::CreatedAdmin
        }
    };

    Ok(ResetAdminByUsernameOutcome { username, action })
}


pub async fn get_admin_account(db: &DatabaseConnection) -> DbResult<Option<Model>> {
    Entity::find()
        .filter(Column::RoleId.eq(0))
        .filter(Column::DeletedAt.is_null())
        .one(db)
        .await
}
