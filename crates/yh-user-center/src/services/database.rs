use crate::models::Entity;
use sea_orm::sea_query::{Expr, Index};
use sea_orm::{ConditionalStatement, ConnectionTrait, DatabaseConnection, Schema};
use yh_console_log::yhlog;
use yh_database::DbResult;
pub struct DatabaseService;
impl DatabaseService {
    pub async fn create_users_table(db: &DatabaseConnection) -> DbResult<()> {
        yhlog("info", "Create users table");
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        let stmt = schema
            .create_table_from_entity(Entity)
            .if_not_exists()
            .to_owned();
        db.execute(backend.build(&stmt)).await?;
        let seq_stmt = schema
            .create_table_from_entity(crate::models::UserIdSequenceEntity)
            .if_not_exists()
            .to_owned();
        db.execute(backend.build(&seq_stmt)).await?;
        let totp_stmt = schema
            .create_table_from_entity(crate::models::AccountTotpEntity)
            .if_not_exists()
            .to_owned();
        db.execute(backend.build(&totp_stmt)).await?;
        let client_password_stmt = schema
            .create_table_from_entity(crate::models::ClientPasswordEntity)
            .if_not_exists()
            .to_owned();
        db.execute(backend.build(&client_password_stmt)).await?;
        yhlog("info", "Users table ensured successfully");
        Self::create_unique_indexes(db).await?;
        Self::create_client_password_index(db).await
    }

    async fn create_unique_indexes(db: &DatabaseConnection) -> DbResult<()> {
        yhlog("info", "Create unique indexes for users table");
        let backend = db.get_database_backend();

        let email_unique = Index::create()
            .name("idx_users_email_unique")
            .table(crate::models::users::Entity)
            .col(crate::models::users::Column::Email)
            .unique()
            .if_not_exists()
            .and_where(Expr::col(crate::models::users::Column::Email).is_not_null())
            .and_where(Expr::col(crate::models::users::Column::EmailVerified).eq(true))
            .and_where(Expr::col(crate::models::users::Column::DeletedAt).is_null())
            .to_owned();

        let phone_unique = Index::create()
            .name("idx_users_phone_unique")
            .table(crate::models::users::Entity)
            .col(crate::models::users::Column::Phone)
            .unique()
            .if_not_exists()
            .and_where(Expr::col(crate::models::users::Column::Phone).is_not_null())
            .and_where(Expr::col(crate::models::users::Column::PhoneVerified).eq(true))
            .and_where(Expr::col(crate::models::users::Column::DeletedAt).is_null())
            .to_owned();

        let username_unique = Index::create()
            .name("idx_users_username_unique")
            .table(crate::models::users::Entity)
            .col(crate::models::users::Column::Username)
            .unique()
            .if_not_exists()
            .and_where(Expr::col(crate::models::users::Column::DeletedAt).is_null())
            .to_owned();

        db.execute(backend.build(&email_unique)).await?;
        db.execute(backend.build(&phone_unique)).await?;
        db.execute(backend.build(&username_unique)).await?;

        yhlog("info", "Unique indexes created successfully");
        Ok(())
    }

    async fn create_client_password_index(db: &DatabaseConnection) -> DbResult<()> {
        let backend = db.get_database_backend();
        let user_index = Index::create()
            .name("idx_client_passwords_user_id")
            .table(crate::models::client_passwords::Entity)
            .col(crate::models::client_passwords::Column::UserId)
            .if_not_exists()
            .to_owned();
        db.execute(backend.build(&user_index)).await?;
        Ok(())
    }

    pub async fn create_blacklist_table(db: &DatabaseConnection) -> DbResult<()> {
        yhlog("info", "Create blacklist table");
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        let stmt = schema
            .create_table_from_entity(crate::models::BlacklistEntity)
            .if_not_exists()
            .to_owned();
        db.execute(backend.build(&stmt)).await?;
        yhlog("info", "Blacklist table ensured successfully");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::{ConnectionTrait, Database, DatabaseConnection, Statement};

    async fn setup_db() -> Result<DatabaseConnection, Box<dyn std::error::Error>> {
        Ok(Database::connect("sqlite::memory:").await?)
    }

    #[tokio::test]
    async fn create_users_table_creates_user_id_sequences_table()
    -> Result<(), Box<dyn std::error::Error>> {
        let db = setup_db().await?;

        DatabaseService::create_users_table(&db).await?;

        let row = db
            .query_one(Statement::from_string(
                db.get_database_backend(),
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'yh_user_id_sequences'".to_string(),
            ))
            .await?
            .ok_or("missing yh_user_id_sequences table")?;
        let table_name: String = row.try_get("", "name")?;
        assert_eq!(table_name, "yh_user_id_sequences");
        let row = db
            .query_one(Statement::from_string(
                db.get_database_backend(),
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'yh_client_passwords'".to_string(),
            ))
            .await?
            .ok_or("missing yh_client_passwords table")?;
        let table_name: String = row.try_get("", "name")?;
        assert_eq!(table_name, "yh_client_passwords");
        let row = db
            .query_one(Statement::from_string(
                db.get_database_backend(),
                "SELECT name FROM sqlite_master WHERE type = 'index' AND name = 'idx_client_passwords_user_id'".to_string(),
            ))
            .await?
            .ok_or("missing idx_client_passwords_user_id index")?;
        let index_name: String = row.try_get("", "name")?;
        assert_eq!(index_name, "idx_client_passwords_user_id");

        Ok(())
    }
}
