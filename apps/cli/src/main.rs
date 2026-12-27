use fileuni_lib::{
    DEFAULT_SERVICE_LABEL, ManagedServiceCommandOptions, ProcessBootstrapOptions,
    ResetAdminByUsernameAction, ResetAdminTargetKind, RuntimeAction, RuntimeActionPreflight,
    ServerCore, ServiceAction, ServiceInstallLevel, bootstrap_process, default_config_path_hint,
    execute_managed_service_command, initialize_runtime, inspect_admin_reset_target,
    preflight_runtime_action, reset_admin_by_username, run_config_test_for_path,
};

#[cfg(all(feature = "allocator-mimalloc", feature = "allocator-jemalloc"))]
compile_error!(
    "Only one allocator feature can be enabled: allocator-mimalloc or allocator-jemalloc"
);

#[cfg(all(
    feature = "allocator-jemalloc",
    not(any(target_os = "linux", target_os = "macos", target_os = "freebsd"))
))]
compile_error!("allocator-jemalloc is supported only on linux/macos/freebsd for this project");

#[cfg(all(feature = "allocator-mimalloc", not(feature = "allocator-jemalloc")))]
#[global_allocator]
static GLOBAL_ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(all(
    feature = "allocator-jemalloc",
    not(feature = "allocator-mimalloc"),
    any(target_os = "linux", target_os = "macos", target_os = "freebsd")
))]
#[global_allocator]
static GLOBAL_ALLOCATOR: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

enum ConfigCli {
    Test,
}

enum BackupCli {
    Export(String),
    Import(String),
}

struct ResetAdminCli {
    user: Option<String>,
    password: Option<String>,
}

struct ServiceCli {
    action: ServiceAction,
    runtime_dir: Option<String>,
    label: Option<String>,
    user: Option<String>,
    level: ServiceInstallLevel,
    autostart: bool,
}

enum CliCommand {
    Run,
    Config(ConfigCli),
    Backup(BackupCli),
    ResetAdmin(ResetAdminCli),
    Service(ServiceCli),
}

impl CliCommand {
    fn name(&self) -> &'static str {
        match self {
            Self::Run => "run",
            Self::Config(_) => "config",
            Self::Backup(_) => "backup",
            Self::ResetAdmin(_) => "reset-admin",
            Self::Service(_) => "service",
        }
    }
}

struct Cli {
    runtime_dir: Option<String>,
    command: CliCommand,
}

fn exit_with_error(message: impl AsRef<str>) -> ! {
    eprintln!("Error: {}", message.as_ref());
    std::process::exit(1);
}

fn require_next_value(args: &[String], index: usize, flag: &str) -> String {
    if index + 1 >= args.len() {
        exit_with_error(format!("Missing value for {}", flag));
    }
    args[index + 1].clone()
}

fn assign_runtime_dir(slot: &mut Option<String>, value: &str, source_flag: &str) {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        exit_with_error(format!(
            "{} requires a non-empty directory path",
            source_flag
        ));
    }
    if let Some(existing) = slot.as_deref()
        && existing != trimmed
    {
        exit_with_error(format!(
            "Conflicting runtime directories were provided: '{}' vs '{}'",
            existing, trimmed
        ));
    }
    *slot = Some(trimmed.to_string());
}

fn parse_service_autostart(value: &str) -> bool {
    match value {
        "true" | "1" | "yes" => true,
        "false" | "0" | "no" => false,
        _ => exit_with_error(format!(
            "Invalid service autostart value '{}'. Supported: true|false",
            value
        )),
    }
}

fn set_command(slot: &mut Option<CliCommand>, command: CliCommand) {
    if let Some(existing) = slot {
        exit_with_error(format!(
            "Cannot combine {} with {}",
            existing.name(),
            command.name()
        ));
    }
    *slot = Some(command);
}

fn parse_config_subcommand(args: &[String], index: usize) -> ConfigCli {
    let action = require_next_value(args, index, "config <test>");
    match action.as_str() {
        "test" => ConfigCli::Test,
        _ => exit_with_error(format!(
            "Unknown config action '{}'. Supported: test",
            action
        )),
    }
}

fn parse_backup_subcommand(args: &[String], index: usize) -> BackupCli {
    let action = require_next_value(args, index, "backup <export|import>");
    let file = require_next_value(args, index + 1, &format!("backup {} <FILE>", action));
    match action.as_str() {
        "export" => BackupCli::Export(file),
        "import" => BackupCli::Import(file),
        _ => exit_with_error(format!(
            "Unknown backup action '{}'. Supported: export|import",
            action
        )),
    }
}

