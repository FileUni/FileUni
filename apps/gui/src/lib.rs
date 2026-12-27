mod commands;
mod matrix;
mod state;
use crate::state::AppState;
#[cfg(desktop)]
use tauri::{
    Emitter, Manager,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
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

#[cfg(desktop)]
fn setup_system_tray<R: tauri::Runtime>(
    app: &tauri::App<R>,
) -> Result<(), Box<dyn std::error::Error>> {
    let quit_i = MenuItem::with_id(app, "quit", "Exit", true, None::<&str>)?;
    let show_i = MenuItem::with_id(app, "show", "Show Main Window", true, None::<&str>)?;
    let start_i = MenuItem::with_id(app, "start", "Start Service", true, None::<&str>)?;
    let stop_i = MenuItem::with_id(app, "stop", "Stop Service", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[&show_i, &separator, &start_i, &stop_i, &separator, &quit_i],
    )?;
    let tray_icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| std::io::Error::other("Default window icon is missing"))?;
    let _tray = TrayIconBuilder::new()
        .icon(tray_icon)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "quit" => {
                app.exit(0);
            }
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "start" => {
                let _ = app.emit("service-action", "start");
            }
            "stop" => {
                let _ = app.emit("service-action", "stop");
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        })
        .build(app)?;
    Ok(())
}

#[cfg(mobile)]
fn setup_system_tray<R: tauri::Runtime>(
    _app: &tauri::App<R>,
) -> Result<(), Box<dyn std::error::Error>> {
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    commands::prepare_linux_webview_env();
    let _ = commands::prepare_native_file_dialog_env();
    let run_result = tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(yh_tauri_storage_picker::init())
        .manage(AppState::new())
        .manage(commands::matrix::MatrixState::new())
        .invoke_handler(tauri::generate_handler![
            commands::get_service_status,
            commands::start_service,
            commands::stop_service,
            commands::install_service,
            commands::uninstall_service,
            commands::get_app_version,
            commands::get_android_version_code,
            commands::get_os_info,
            commands::open_web_ui,
            commands::open_external_url,
            commands::check_latest_release,
            commands::open_runtime_dir,
            commands::get_config_content,
            commands::get_config_template_content,
            commands::save_config,
            commands::test_config,
            commands::check_db_connection,
            commands::check_kv_connection,
            commands::diagnose_external_tools,
            commands::probe_external_tool,
            commands::probe_media_backend,
            commands::reset_admin_password,
            commands::get_temp_access_status,
            commands::enable_temp_access,
            commands::disable_temp_access,
            commands::create_temp_access_url,
            commands::subscribe_logs,
            commands::set_runtime_dir,
            commands::inspect_runtime_dir,
            commands::ensure_runtime_config,
            commands::inspect_installation_status,
            commands::get_runtime_dir,
            commands::get_first_admin_info,
            commands::get_config_notes,
            commands::validate_or_prepare_runtime_dir,
            commands::prepare_native_file_dialog,
            commands::validate_runtime_dir,
            commands::apply_settings_center,
            commands::get_default_runtime_dir,
            commands::get_runtime_dir_presets,
            commands::matrix_login,
            commands::matrix_logout,
            commands::matrix_send_message,
            commands::matrix_send_media,
            commands::matrix_get_rooms,
            commands::matrix_get_session,
            commands::matrix_get_messages,
            commands::matrix_mark_read,
            commands::matrix_set_typing,
            commands::matrix_stop_sync,
            commands::matrix_generate_thumbnail,
            commands::open_telegram_window,
        ])
        .setup(|app| {
            #[cfg(debug_assertions)]
            {
                #[cfg(desktop)]
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.clear_all_browsing_data();
                }
            }
            setup_system_tray(app)?;
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(e) = run_result {
        eprintln!("Tauri runtime exited with error: {}", e);
    }
}
