use sea_orm::{ConnectionTrait, DatabaseBackend, Statement};
use yh_database::DbResult;

pub struct UserIdService;

impl UserIdService {
    const BUSINESS_TZ_OFFSET_SECS: i32 = 0;

    fn current_business_date() -> Result<chrono::NaiveDate, sea_orm::DbErr> {
        let offset = chrono::FixedOffset::east_opt(Self::BUSINESS_TZ_OFFSET_SECS)
            .ok_or_else(|| sea_orm::DbErr::Custom("Invalid user ID timezone offset".to_string()))?;
        Ok(chrono::Utc::now().with_timezone(&offset).date_naive())
    }

    pub async fn allocate_next_user_id(conn: &impl ConnectionTrait) -> DbResult<i64> {
        let date = Self::current_business_date()?;
        let day_key = crate::utils::build_user_day_key(date).map_err(sea_orm::DbErr::Custom)?;
        let now = chrono::Utc::now();
        let backend = conn.get_database_backend();
        let stmt = match backend {
            DatabaseBackend::Postgres => Statement::from_sql_and_values(
                backend,
                r#"
INSERT INTO yh_user_id_sequences (day_key, next_seq, updated_at)
VALUES ($1, 1, $2)
ON CONFLICT (day_key) DO UPDATE
SET next_seq = yh_user_id_sequences.next_seq + 1,
    updated_at = EXCLUDED.updated_at
RETURNING next_seq
"#,
                [day_key.into(), now.into()],
            ),
            DatabaseBackend::Sqlite => Statement::from_sql_and_values(
                backend,
                r#"
INSERT INTO yh_user_id_sequences (day_key, next_seq, updated_at)
VALUES (?, 1, ?)
ON CONFLICT(day_key) DO UPDATE SET
    next_seq = yh_user_id_sequences.next_seq + 1,
    updated_at = excluded.updated_at
RETURNING next_seq
"#,
                [day_key.into(), now.into()],
            ),
            unsupported => {
                return Err(sea_orm::DbErr::Custom(format!(
                    "Unsupported backend for user ID allocation: {:?}",
                    unsupported
                )));
            }
        };
        let row = conn.query_one(stmt).await?.ok_or_else(|| {
            sea_orm::DbErr::Custom("User ID sequence allocation returned no row".to_string())
        })?;
        let next_seq: i64 = row.try_get("", "next_seq")?;
        crate::utils::build_user_id_from_date_and_seq(date, next_seq)
            .map_err(sea_orm::DbErr::Custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::DatabaseService;
    use sea_orm::{ConnectionTrait, Database, DatabaseConnection, Statement};

    async fn setup_user_db() -> Result<DatabaseConnection, Box<dyn std::error::Error>> {
        let db = Database::connect("sqlite::memory:").await?;
        DatabaseService::create_users_table(&db).await?;
        Ok(db)
    }

    #[tokio::test]
    async fn allocate_next_user_id_starts_from_seq_one() -> Result<(), Box<dyn std::error::Error>> {
        let db = setup_user_db().await?;

        let first = UserIdService::allocate_next_user_id(&db).await?;
        let second = UserIdService::allocate_next_user_id(&db).await?;

        assert_eq!(crate::utils::decode_user_id_to_seq(first)?, 1);
        assert_eq!(crate::utils::decode_user_id_to_seq(second)?, 2);

        let current_day_key = crate::utils::build_user_day_key(chrono::Utc::now().date_naive())?;
        let row = db
            .query_one(Statement::from_sql_and_values(
                db.get_database_backend(),
                "SELECT day_key, next_seq FROM yh_user_id_sequences WHERE day_key = ?",
                [current_day_key.clone().into()],
            ))
            .await?
            .ok_or("missing sequence row")?;

        let stored_day_key: String = row.try_get("", "day_key")?;
        let stored_next_seq: i64 = row.try_get("", "next_seq")?;
        assert_eq!(stored_day_key, current_day_key);
        assert_eq!(stored_next_seq, 2);

        Ok(())
    }
}
