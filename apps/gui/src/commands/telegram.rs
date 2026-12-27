use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

#[tauri::command]
pub async fn open_telegram_window(app_handle: AppHandle) -> Result<(), String> {
    let label = "telegram-web";

    if app_handle.get_webview_window(label).is_some() {
        return Ok(());
    }

    WebviewWindowBuilder::new(&app_handle, label, WebviewUrl::External("https://web.telegram.org/k/".parse().unwrap()))
        .title("Telegram Web")
        .inner_size(900.0, 700.0)
        .min_inner_size(400.0, 500.0)
        .center()
        .build()
        .map_err(|e| format!("Failed to open Telegram window: {e}"))?;

    Ok(())
}
