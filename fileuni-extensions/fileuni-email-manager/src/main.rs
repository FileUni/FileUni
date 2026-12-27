use fileuni_email_manager::{
    embedded_ui, host_bridge::HostBridge, plugin_mail_api, plugin_mail_config::load_or_init_config,
};
use std::{env, net::SocketAddr, sync::Arc};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let host = Arc::new(HostBridge::from_env());
    let config_file = match env::var("FILEUNI_PLUGIN_CONFIG_FILE") {
        Ok(value) if !value.trim().is_empty() => value,
        _ => host.ensure_config_file("email-plugin.toml").await?,
    };
    let config = load_or_init_config(&config_file).await?;
    let state = plugin_mail_api::build_state(Arc::clone(&host), config, &config_file).await?;

    if let Err(error) = host.register_nav_item().await {
        eprintln!("email plugin nav registration failed: {}", error);
    }
    eprintln!(
        "email plugin embedded ui manifest: {}",
        serde_json::to_string(&embedded_ui::embedded_ui_manifest())
            .unwrap_or_else(|_| "{}".to_string())
    );
    if let Err(error) = host
        .upsert_task_status(
            "account-sync",
            "booting",
            Some("process loop".to_string()),
            None,
        )
        .await
    {
        eprintln!("email plugin task registration failed: {}", error);
    }

    let port = env::var("PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(39131);
    let app = plugin_mail_api::router(state);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
