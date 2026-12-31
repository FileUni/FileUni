use crate::{
    InstallationStatusPayload, ResolvedRuntimePaths, ServiceAction, ServiceCommandOptions,
    ServiceInstallLevel, build_runtime_dir_payload, execute_service_command, prepare_runtime_paths,
    resolve_runtime_paths,
};

pub const DEFAULT_SERVICE_LABEL: &str = "io.fileuni.server";

pub type RuntimeContext = InstallationStatusPayload;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeAction {
    Run,
    ConfigTest,
    Backup,
    ServiceInstall,
    ServiceStart,
    ConfigAccess,
    ConfigReload,
    SettingsCenter,
}

#[derive(Debug, Clone)]
pub struct RuntimeActionPreflight {
    pub context: RuntimeContext,
    pub requires_initialization: bool,
}

impl RuntimeActionPreflight {
    pub fn can_continue(&self) -> bool {
        !self.requires_initialization
    }
}

#[derive(Debug, Clone)]
pub struct SettingsCenterSession {
    runtime_dir: String,
}

impl SettingsCenterSession {
    pub async fn prepare(runtime_dir: Option<&str>) -> std::result::Result<Self, String> {
        let context = prepare_runtime_context(runtime_dir, true).await?;
        Ok(Self {
            runtime_dir: context.runtime_dir,
        })
    }

    pub async fn context(&self) -> std::result::Result<RuntimeContext, String> {
        prepare_runtime_context(Some(&self.runtime_dir), true).await
    }

    pub async fn ready_context(&self) -> std::result::Result<RuntimeContext, String> {
        require_initialized_runtime_context(Some(&self.runtime_dir), true).await
    }

    pub async fn is_completed(&self) -> std::result::Result<bool, String> {
        let context = self.context().await?;
        Ok(context.config_exists)
    }
}

pub struct ManagedServiceCommandOptions<'a> {
    pub action: ServiceAction,
    pub runtime_dir: Option<&'a str>,
    pub service_label: Option<&'a str>,
    pub service_user: Option<&'a str>,
    pub service_level: ServiceInstallLevel,
    pub service_autostart: bool,
    pub service_working_dir: Option<&'a str>,
}

fn build_runtime_context(paths: ResolvedRuntimePaths) -> RuntimeContext {
    let config_exists = std::path::Path::new(&paths.config_path).is_file();

    RuntimeContext {
        runtime_dir: paths.runtime_dir,
        config_path: paths.config_path,
        config_exists,
    }
}

pub fn default_config_path_hint(runtime_dir: Option<&str>) -> std::result::Result<String, String> {
    let runtime_dir = yh_config_infra::utils::resolve_runtime_dir(runtime_dir)?;
    Ok(yh_config_infra::utils::path_to_string(
        runtime_dir.join(yh_config_infra::DEFAULT_CONFIG_FILE),
    ))
}

pub fn inspect_runtime_context(runtime_dir: &str) -> std::result::Result<RuntimeContext, String> {
    let payload = build_runtime_dir_payload(runtime_dir)?;
    let requested_config_path =
        std::path::Path::new(&payload.runtime_dir).join(yh_config_infra::DEFAULT_CONFIG_FILE);
    let config_path = yh_config_infra::format::resolve_config_path(&requested_config_path)?;
    let config_exists = config_path.is_file();

    Ok(RuntimeContext {
        runtime_dir: payload.runtime_dir,
        config_path: yh_config_infra::utils::path_to_string(&config_path),
        config_exists,
    })
}

pub async fn prepare_runtime_context(
    runtime_dir: Option<&str>,
    auto_create: bool,
) -> std::result::Result<RuntimeContext, String> {
    prepare_runtime_paths(runtime_dir, auto_create)
        .await
        .map(build_runtime_context)
}

pub async fn resolve_ready_runtime_context(
    runtime_dir: Option<&str>,
    auto_create: bool,
) -> std::result::Result<RuntimeContext, String> {
    resolve_runtime_paths(runtime_dir, auto_create)
        .await
        .map(build_runtime_context)
}

pub async fn require_initialized_runtime_context(
    runtime_dir: Option<&str>,
    auto_create: bool,
) -> std::result::Result<RuntimeContext, String> {
    let context = prepare_runtime_context(runtime_dir, auto_create).await?;
    if !context.config_exists {
        return Err(format!(
            "RUNTIME_INIT_REQUIRED: missing config file: {}",
            context.config_path,
        ));
    }

    resolve_ready_runtime_context(Some(&context.runtime_dir), false).await
}

pub async fn require_setup_completed_context(
    runtime_dir: Option<&str>,
    auto_create: bool,
) -> std::result::Result<RuntimeContext, String> {
    let context = prepare_runtime_context(runtime_dir, auto_create).await?;
    if !context.config_exists {
        return Err(format!(
            "RUNTIME_INIT_REQUIRED: missing config file: {}",
            context.config_path
        ));
    }

    resolve_ready_runtime_context(Some(&context.runtime_dir), false).await
}

pub async fn preflight_runtime_action(
    action: RuntimeAction,
    runtime_dir: Option<&str>,
) -> std::result::Result<RuntimeActionPreflight, String> {
    let context = prepare_runtime_context(runtime_dir, true).await?;
    let requires_setup_completed = matches!(
        action,
        RuntimeAction::Run
            | RuntimeAction::ConfigTest
            | RuntimeAction::Backup
            | RuntimeAction::ServiceInstall
            | RuntimeAction::ServiceStart
    );

    if requires_setup_completed && !context.config_exists {
        return Ok(RuntimeActionPreflight {
            context,
            requires_initialization: true,
        });
    }

    let context = if matches!(
        action,
        RuntimeAction::Run
            | RuntimeAction::ConfigTest
            | RuntimeAction::Backup
            | RuntimeAction::ServiceInstall
            | RuntimeAction::ServiceStart
            | RuntimeAction::ConfigAccess
            | RuntimeAction::ConfigReload
    ) {
        resolve_ready_runtime_context(Some(&context.runtime_dir), false).await?
    } else {
        context
    };

    Ok(RuntimeActionPreflight {
        context,
        requires_initialization: false,
    })
}

fn map_service_install_error(error: String) -> String {
    if error.starts_with("RUNTIME_INIT_REQUIRED:") {
        return "Runtime initialization is incomplete. Start FileUni once to create the configuration before installing the service."
            .to_string();
    }

    format!("Invalid configuration for service installation: {}", error)
}

pub async fn execute_managed_service_command(
    options: ManagedServiceCommandOptions<'_>,
) -> std::result::Result<String, String> {
    let runtime_dir = match options.action {
        ServiceAction::Install => {
            let runtime_dir = options
                .runtime_dir
                .ok_or_else(|| "Install requires a runtime directory".to_string())?;
            let context = require_setup_completed_context(Some(runtime_dir), true)
                .await
                .map_err(map_service_install_error)?;
            Some(context.runtime_dir)
        }
        _ => None,
    };

    execute_service_command(ServiceCommandOptions {
        action: options.action,
        runtime_dir,
        service_label: Some(
            options
                .service_label
                .unwrap_or(DEFAULT_SERVICE_LABEL)
                .to_string(),
        ),
        service_user: options.service_user.map(str::to_string),
        service_level: options.service_level,
        service_autostart: options.service_autostart,
        service_working_dir: options.service_working_dir.map(str::to_string),
    })
    .await
}
