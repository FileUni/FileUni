use yh_config_aggregator::ConfigManager;


pub async fn get_server_config(
    config_manager: &ConfigManager,
) -> std::result::Result<(String, u16), String> {
    let config = config_manager.get_config_arc();
    let config_read = config.read().await;
    let main_server_port = config_read.server.get_main_port();
    let main_server_ip = config_read.server.get_main_ip();
    yh_console_log::yhlog(
        "info",
        &format!(
            "Server configured on {}:{}",
            main_server_ip, main_server_port
        ),
    );
    Ok((main_server_ip.to_string(), main_server_port))
}
