use crate::PickedDirectory;
#[cfg(any(target_os = "android", target_os = "ios"))]
use serde::Deserialize;
use serde::de::DeserializeOwned;
use tauri::plugin::PluginApi;
#[cfg(any(target_os = "android", target_os = "ios"))]
use tauri::plugin::PluginHandle;
use tauri::{AppHandle, Runtime};

#[cfg(target_os = "android")]
const PLUGIN_IDENTIFIER: &str = "com.fileuni.storage_picker";

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_storage_picker);

pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    api: PluginApi<R, C>,
) -> Result<StoragePicker<R>, crate::Error> {
    #[cfg(target_os = "android")]
    let handle = api.register_android_plugin(PLUGIN_IDENTIFIER, "StoragePickerPlugin")?;
    #[cfg(target_os = "ios")]
    let handle = api.register_ios_plugin(init_plugin_storage_picker)?;

    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        Ok(StoragePicker(StoragePickerInner::Mobile(handle)))
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let _ = api;
        Ok(StoragePicker(StoragePickerInner::Unsupported(
            std::marker::PhantomData,
        )))
    }
}

#[derive(Debug)]
pub struct StoragePicker<R: Runtime>(StoragePickerInner<R>);

#[derive(Debug)]
enum StoragePickerInner<R: Runtime> {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    Mobile(PluginHandle<R>),
    Unsupported(std::marker::PhantomData<fn() -> R>),
}

impl<R: Runtime> Clone for StoragePicker<R> {
    fn clone(&self) -> Self {
        match &self.0 {
            #[cfg(any(target_os = "android", target_os = "ios"))]
            StoragePickerInner::Mobile(handle) => Self(StoragePickerInner::Mobile(handle.clone())),
            StoragePickerInner::Unsupported(_) => {
                Self(StoragePickerInner::Unsupported(std::marker::PhantomData))
            }
        }
    }
}

#[cfg(target_os = "android")]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AndroidTreeResponse {
    tree_uri: String,
}

#[cfg(target_os = "ios")]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IosBookmarkResponse {
    bookmark_b64: String,
    display: Option<String>,
}

impl<R: Runtime> StoragePicker<R> {
    pub async fn pick_directory(&self) -> Result<PickedDirectory, String> {
        #[cfg(target_os = "android")]
        {
            let StoragePickerInner::Mobile(handle) = &self.0 else {
                return Err("storage-picker is not initialized".to_string());
            };
            let handle = handle.clone();
            let resp = tauri::async_runtime::spawn_blocking(move || {
                handle
                    .run_mobile_plugin::<AndroidTreeResponse>("pickDirectoryTree", ())
                    .map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())??;

            return Ok(PickedDirectory {
                driver: "android_saf".to_string(),
                root: resp.tree_uri,
                display: None,
            });
        }

        #[cfg(target_os = "ios")]
        {
            let StoragePickerInner::Mobile(handle) = &self.0 else {
                return Err("storage-picker is not initialized".to_string());
            };
            let handle = handle.clone();
            let resp = tauri::async_runtime::spawn_blocking(move || {
                handle
                    .run_mobile_plugin::<IosBookmarkResponse>("pickDirectoryBookmark", ())
                    .map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())??;

            return Ok(PickedDirectory {
                driver: "ios_scoped_fs".to_string(),
                root: format!("bookmark_b64:{}", resp.bookmark_b64),
                display: resp.display,
            });
        }

        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            Err("storage-picker is only supported on mobile".to_string())
        }
    }
}
