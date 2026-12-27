#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

fn main() {
    let app_dir = std::env::current_exe().ok().and_then(|path| {
        path.parent()
            .map(|parent| parent.to_string_lossy().to_string())
    });
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(err) => {
            eprintln!("ERROR: Failed to initialize async runtime: {}", err);
            return;
        }
    };
    match runtime.block_on(fileuni_lib::bootstrap_process(
        fileuni_lib::ProcessBootstrapOptions {
            allocator_config_path_hint: None,
            allocator_app_dir: app_dir.as_deref(),
            sync_frontend_openapi_in_dev: true,
        },
    )) {
        Ok(outcome) => {
            if let Some(warning) = outcome.allocator_warning {
                eprintln!("WARN: allocator tuning configuration skipped: {}", warning);
            }
        }
        Err(err) => {
            eprintln!("ERROR: {}", err);
            return;
        }
    }
    fileuni_gui::run();
}
