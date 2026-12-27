mod chat_config;
mod embedded_ui;
mod nextcloud;
mod notification;
mod protocol;
mod runtime_model;

use chat_config::{load_plugin_config, validate_plugin_config};
use nextcloud::build_nextcloud_chat_capabilities;
use notification::build_chat_notification_request;
use protocol::{
    build_chat_protocol_capabilities, build_demo_room_snapshot, build_mqtt_handshake,
    build_webrtc_signal, build_ws_handshake, resolve_transport_policy, ChatPluginBootstrap,
};
use runtime_model::{build_demo_message_flow, build_demo_room_models, resolve_runtime_selection};
use std::env;

fn main() {
    let config = load_plugin_config();
    let command = env::args()
        .nth(1)
        .unwrap_or_else(|| "bootstrap".to_string());

    match command.as_str() {
        "bootstrap" => print_json(&ChatPluginBootstrap::from_env(&config)),
        "validate-config" => print_json(&validate_plugin_config(&config)),
        "capabilities" => print_json(&build_chat_protocol_capabilities(&config)),
        "transport-policy" => print_json(&resolve_transport_policy(&config)),
        "ws-handshake" => print_json(&build_ws_handshake(&config)),
        "mqtt-handshake" => print_json(&build_mqtt_handshake(&config)),
        "runtime-selection" => print_json(&resolve_runtime_selection(&config)),
        "ui-manifest" => print_json(&embedded_ui::embedded_ui_manifest()),
        "webrtc-signal" => print_json(&build_webrtc_signal(
            "demo-room",
            "user-a",
            "user-b",
            "offer",
            "{}",
        )),
        "nextcloud-capabilities" => print_json(&build_nextcloud_chat_capabilities(&config)),
        "session-demo" => print_json(&build_demo_room_snapshot()),
        "rooms-demo" => print_json(&build_demo_room_models()),
        "message-flow-demo" => print_json(&build_demo_message_flow()),
        "notification-payload-demo" => {
            let rooms = build_demo_room_models();
            if let Some(room) = rooms.first()
                && let Some(message) = room.last_message.as_ref()
            {
                print_json(&build_chat_notification_request(
                    &ChatPluginBootstrap::from_env(&config).plugin_id,
                    room,
                    message,
                    &["00000000-0000-0000-0000-000000000001".to_string()],
                    Some("00000000-0000-0000-0000-000000000002"),
                    &message.from,
                ));
            } else {
                print_json(&serde_json::json!({}));
            }
        }
        _ => print_json(&ChatPluginBootstrap::from_env(&config)),
    }
}

fn print_json<T: serde::Serialize>(value: &T) {
    println!(
        "{}",
        serde_json::to_string(value).unwrap_or_else(|_| "{}".to_string())
    );
}