fn parse_reset_admin_subcommand(_args: &[String], _index: usize) -> ResetAdminCli {
    ResetAdminCli {
        user: None,
        password: None,
    }
}

fn parse_service_subcommand(args: &[String], index: usize) -> ServiceCli {
    let action = require_next_value(args, index, "service <ACTION>");
    let action = ServiceAction::parse(&action)
        .unwrap_or_else(|_| exit_with_error(format!("Invalid service action '{}'", action)));
    ServiceCli {
        action,
        runtime_dir: None,
        label: None,
        user: None,
        level: ServiceInstallLevel::System,
        autostart: true,
    }
}

fn extract_runtime_dir_from_args() -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    let is_service_install = args
        .windows(2)
        .any(|pair| pair[0] == "service" && pair[1] == "install");
    let mut runtime_dir: Option<String> = None;
    let mut i = 1usize;

    while i < args.len() {
        match args[i].as_str() {
            "--service-workdir" if is_service_install && i + 1 < args.len() => {
                runtime_dir = Some(args[i + 1].clone());
                i += 1;
            }
            "-R" | "--runtime-dir" if i + 1 < args.len() => {
                runtime_dir = Some(args[i + 1].clone());
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }

    runtime_dir
}

fn resolve_allocator_config_path_hint() -> Option<String> {
    default_config_path_hint(extract_runtime_dir_from_args().as_deref()).ok()
}

fn exit_with_runtime_resolution_error(command: &CliCommand, error: String) -> ! {
    eprintln!("Error: {}", error);
    match command {
        CliCommand::Service(ServiceCli {
            action: ServiceAction::Install,
            ..
        }) => {
            eprintln!(
                "Tip: `service install` requires a valid `--runtime-dir <DIR>` and completed setup."
            );
        }
        _ => {
            eprintln!("Tip: Use `-R <DIR>` to specify the runtime directory.");
        }
    }
    if error.contains("missing config file") {
        eprintln!("Tip: Start FileUni once and it will create `config.toml` automatically.");
    }
    std::process::exit(1);
}

async fn preflight_or_exit(
    action: RuntimeAction,
    runtime_dir: Option<&str>,
    command: &CliCommand,
) -> RuntimeActionPreflight {
    match preflight_runtime_action(action, runtime_dir).await {
        Ok(preflight) => preflight,
        Err(error) => exit_with_runtime_resolution_error(command, error),
    }
}

fn read_prompt_line(prompt: &str) -> String {
    use std::io::{self, Write};

    print!("{}", prompt);
    io::stdout()
        .flush()
        .unwrap_or_else(|e| exit_with_error(format!("Failed to flush stdout: {}", e)));
    let mut buf = String::new();
    io::stdin()
        .read_line(&mut buf)
        .unwrap_or_else(|e| exit_with_error(format!("Failed to read input: {}", e)));
    buf.trim().to_string()
}

fn confirm_prompt(prompt: &str) -> bool {
    loop {
        let answer = read_prompt_line(prompt);
        match answer.trim().to_ascii_lowercase().as_str() {
            "y" | "yes" => return true,
            "n" | "no" => return false,
            _ => {
                println!("Please answer yes or no.");
            }
        }
    }
}

fn fill_reset_admin_inputs(command: &mut ResetAdminCli) {
    if command.user.is_none() {
        let username = read_prompt_line("Username: ");
        if username.is_empty() {
            exit_with_error("Username cannot be empty");
        }
        command.user = Some(username);
    }

    if command.password.is_none() {
        let password = read_prompt_line("Password: ");
        if password.is_empty() {
            exit_with_error("Password cannot be empty");
        }
        command.password = Some(password);
    }
}

fn print_runtime_initialized_banner(outcome: &fileuni_lib::RuntimeInitializationOutcome) {
    println!("FileUni initialized successfully.");
    println!("Config created at {}", outcome.config_path);
    match (&outcome.admin_username, &outcome.admin_password) {
        (Some(username), Some(password)) => {
            println!("Admin username: {}", username);
            println!("Admin password: {}", password);
        }
        (Some(username), None) => {
            println!("First admin username: {}", username);
        }
        _ => {}
    }
}

impl Cli {
    fn parse() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let mut runtime_dir: Option<String> = None;
        let mut command: Option<CliCommand> = None;

        let mut i = 1usize;
        while i < args.len() {
            match args[i].as_str() {
                "-R" | "--runtime-dir" => {
                    let value = require_next_value(&args, i, &args[i]);
                    assign_runtime_dir(&mut runtime_dir, &value, &args[i]);
                    i += 1;
                }
                "config" => {
                    let subcommand = parse_config_subcommand(&args, i);
                    set_command(&mut command, CliCommand::Config(subcommand));
                    i += 1;
                }
                "backup" => {
                    let subcommand = parse_backup_subcommand(&args, i);
                    set_command(&mut command, CliCommand::Backup(subcommand));
                    i += 2;
                }
                "reset-admin" => {
                    let subcommand = parse_reset_admin_subcommand(&args, i);
                    set_command(&mut command, CliCommand::ResetAdmin(subcommand));
                }
                "service" => {
                    let subcommand = parse_service_subcommand(&args, i);
                    set_command(&mut command, CliCommand::Service(subcommand));
                    i += 1;
                }
                "--service-workdir" => {
                    let value = require_next_value(&args, i, &args[i]);
                    let Some(CliCommand::Service(service)) = command.as_mut() else {
                        exit_with_error(
                            "--service-workdir is a deprecated alias of `--runtime-dir` and requires `service install` after the command.",
                        );
                    };
                    assign_runtime_dir(&mut service.runtime_dir, &value, &args[i]);
                    i += 1;
                }
                "--service-label" => {
                    let value = require_next_value(&args, i, &args[i]);
                    let Some(CliCommand::Service(service)) = command.as_mut() else {
                        exit_with_error(
                            "--service-label requires `service <ACTION>` and must appear after it.",
                        );
                    };
                    service.label = Some(value);
                    i += 1;
                }
                "--service-user" => {
                    let value = require_next_value(&args, i, &args[i]);
                    let Some(CliCommand::Service(service)) = command.as_mut() else {
                        exit_with_error(
                            "--service-user requires `service <ACTION>` and must appear after it.",
                        );
                    };
                    service.user = Some(value);
                    i += 1;
                }
                "--service-level" => {
                    let value = require_next_value(&args, i, &args[i]);
                    let Some(CliCommand::Service(service)) = command.as_mut() else {
                        exit_with_error(
                            "--service-level requires `service <ACTION>` and must appear after it.",
                        );
                    };
                    service.level = ServiceInstallLevel::parse(&value).unwrap_or_else(|_| {
                        exit_with_error(format!("Invalid service level '{}'", value))
                    });
                    i += 1;
                }
                "--service-autostart" => {
                    let value = require_next_value(&args, i, &args[i]);
                    let Some(CliCommand::Service(service)) = command.as_mut() else {
                        exit_with_error(
                            "--service-autostart requires `service <ACTION>` and must appear after it.",
                        );
                    };
                    service.autostart = parse_service_autostart(&value);
                    i += 1;
                }
                "--user" => {
                    let value = require_next_value(&args, i, &args[i]);
                    let Some(CliCommand::ResetAdmin(reset_admin)) = command.as_mut() else {
                        exit_with_error("--user requires `reset-admin` and must appear after it.");
                    };
                    reset_admin.user = Some(value);
                    i += 1;
                }
                "--password" => {
                    let value = require_next_value(&args, i, &args[i]);
                    let Some(CliCommand::ResetAdmin(reset_admin)) = command.as_mut() else {
                        exit_with_error(
                            "--password requires `reset-admin` and must appear after it.",
                        );
                    };
                    reset_admin.password = Some(value);
                    i += 1;
                }
                "-h" | "--help" => print_help(),
                _ => exit_with_error(format!("Unsupported argument '{}'", args[i])),
            }
            i += 1;
        }

        let cli = Self {
            runtime_dir,
            command: command.unwrap_or(CliCommand::Run),
        };
        cli.validate();
        cli
    }

    fn validate(&self) {
        if let CliCommand::Service(service) = &self.command {
            if let (Some(global_runtime_dir), Some(service_runtime_dir)) =
                (self.runtime_dir.as_deref(), service.runtime_dir.as_deref())
                && global_runtime_dir != service_runtime_dir
            {
                exit_with_error(format!(
                    "Conflicting runtime directories were provided: '{}' vs '{}'",
                    global_runtime_dir, service_runtime_dir
                ));
            }

            match service.action {
                ServiceAction::Install => {
                    if self.runtime_dir.is_none() && service.runtime_dir.is_none() {
                        exit_with_error("`service install` requires `--runtime-dir <DIR>`.");
                    }
                }
                _ => {
                    if self.runtime_dir.is_some() || service.runtime_dir.is_some() {
                        exit_with_error(
                            "Service management commands other than `service install` do not accept a runtime directory flag.",
                        );
                    }
                }
            }
        }
    }

    fn effective_service_install_runtime_dir(&self) -> Option<&str> {
        match &self.command {
            CliCommand::Service(service) if matches!(service.action, ServiceAction::Install) => {
                service
                    .runtime_dir
                    .as_deref()
                    .or(self.runtime_dir.as_deref())
            }
            _ => None,
        }
    }

    fn runtime_dir_for_action(&self) -> Option<&str> {
        match &self.command {
            CliCommand::Service(service) if matches!(service.action, ServiceAction::Install) => {
                self.effective_service_install_runtime_dir()
            }
            CliCommand::Service(_) => None,
            _ => self.runtime_dir.as_deref(),
        }
    }

    fn runtime_action(&self) -> Option<RuntimeAction> {
        match &self.command {
            CliCommand::Run => Some(RuntimeAction::Run),
            CliCommand::Config(ConfigCli::Test) => Some(RuntimeAction::ConfigTest),
            CliCommand::Backup(_) => Some(RuntimeAction::Backup),
            CliCommand::ResetAdmin(_) => None,
            CliCommand::Service(service) if matches!(service.action, ServiceAction::Install) => {
                Some(RuntimeAction::ServiceInstall)
            }
            CliCommand::Service(_) => None,
        }
    }

    fn build_service_command_request(&self) -> Option<ManagedServiceCommandOptions<'_>> {
        let CliCommand::Service(service) = &self.command else {
            return None;
        };

        Some(ManagedServiceCommandOptions {
            action: service.action,
            runtime_dir: self.effective_service_install_runtime_dir(),
            service_label: service.label.as_deref(),
            service_user: service.user.as_deref(),
            service_level: service.level,
            service_autostart: service.autostart,
            service_working_dir: None,
        })
    }
}

