pub mod about;
pub mod admin;
pub mod allocator_tuning;
pub mod app_runtime;
pub mod app_shared;
pub mod bootstrap;
pub mod config_mgmt;
pub mod init;
pub mod log_stream;
pub mod router;
pub mod runtime_dirs;
pub mod server_core;
pub mod server_runtime;
pub mod service;
pub mod service_mgmt;
pub mod settings_center;
pub mod startup_orchestrator;

pub use about::{
    LatestReleaseInfo, ReleaseArtifactKind, RuntimeVersionInfo, check_latest_release,
    get_runtime_version_info,
};
pub use admin::{
    FirstAdminSummary, ResetAdminByUsernameAction, ResetAdminByUsernameOutcome,
    ResetAdminTargetInspection, ResetAdminTargetKind, RuntimeInitializationOutcome, export_backup,
    get_first_admin_summary, import_backup, initialize_runtime, inspect_admin_reset_target,
    reset_admin_by_username, reset_admin_password,
};
pub use allocator_tuning::{
    configure_allocator_env_from_config, detect_compiled_allocator_backend,
};
pub use app_runtime::{
    DEFAULT_SERVICE_LABEL, ManagedServiceCommandOptions, RuntimeAction, RuntimeActionPreflight,
    RuntimeContext, SettingsCenterSession, default_config_path_hint,
    execute_managed_service_command, inspect_runtime_context, preflight_runtime_action,
    prepare_runtime_context, require_setup_completed_context, resolve_ready_runtime_context,
};
pub use app_shared::{
    DEFAULT_WEB_UI_URL, OSInfo, TEMP_ACCESS_WEB_UI_URL, TempAccessStatus, create_temp_access_url,
    get_config_notes, get_os_info, get_temp_access_status, install_service_with_default_label,
    ConfigDocumentPayload, load_config_content, load_config_document,
    require_existing_runtime_dir, run_config_test_for_path, save_config_content,
    save_config_content_format, test_config_content, test_config_content_detailed,
    test_config_content_detailed_format,
    uninstall_service_with_default_label, validate_runtime_dir_path_for_selection,
};
pub use bootstrap::{ProcessBootstrapOptions, ProcessBootstrapOutcome, bootstrap_process};
pub use config_mgmt::ConfigManager;
pub use log_stream::{LogEntry, LogLevel, LogStream};
pub use router::{RouterComponents, create_router};
pub use runtime_dirs::{
    InstallationStatusPayload, RuntimeDirInspectionPayload, RuntimeDirPayload,
    RuntimeDirPresetsPayload, build_installation_status, build_runtime_dir_inspection,
    build_runtime_dir_payload, build_runtime_dir_presets, default_runtime_dir_payload,
    ensure_runtime_dir_inspection, validate_or_prepare_runtime_dir,
    validate_runtime_dir_for_selection,
};
pub use server_core::{ServerCore, ServerHandle, ServerStatus};
pub use server_runtime::ServerRuntime;
pub use service::{
    ServiceAction, ServiceCommandOptions, ServiceInstallLevel, execute_service_command,
};
pub use service_mgmt::ServiceController;
pub use settings_center::{
    SettingsCenterApplyError, SettingsCenterApplyResult, apply_settings_center,
};
pub use startup_orchestrator::{
    ResolvedRuntimePaths, is_setup_completed, prepare_runtime_paths, resolve_config_path,
    resolve_runtime_paths, start_server_with_timeout, validate_config_path_strict,
};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum YhCoreError {
    #[error("Server error: {0}")]
    Server(String),
    #[error("Service error: {0}")]
    Service(String),
    #[error("Config error: {0}")]
    Config(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Other error: {0}")]
    Other(String),
}


impl From<anyhow::Error> for YhCoreError {
    fn from(err: anyhow::Error) -> Self {
        YhCoreError::Server(err.to_string())
    }
}
impl From<sea_orm::DbErr> for YhCoreError {
    fn from(err: sea_orm::DbErr) -> Self {
        YhCoreError::Server(err.to_string())
    }
}
impl From<String> for YhCoreError {
    fn from(err: String) -> Self {
        YhCoreError::Server(err)
    }
}
impl From<&str> for YhCoreError {
    fn from(err: &str) -> Self {
        YhCoreError::Server(err.to_string())
    }
}
pub type Result<T> = std::result::Result<T, YhCoreError>;
