pub use crate::service_mgmt::{ServiceAction, ServiceInstallLevel};
use crate::service_mgmt::{ServiceController, ServiceExecuteOptions};

pub struct ServiceCommandOptions {
    pub action: ServiceAction,
    pub runtime_dir: Option<String>,
    pub service_label: Option<String>,
    pub service_user: Option<String>,
    pub service_level: ServiceInstallLevel,
    pub service_autostart: bool,
    pub service_working_dir: Option<String>,
}

pub async fn execute_service_command(options: ServiceCommandOptions) -> Result<String, String> {
    let exec_options = ServiceExecuteOptions {
        action: options.action,
        runtime_dir: options.runtime_dir.as_deref(),
        label: options.service_label.as_deref(),
        user: options.service_user.as_deref(),
        level: options.service_level,
        autostart: options.service_autostart,
        working_dir: options.service_working_dir.as_deref(),
    };
    ServiceController::execute(exec_options)
        .await
        .map_err(|e| e.to_string())
}
