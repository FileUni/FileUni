use serde::Serialize;
use service_manager::{
    ServiceInstallCtx, ServiceLabel, ServiceLevel, ServiceManager as SM, ServiceStartCtx,
    ServiceStatusCtx, ServiceStopCtx, ServiceUninstallCtx,
};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};


#[derive(Debug, Clone, Copy)]
pub enum ServiceAction {
    Install,
    Uninstall,
    Start,
    Stop,
    Status,
    Restart,
}

impl ServiceAction {

    pub fn parse(input: &str) -> crate::Result<Self> {
        match input {
            "install" => Ok(Self::Install),
            "uninstall" => Ok(Self::Uninstall),
            "start" => Ok(Self::Start),
            "stop" => Ok(Self::Stop),
            "status" => Ok(Self::Status),
            "restart" => Ok(Self::Restart),
            _ => Err(crate::YhCoreError::Service(format!(
                "Unknown service action: {}. Supported: install|uninstall|start|stop|status|restart",
                input
            ))),
        }
    }
}


#[derive(Debug, Clone, Copy)]
pub enum ServiceInstallLevel {
    System,
    User,
}

impl ServiceInstallLevel {

    pub fn parse(input: &str) -> crate::Result<Self> {
        match input {
            "system" => Ok(Self::System),
            "user" => Ok(Self::User),
            _ => Err(crate::YhCoreError::Service(format!(
                "Unknown service level: {}. Supported: system|user",
                input
            ))),
        }
    }
}

pub struct ServiceExecuteOptions<'a> {
    pub action: ServiceAction,
    pub runtime_dir: Option<&'a str>,
    pub label: Option<&'a str>,
    pub user: Option<&'a str>,
    pub level: ServiceInstallLevel,
    pub autostart: bool,
    pub working_dir: Option<&'a str>,
}


pub struct ServiceController;

#[derive(Serialize)]
struct FakeServiceRecord {
    action: &'static str,
    runtime_dir: Option<String>,
    label: String,
    user: Option<String>,
    level: &'static str,
    autostart: bool,
    working_dir: Option<String>,
    program: Option<String>,
    args: Vec<String>,
}

impl ServiceController {

    pub async fn execute(options: ServiceExecuteOptions<'_>) -> crate::Result<String> {
        let resolved_runtime_dir =
            if matches!(options.action, ServiceAction::Install) || options.runtime_dir.is_some() {
                let runtime_dir = yh_config_infra::utils::resolve_runtime_dir(options.runtime_dir)
                    .map_err(crate::YhCoreError::Service)?;
                Some(Self::normalize_directory_path(runtime_dir)?)
            } else {
                None
            };

        let service_label = if let Some(label) = options.label {
            label.parse::<ServiceLabel>().map_err(|e| {
                crate::YhCoreError::Service(format!("Parse service label failed: {}", e))
            })?
        } else {
            return Err(crate::YhCoreError::Service(
                "Service identifier (label) is required. Use --service-label or let the caller provide a default label.".to_string(),
            ));
        };

        if let Some(record_path) = std::env::var_os("FILEUNI_TEST_FAKE_SERVICE_MANAGER_RECORD") {
            return Self::execute_fake(
                options,
                resolved_runtime_dir.as_deref(),
                &service_label.to_string(),
                Path::new(&record_path),
            );
        }

        let mut manager = <dyn SM>::native().map_err(|e| {
            crate::YhCoreError::Service(format!("Create service manager failed: {}", e))
        })?;

        manager
            .set_level(Self::to_service_level(&options.level))
            .map_err(|e| crate::YhCoreError::Service(format!("Set service level failed: {}", e)))?;

        match options.action {
            ServiceAction::Install => {
                let runtime_dir = resolved_runtime_dir.ok_or_else(|| {
                    crate::YhCoreError::Service(
                        "Install requires a valid runtime directory".to_string(),
                    )
                })?;
                let program = Self::current_program_path()?;
                let workdir =
                    Self::build_workdir(options.working_dir, Some(runtime_dir.as_path()))?;
                let label_for_msg = service_label.to_string();
                let install_ctx = ServiceInstallCtx {
                    label: service_label,
                    program,
                    args: Self::build_install_args(&runtime_dir),
                    contents: None,
                    username: options.user.map(|s| s.to_string()),
                    working_directory: Some(workdir),
                    environment: None,
                    autostart: options.autostart,
                    disable_restart_on_failure: false,
                };
                manager
                    .install(install_ctx)
                    .map_err(|e| crate::YhCoreError::Service(format!("Install failed: {}", e)))?;
                Ok(format!("Service installed: {}", label_for_msg))
            }
            ServiceAction::Uninstall => {
                let label_for_msg = service_label.to_string();
                manager
                    .uninstall(ServiceUninstallCtx {
                        label: service_label,
                    })
                    .map_err(|e| crate::YhCoreError::Service(format!("Uninstall failed: {}", e)))?;
                Ok(format!("Service uninstalled: {}", label_for_msg))
            }
            ServiceAction::Start => {
                let label_for_msg = service_label.to_string();
                manager
                    .start(ServiceStartCtx {
                        label: service_label,
                    })
                    .map_err(|e| crate::YhCoreError::Service(format!("Start failed: {}", e)))?;
                Ok(format!("Service started: {}", label_for_msg))
            }
            ServiceAction::Stop => {
                let label_for_msg = service_label.to_string();
                manager
                    .stop(ServiceStopCtx {
                        label: service_label,
                    })
                    .map_err(|e| crate::YhCoreError::Service(format!("Stop failed: {}", e)))?;
                Ok(format!("Service stopped: {}", label_for_msg))
            }
            ServiceAction::Status => {
                let label_for_msg = service_label.to_string();
                let status = manager
                    .status(ServiceStatusCtx {
                        label: service_label,
                    })
                    .map_err(|e| {
                        crate::YhCoreError::Service(format!("Status query failed: {}", e))
                    })?;
                Ok(format!(
                    "Service status for {}: {:?}",
                    label_for_msg, status
                ))
            }
            ServiceAction::Restart => {
                let label_for_msg = service_label.to_string();
                let stop_label = label_for_msg.parse::<ServiceLabel>().map_err(|e| {
                    crate::YhCoreError::Service(format!("Parse service label failed: {}", e))
                })?;
                let start_label = label_for_msg.parse::<ServiceLabel>().map_err(|e| {
                    crate::YhCoreError::Service(format!("Parse service label failed: {}", e))
                })?;
                manager
                    .stop(ServiceStopCtx { label: stop_label })
                    .map_err(|e| {
                        crate::YhCoreError::Service(format!("Restart stop failed: {}", e))
                    })?;
                manager
                    .start(ServiceStartCtx { label: start_label })
                    .map_err(|e| {
                        crate::YhCoreError::Service(format!("Restart start failed: {}", e))
                    })?;
                Ok(format!("Service restarted: {}", label_for_msg))
            }
        }
    }

