use crate::config::get_zerotier_embedded_config_manager;
use crate::runtime::init_zerotier_runtime;

pub async fn start(config_path: &str) -> Result<(), String> {
    let runtime = init_zerotier_runtime();
    let manager = get_zerotier_embedded_config_manager()
        .ok_or_else(|| "ZeroTier embedded config manager not initialized".to_string())?;
    let config_arc = manager.get_config_arc();
    let read = config_arc.read().await;
    let config = read.zerotier_embedded.clone();
    runtime.apply_config_snapshot(&config).await;
    if !config.is_enabled() {
        yh_console_log::yhlog("info", "ZeroTier embedded module is disabled");
        return Ok(());
    }
    yh_console_log::yhlog(
        "info",
        &format!("ZeroTier embedded module initialized from {}", config_path),
    );
    runtime.mark_reconnect_pending(
        config
            .identity_public
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| value.chars().take(10).collect::<String>()),
        "ZeroTier runtime is starting the reconnect supervisor",
    );
    runtime.ensure_reconnect_loop();
    Ok(())
}
