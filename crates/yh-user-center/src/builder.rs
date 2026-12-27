use std::sync::Arc;
use yh_database::DbPool;

pub fn create_user_api(
    db: Arc<DbPool>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
) -> Arc<crate::handlers::UserApi> {
    Arc::new(crate::handlers::UserApi::new(db, journal_logger, sentinel))
}

pub fn create_user_api_with_config(
    db: Arc<DbPool>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
    config_manager: Arc<crate::config::UserManagerConfigManager>,
) -> Arc<crate::handlers::UserApi> {
    Arc::new(crate::handlers::UserApi::with_config(
        db,
        journal_logger,
        sentinel,
        config_manager,
    ))
}