fn print_help() -> ! {
    println!("FileUni - Modular high-performance system based on Rust + Axum");
    println!("\nUsage:");
    println!("  fileuni [-R <DIR>]");
    println!("  fileuni [-R <DIR>] config test");
    println!("  fileuni [-R <DIR>] backup export <FILE>");
    println!("  fileuni [-R <DIR>] backup import <FILE>");
    println!("  fileuni [-R <DIR>] reset-admin [--user <USER>] [--password <PASSWORD>]");
    println!("  fileuni service install --runtime-dir <DIR> [SERVICE OPTIONS]");
    println!("  fileuni service <uninstall|start|stop|status|restart> [SERVICE OPTIONS]");
    println!("\nOptions:");
    println!("  -R, --runtime-dir <DIR>        Set the runtime directory");
    println!("  -h, --help                     Print help");
    println!("\nConfig Commands:");
    println!("  config test                    Test configuration file and exit");
    println!("\nBackup Commands:");
    println!("  backup export <FILE>           Export system backup to FILE (.tar.gz)");
    println!("  backup import <FILE>           Import system backup from FILE (.tar.gz)");
    println!("\nAdmin Commands:");
    println!("  reset-admin                    Create or reset an administrator account");
    println!("    --user <USER>                Target username");
    println!("    --password <PASSWORD>        Target password");
    println!("\nService Options:");
    println!(
        "  --service-workdir <DIR>        Deprecated alias of `--runtime-dir` for `service install`"
    );
    println!(
        "  --service-label <LABEL>        Service label (default: {})",
        DEFAULT_SERVICE_LABEL
    );
    println!("  --service-user <USER>          Service run user (install only, system-level only)");
    println!("  --service-level <LEVEL>        Service level: system|user (default: system)");
    println!(
        "  --service-autostart <B>        Service autostart at boot: true|false (default: true)"
    );
    println!("\nRules:");
    println!("  - `service install` must use `--runtime-dir <DIR>`");
    println!("  - `--service-workdir <DIR>` remains accepted as a deprecated alias");
    println!("  - Other `service` actions do not accept runtime directory flags");
    std::process::exit(0);
}

