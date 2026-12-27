use crate::models::*;
use sea_orm::sea_query::Expr;
use sea_orm::{ActiveModelTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use yh_console_log::yhlog;
use yh_database::DbResult;
pub struct UserVerificationService;
impl UserVerificationService {
    pub async fn verify_email(
        db: &DatabaseConnection,
        user_id: i64,
        email: &str,
    ) -> DbResult<bool> {
        let normalized_email = crate::utils::normalize_email(email);
        if let Some(user) = Entity::find_by_id(user_id).one(db).await? {
            if let Some(_existing_user) = Entity::find()
                .filter(Expr::col(Column::Email).eq(&normalized_email))
                .filter(Expr::col(Column::DeletedAt).is_null())
                .filter(Expr::col(Column::Id).ne(user_id))
                .one(db)
                .await?
            {
                return Err(sea_orm::DbErr::Custom(
                    "Email is already used by another user".to_string(),
                ));
            }

            crate::services::BloomService::add_user_id(user_id).await;
            crate::services::BloomService::add_email(&normalized_email).await;
            let mut active_user: ActiveModel = user.into();
            active_user.email = Set(Some(normalized_email));
            active_user.email_verified = Set(true);
            active_user.email_verified_at = Set(Some(chrono::Utc::now().into()));
            active_user.update(db).await?;
            yhlog("info", "Email verified and bound successfully");
            Ok(true)
        } else {
            yhlog("warn", "User not found, email verification failed");
            Ok(false)
        }
    }
    pub async fn verify_phone(
        db: &DatabaseConnection,
        user_id: i64,
        phone: &str,
    ) -> DbResult<bool> {
        let normalized_phone =
            crate::utils::normalize_phone_strict(phone).map_err(sea_orm::DbErr::Custom)?;
        if let Some(user) = Entity::find_by_id(user_id).one(db).await? {

            if let Some(_existing_user) = Entity::find()
                .filter(Expr::col(Column::Phone).eq(&normalized_phone))
                .filter(Expr::col(Column::DeletedAt).is_null())
                .filter(Expr::col(Column::Id).ne(user_id))
                .one(db)
                .await?
            {
                return Err(sea_orm::DbErr::Custom(
                    "Phone number is already used by another user".to_string(),
                ));
            }

            crate::services::BloomService::add_user_id(user_id).await;
            crate::services::BloomService::add_phone(&normalized_phone).await;
            let mut active_user: ActiveModel = user.into();
            active_user.phone = Set(Some(normalized_phone));
            active_user.phone_verified = Set(true);
            active_user.phone_verified_at = Set(Some(chrono::Utc::now().into()));
            active_user.update(db).await?;
            yhlog("info", "Phone verified and bound successfully");
            Ok(true)
        } else {
            yhlog("warn", "User not found, phone verification failed");
            Ok(false)
        }
    }
}
