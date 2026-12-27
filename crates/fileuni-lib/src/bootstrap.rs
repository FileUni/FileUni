use crate::configure_allocator_env_from_config;

pub struct ProcessBootstrapOptions<'a> {
    pub allocator_config_path_hint: Option<&'a str>,
    pub allocator_app_dir: Option<&'a str>,
    pub sync_frontend_openapi_in_dev: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ProcessBootstrapOutcome {
    pub allocator_warning: Option<String>,
}

pub async fn bootstrap_process(
    options: ProcessBootstrapOptions<'_>,
) -> std::result::Result<ProcessBootstrapOutcome, String> {
    let allocator_warning = configure_allocator_env_from_config(
        options.allocator_config_path_hint,
        options.allocator_app_dir,
    )
    .err();

    yh_rust_crypto::install_default_provider()
        .map_err(|error| format!("Failed to initialize crypto provider: {}", error))?;

    if options.sync_frontend_openapi_in_dev {
        crate::router::openapi::maybe_sync_openapi_to_frontend_for_dev().await;
    }

    Ok(ProcessBootstrapOutcome { allocator_warning })
}
