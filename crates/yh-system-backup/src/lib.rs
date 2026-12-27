pub mod backup;
pub mod config;
pub mod handlers;
pub mod registry;
pub mod restore;
pub use config::{get_system_backup_config, init_system_backup_config};
use utoipa::OpenApi;
#[derive(OpenApi)]
#[openapi(
    paths(
        handlers::export_backup,
        handlers::import_backup,
        handlers::run_local_backup,
    ),
    components(
        schemas(
            handlers::BackupUpload,
        )
    ),
    tags(
        (name = "System Backup", description = "System backup and restore API")
    )
)]
pub struct SystemBackupApiDoc;