    fn build_install_args(runtime_dir: &Path) -> Vec<OsString> {
        vec![
            OsString::from("--runtime-dir"),
            runtime_dir.as_os_str().to_os_string(),
        ]
    }

    fn normalize_directory_path(path: PathBuf) -> crate::Result<PathBuf> {
        let absolute = if path.is_absolute() {
            path
        } else {
            let current_dir = std::env::current_dir().map_err(crate::YhCoreError::Io)?;
            current_dir.join(path)
        };
        if absolute.exists() {
            let canonical = std::fs::canonicalize(&absolute).map_err(crate::YhCoreError::Io)?;
            Ok(PathBuf::from(yh_config_infra::utils::path_to_string(
                &canonical,
            )))
        } else {
            Ok(absolute)
        }
    }


    fn to_service_level(level: &ServiceInstallLevel) -> ServiceLevel {
        match level {
            ServiceInstallLevel::System => ServiceLevel::System,
            ServiceInstallLevel::User => ServiceLevel::User,
        }
    }


    fn current_program_path() -> crate::Result<PathBuf> {
        std::env::current_exe().map_err(crate::YhCoreError::Io)
    }


    fn build_workdir(raw: Option<&str>, runtime_dir: Option<&Path>) -> crate::Result<PathBuf> {
        if let Some(value) = raw {
            return Ok(PathBuf::from(value));
        }
        if let Some(runtime_dir) = runtime_dir {
            return Ok(runtime_dir.to_path_buf());
        }
        std::env::current_dir().map_err(crate::YhCoreError::Io)
    }

    fn execute_fake(
        options: ServiceExecuteOptions<'_>,
        runtime_dir: Option<&Path>,
        label: &str,
        record_path: &Path,
    ) -> crate::Result<String> {
        let (program, args, workdir) = if matches!(options.action, ServiceAction::Install) {
            let runtime_dir = runtime_dir.ok_or_else(|| {
                crate::YhCoreError::Service(
                    "Install requires a valid runtime directory".to_string(),
                )
            })?;
            let program = Self::current_program_path()?;
            let args = Self::build_install_args(runtime_dir)
                .into_iter()
                .map(|value| value.to_string_lossy().to_string())
                .collect::<Vec<_>>();
            let workdir = Self::build_workdir(options.working_dir, Some(runtime_dir))?;
            (Some(program), args, Some(workdir))
        } else {
            (None, Vec::new(), None)
        };

        let record = FakeServiceRecord {
            action: Self::action_name(options.action),
            runtime_dir: runtime_dir.map(yh_config_infra::utils::path_to_string),
            label: label.to_string(),
            user: options.user.map(str::to_string),
            level: Self::level_name(options.level),
            autostart: options.autostart,
            working_dir: workdir.as_ref().map(yh_config_infra::utils::path_to_string),
            program: program.as_ref().map(yh_config_infra::utils::path_to_string),
            args,
        };

        if let Some(parent) = record_path.parent() {
            std::fs::create_dir_all(parent).map_err(crate::YhCoreError::Io)?;
        }
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(record_path)
            .map_err(crate::YhCoreError::Io)?;
        let payload = serde_json::to_vec_pretty(&record).map_err(|e| {
            crate::YhCoreError::Service(format!("Serialize fake service record failed: {}", e))
        })?;
        file.write_all(&payload).map_err(crate::YhCoreError::Io)?;
        file.write_all(b"\n").map_err(crate::YhCoreError::Io)?;

        let message = match options.action {
            ServiceAction::Install => format!("Service installed: {}", label),
            ServiceAction::Uninstall => format!("Service uninstalled: {}", label),
            ServiceAction::Start => format!("Service started: {}", label),
            ServiceAction::Stop => format!("Service stopped: {}", label),
            ServiceAction::Status => format!("Service status for {}: Stopped", label),
            ServiceAction::Restart => format!("Service restarted: {}", label),
        };

        Ok(message)
    }

    const fn action_name(action: ServiceAction) -> &'static str {
        match action {
            ServiceAction::Install => "install",
            ServiceAction::Uninstall => "uninstall",
            ServiceAction::Start => "start",
            ServiceAction::Stop => "stop",
            ServiceAction::Status => "status",
            ServiceAction::Restart => "restart",
        }
    }

    const fn level_name(level: ServiceInstallLevel) -> &'static str {
        match level {
            ServiceInstallLevel::System => "system",
            ServiceInstallLevel::User => "user",
        }
    }
}
