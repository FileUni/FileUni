use axum::Router;
use sea_orm::DatabaseConnection;
use std::sync::Arc;

pub async fn create_admin_router(
    db: Arc<DatabaseConnection>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
) -> Result<Router, String> {
    let automation_router = crate::automation::router::create_router(Arc::clone(&db)).await?;
    let hosting_router = crate::hosting::router::create_router(db, journal_logger).await?;
    Ok(Router::new().merge(automation_router).merge(hosting_router))
}
