use serde::Serialize;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime, State, Window};

mod error;
mod mobile;

pub use error::Error;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedDirectory {

    pub driver: String,


    pub root: String,

    pub display: Option<String>,
}

#[tauri::command]
async fn pick_directory<R: Runtime>(
    _window: Window<R>,
    picker: State<'_, mobile::StoragePicker<R>>,
) -> Result<PickedDirectory, String> {
    picker.inner().pick_directory().await
}


pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("yh-tauri-storage-picker")
        .invoke_handler(tauri::generate_handler![pick_directory])
        .setup(|app, api| {
            let picker = mobile::init(app, api)?;
            app.manage(picker);
            Ok(())
        })
        .build()
}