#[tokio::main]
async fn main() {
    let config_path_hint = resolve_allocator_config_path_hint();
    match bootstrap_process(ProcessBootstrapOptions {
        allocator_config_path_hint: config_path_hint.as_deref(),
        allocator_app_dir: None,
        sync_frontend_openapi_in_dev: true,
    })
    .await
    {
        Ok(outcome) => {
            if let Some(warning) = outcome.allocator_warning {
                eprintln!("WARN: allocator tuning configuration skipped: {}", warning);
            }
        }
        Err(err) => {
            eprintln!("{}", err);
            std::process::exit(1);
        }
    }

    let mut cli = Cli::parse();

    if let CliCommand::ResetAdmin(command) = &mut cli.command {
        let reset_runtime_dir = cli.runtime_dir.clone();
        fill_reset_admin_inputs(command);
        let username = command
            .user
            .as_deref()
            .unwrap_or_else(|| exit_with_error("Username cannot be empty"));
        let password = command
            .password
            .as_deref()
            .unwrap_or_else(|| exit_with_error("Password cannot be empty"));

        let initialized = initialize_runtime(reset_runtime_dir.as_deref())
            .await
            .unwrap_or_else(|e| exit_with_error(e.to_string()));
        if initialized.config_created {
            print_runtime_initialized_banner(&initialized);
        }

        let target = inspect_admin_reset_target(&initialized.config_path, username)
            .await
            .unwrap_or_else(|e| exit_with_error(e.to_string()));
        match target.kind {
            ResetAdminTargetKind::Missing => {
                println!(
                    "User '{}' does not exist. A new administrator account will be created.",
                    target.username
                );
            }
            ResetAdminTargetKind::ExistingAdmin => {
                println!(
                    "User '{}' is already an administrator. The password will be updated.",
                    target.username
                );
            }
            ResetAdminTargetKind::ExistingUser => {
                println!(
                    "User '{}' already exists. Continuing will promote the user to administrator and update the password.",
                    target.username
                );
                if !confirm_prompt("Continue? [yes/no]: ") {
                    println!("Cancelled.");
                    std::process::exit(0);
                }
            }
        }

        let outcome = reset_admin_by_username(&initialized.config_path, username, password)
            .await
            .unwrap_or_else(|e| exit_with_error(e.to_string()));
        match outcome.action {
            ResetAdminByUsernameAction::CreatedAdmin => {
                println!("Administrator '{}' created successfully.", outcome.username);
            }
            ResetAdminByUsernameAction::ResetExistingAdmin => {
                println!(
                    "Administrator '{}' password updated successfully.",
                    outcome.username
                );
            }
            ResetAdminByUsernameAction::PromotedExistingUser => {
                println!(
                    "User '{}' promoted to administrator and password updated successfully.",
                    outcome.username
                );
            }
        }
        std::process::exit(0);
    }

    if matches!(cli.command, CliCommand::Run) {
        let outcome = initialize_runtime(cli.runtime_dir_for_action())
            .await
            .unwrap_or_else(|e| exit_with_error(e.to_string()));
        if outcome.config_created {
            print_runtime_initialized_banner(&outcome);
        }
    }

    let runtime_action = cli.runtime_action();
    let action_preflight = match runtime_action {
        Some(action) => {
            Some(preflight_or_exit(action, cli.runtime_dir_for_action(), &cli.command).await)
        }
        None => None,
    };

    if action_preflight
        .as_ref()
        .is_some_and(|preflight| preflight.requires_initialization)
    {
        exit_with_error("Runtime initialization is required before this operation can continue.");
    }

    if let Some(options) = cli.build_service_command_request() {
        match execute_managed_service_command(options).await {
            Ok(message) => {
                println!("{}", message);
                std::process::exit(0);
            }
            Err(message) => {
                eprintln!("{}", message);
                std::process::exit(1);
            }
        }
    }

    let config_path = match action_preflight {
        Some(preflight) if preflight.can_continue() => preflight.context.config_path,
        Some(_) => exit_with_error(
            "Runtime initialization is required before this operation can continue.",
        ),
        None => exit_with_error("Runtime directory is required for this operation."),
    };

    match cli.command {
        CliCommand::Run => {
            println!("Starting FileUni server...");
            let server = ServerCore::new(&config_path);
            if let Err(e) = server.start().await {
                exit_with_error(format!("Failed to start server: {}", e));
            }
        }
        CliCommand::Config(ConfigCli::Test) => match run_config_test_for_path(&config_path).await {
            Ok(_) => {
                println!("Configuration test passed");
                println!(
                    "Note: Some configuration changes require a server restart to take effect."
                );
                std::process::exit(0);
            }
            Err(e) => exit_with_error(format!("Configuration test failed: {}", e)),
        },
        CliCommand::Backup(BackupCli::Export(export_path)) => {
            match fileuni_lib::export_backup(&config_path, &export_path).await {
                Ok(_) => std::process::exit(0),
                Err(e) => exit_with_error(format!("Backup export failed: {}", e)),
            }
        }
        CliCommand::Backup(BackupCli::Import(import_path)) => {
            match fileuni_lib::import_backup(&config_path, &import_path).await {
                Ok(_) => std::process::exit(0),
                Err(e) => exit_with_error(format!("Backup import failed: {}", e)),
            }
        }
        CliCommand::ResetAdmin(_) => unreachable!(),
        CliCommand::Service(_) => unreachable!(),
    }
}
