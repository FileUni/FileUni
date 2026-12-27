use sea_orm::{ConnectionTrait, DatabaseBackend, Statement};
use std::sync::Arc;
use yh_database::DbPool;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdminInitializationAction {
    ExistingUsersTable,
    CreatedDefaultAdmin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminInitializationMode {
    AutoCreateDefaultAdmin,
    Skip,
}

#[derive(Debug, Clone)]
pub struct AdminInitializationOutcome {
    pub action: AdminInitializationAction,
    pub username: Option<String>,
    pub password: Option<String>,
}

async fn users_table_exists(db: &DbPool) -> std::result::Result<bool, String> {
    let statement = match db.get_database_backend() {
        DatabaseBackend::Sqlite => Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'yh_users'".to_string(),
        ),
        DatabaseBackend::Postgres => Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT table_name FROM information_schema.tables WHERE table_schema = 'public' AND table_name = 'yh_users'".to_string(),
        ),
        backend => {
            return Err(format!(
                "Unsupported database backend for user table detection: {:?}",
                backend
            ));
        }
    };

    db.query_one(statement)
        .await
        .map(|row| row.is_some())
        .map_err(|e| format!("Failed to inspect user table existence: {}", e))
}


pub async fn init_database(
    _config_path: &str,
    admin_mode: AdminInitializationMode,
) -> std::result::Result<(Arc<DbPool>, Option<AdminInitializationOutcome>), String> {

    let db_config_manager = yh_database::config::get_database_config_manager()
        .ok_or("Database config manager not initialized".to_string())?;
    let mut retry_count = 0;
    let max_retries = 3;
    let mut last_error = String::new();
    let mut db_arc: Option<Arc<DbPool>> = None;
    let mut admin_outcome: Option<AdminInitializationOutcome> = None;
    while retry_count < max_retries {

        let pool_res = yh_database::get_database_pool(&db_config_manager).await;
        match pool_res {
            Ok(pool) => {
                let current_db = Arc::new(pool);
                let had_users_table = users_table_exists(&current_db).await?;
                match async {
                    yh_user_center::services::UserService::create_users_table(&current_db)
                        .await
                        .map_err(|e| format!("Users table initialization failed: {}", e))?;
                    yh_user_center::services::UserService::create_authz_tables(&current_db)
                        .await
                        .map_err(|e| format!("Authz tables initialization failed: {}", e))?;
                    yh_user_center::services::UserService::sync_missing_roles_from_users(
                        &current_db,
                    )
                    .await
                    .map_err(|e| format!("Authz role sync failed: {}", e))?;
                    yh_user_center::services::UserService::create_blacklist_table(&current_db)
                        .await
                        .map_err(|e| format!("Blacklist table initialization failed: {}", e))?;
                    yh_filemanager_vfs_storage_hub::init_vfs_tables(&current_db)
                        .await
                        .map_err(|e| format!("VFS tables initialization failed: {}", e))?;
                    yh_internal_notify::InternalNotifyService::init_tables(&current_db)
                        .await
                        .map_err(|e| format!("Notify tables initialization failed: {}", e))?;
                    yh_journal_log::JournalLogger::with_perf_config(
                        Arc::clone(&current_db),
                        10,
                        100,
                    )
                    .init_tables()
                    .await
                    .map_err(|e| format!("Journal log tables initialization failed: {}", e))?;
                    Ok::<(), String>(())
                }
                .await
                {
                    Ok(_) => {
                        let init_admin = match (admin_mode, had_users_table) {
                            (AdminInitializationMode::Skip, _) => None,
                            (AdminInitializationMode::AutoCreateDefaultAdmin, true) => {
                                Some(AdminInitializationOutcome {
                                    action: AdminInitializationAction::ExistingUsersTable,
                                    username: None,
                                    password: None,
                                })
                            }
                            (AdminInitializationMode::AutoCreateDefaultAdmin, false) => {
                                let outcome =
                                    yh_user_center::ensure_first_admin_account(&current_db, None)
                                        .await
                                        .map_err(|e| {
                                            format!(
                                                "Failed to initialize default admin account: {}",
                                                e
                                            )
                                        })?;
                                let password = outcome.password.or_else(|| {
                                    (outcome.action
                                        == yh_user_center::EnsureFirstAdminAction::CreatedDefault)
                                        .then(|| yh_user_center::DEFAULT_ADMIN_PASSWORD.to_string())
                                });
                                Some(AdminInitializationOutcome {
                                    action: AdminInitializationAction::CreatedDefaultAdmin,
                                    username: Some(outcome.username),
                                    password,
                                })
                            }
                        };
                        db_arc = Some(current_db);
                        admin_outcome = init_admin;
                        break;
                    }
                    Err(e) => {
                        retry_count += 1;
                        yh_console_log::yhlog(
                            "warn",
                            &format!(
                                "Database initialization attempt {} failed: {}. Retrying in 1s...",
                                retry_count, e
                            ),
                        );
                        last_error = e;
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    }
                }
            }
            Err(e) => {
                retry_count += 1;
                last_error = e.to_string();
                yh_console_log::yhlog(
                    "warn",
                    &format!(
                        "Database connection attempt {} failed: {}. Retrying in 1s...",
                        retry_count, e
                    ),
                );
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            }
        }
    }
    let db_arc = db_arc.ok_or_else(|| {
        format!(
            "Database initialization failed after {} attempts. Last error: {}",
            max_retries, last_error
        )
    })?;

    let kv_config_manager = yh_fast_kv_storage_hub::config::get_fast_kv_config_manager()
        .ok_or("KV config manager not initialized".to_string())?;
    yh_fast_kv_storage_hub::api::cache_manager::CacheManager::init_with_manager(
        &kv_config_manager,
        Some(Arc::clone(&db_arc)),
    )
    .await
    .map_err(|e| format!("KV Storage initialization failed: {}", e))?;
    match yh_user_center::services::BlacklistService::sync_db_to_cache(Arc::clone(&db_arc)).await {
        Ok(count) => yh_console_log::yhlog(
            "info",
            &format!("Blacklist initialized (checked/loaded {} entries)", count),
        ),
        Err(e) => yh_console_log::yhlog("error", &format!("Failed to sync blacklist cache: {}", e)),
    }
    Ok((db_arc, admin_outcome))
}
