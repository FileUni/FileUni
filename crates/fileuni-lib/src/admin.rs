use crate::Result;
use crate::YhCoreError;
use crate::init;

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

#[derive(Debug, Clone, serde::Serialize)]
pub struct FirstAdminSummary {
    pub username: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RuntimeInitializationOutcome {
    pub runtime_dir: String,
    pub config_path: String,
    pub config_created: bool,
    pub admin_username: Option<String>,
    pub admin_password: Option<String>,
    pub users_table_preexisting: bool,
}

async fn load_config_for_admin_ops(config_path: &str) -> Result<()> {
    if let Err(e) = yh_config_aggregator::init_all_modules(config_path).await {
        return Err(YhCoreError::Config(format!("Failed to load config: {}", e)));
    }
    Ok(())
}

pub async fn initialize_runtime(runtime_dir: Option<&str>) -> Result<RuntimeInitializationOutcome> {
    let paths = crate::prepare_runtime_paths(runtime_dir, true)
        .await
        .map_err(YhCoreError::Config)?;
    let config_created = if std::path::Path::new(&paths.config_path).is_file() {
        false
    } else {
        let exported = yh_config_aggregator::export_full_example_config();
        if exported.trim_start().starts_with("# Error:") {
            return Err(YhCoreError::Config(format!(
                "Failed to export example config: {}",
                exported.trim()
            )));
        }
        yh_config_infra::utils::atomic_write_file_with_backup(&paths.config_path, &exported)
            .await
            .map_err(YhCoreError::Config)?;
        true
    };

    load_config_for_admin_ops(&paths.config_path).await?;
    let (_, admin_init) = init::init_database(
        &paths.config_path,
        init::AdminInitializationMode::AutoCreateDefaultAdmin,
    )
    .await
    .map_err(|e| YhCoreError::Server(format!("Database initialization failed: {}", e)))?;

    let (admin_username, admin_password, users_table_preexisting) = match admin_init {
        Some(outcome) if outcome.action == init::AdminInitializationAction::CreatedDefaultAdmin => {
            (outcome.username, outcome.password, false)
        }
        Some(_) => {
            let summary = get_first_admin_summary(&paths.config_path).await?;
            (summary.username, None, true)
        }
        None => {
            let summary = get_first_admin_summary(&paths.config_path).await?;
            (summary.username, None, false)
        }
    };

    Ok(RuntimeInitializationOutcome {
        runtime_dir: paths.runtime_dir,
        config_path: paths.config_path,
        config_created,
        admin_username,
        admin_password,
        users_table_preexisting,
    })
}

pub async fn get_first_admin_summary(config_path: &str) -> Result<FirstAdminSummary> {
    load_config_for_admin_ops(config_path).await?;
    let (db, _) = init::init_database(config_path, init::AdminInitializationMode::Skip)
        .await
        .map_err(|e| YhCoreError::Server(format!("Database initialization failed: {}", e)))?;
    let username = yh_user_center::get_admin_account(&db)
        .await
        .map_err(|e| YhCoreError::Server(format!("Failed to query admin account: {}", e)))?
        .map(|user| user.username);
    Ok(FirstAdminSummary { username })
}

pub async fn inspect_admin_reset_target(
    config_path: &str,
    username: &str,
) -> Result<ResetAdminTargetInspection> {
    load_config_for_admin_ops(config_path).await?;
    let (db, _) = init::init_database(config_path, init::AdminInitializationMode::Skip)
        .await
        .map_err(|e| YhCoreError::Server(format!("Database initialization failed: {}", e)))?;
    let inspected = yh_user_center::inspect_admin_reset_target(&db, username)
        .await
        .map_err(|e| YhCoreError::Server(format!("Failed to inspect admin target: {}", e)))?;
    let kind = match inspected.kind {
        yh_user_center::ResetAdminTargetKind::Missing => ResetAdminTargetKind::Missing,
        yh_user_center::ResetAdminTargetKind::ExistingAdmin => ResetAdminTargetKind::ExistingAdmin,
        yh_user_center::ResetAdminTargetKind::ExistingUser => ResetAdminTargetKind::ExistingUser,
    };
    Ok(ResetAdminTargetInspection {
        username: inspected.username,
        kind,
    })
}

pub async fn reset_admin_by_username(
    config_path: &str,
    username: &str,
    new_password: &str,
) -> Result<ResetAdminByUsernameOutcome> {
    load_config_for_admin_ops(config_path).await?;
    let (db, _) = init::init_database(config_path, init::AdminInitializationMode::Skip)
        .await
        .map_err(|e| YhCoreError::Server(format!("Database initialization failed: {}", e)))?;
    let outcome = yh_user_center::upsert_admin_account_by_username(&db, username, new_password)
        .await
        .map_err(|e| YhCoreError::Server(format!("Failed to reset admin account: {}", e)))?;
    let action = match outcome.action {
        yh_user_center::ResetAdminByUsernameAction::CreatedAdmin => {
            ResetAdminByUsernameAction::CreatedAdmin
        }
        yh_user_center::ResetAdminByUsernameAction::ResetExistingAdmin => {
            ResetAdminByUsernameAction::ResetExistingAdmin
        }
        yh_user_center::ResetAdminByUsernameAction::PromotedExistingUser => {
            ResetAdminByUsernameAction::PromotedExistingUser
        }
    };
    Ok(ResetAdminByUsernameOutcome {
        username: outcome.username,
        action,
    })
}


pub async fn reset_admin_password(
    config_path: &str,
    new_password: String,
) -> Result<(String, String)> {

    load_config_for_admin_ops(config_path).await?;
    let (db, _) = init::init_database(config_path, init::AdminInitializationMode::Skip)
        .await
        .map_err(|e| YhCoreError::Server(format!("Database initialization failed: {}", e)))?;
    yh_user_center::reset_admin_password(&db, new_password)
        .await
        .map_err(|e| YhCoreError::Server(format!("Failed to reset admin password: {}", e)))
}


pub async fn export_backup(config_path: &str, export_path: &str) -> Result<()> {
    load_config_for_admin_ops(config_path).await?;

    init::register_backup_entities()
        .await
        .map_err(YhCoreError::Config)?;
    let (db, _) = init::init_database(config_path, init::AdminInitializationMode::Skip)
        .await
        .map_err(|e| YhCoreError::Server(format!("Database initialization failed: {}", e)))?;
    yh_console_log::yhlog(
        "info",
        &format!("Exporting system backup to {}...", export_path),
    );

    let path = std::path::Path::new(export_path);
    match yh_system_backup::backup::create_backup_to_file(&db, path).await {
        Ok(_) => {
            yh_console_log::yhlog("info", "Backup exported successfully.");
            Ok(())
        }
        Err(e) => Err(YhCoreError::Other(format!("Backup export failed: {}", e))),
    }
}


pub async fn import_backup(config_path: &str, import_path: &str) -> Result<()> {
    load_config_for_admin_ops(config_path).await?;

    init::register_backup_entities()
        .await
        .map_err(YhCoreError::Config)?;
    let (db, _) = init::init_database(config_path, init::AdminInitializationMode::Skip)
        .await
        .map_err(|e| YhCoreError::Server(format!("Database initialization failed: {}", e)))?;
    yh_console_log::yhlog(
        "info",
        &format!("Importing system backup from {}...", import_path),
    );

    let mut file = tokio::fs::File::open(import_path).await?;
    let mut bytes = Vec::new();
    use tokio::io::AsyncReadExt;
    file.read_to_end(&mut bytes).await?;
    match yh_system_backup::restore::restore_backup(&db, &bytes).await {
        Ok(_) => {
            yh_console_log::yhlog("info", "Backup imported successfully.");
            Ok(())
        }
        Err(e) => Err(YhCoreError::Other(format!("Backup import failed: {}", e))),
    }
}
