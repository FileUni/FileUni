package com.fileuni.storage_picker

import android.app.Activity
import android.content.Intent
import android.net.Uri
import androidx.activity.result.ActivityResult
import app.tauri.Logger
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@TauriPlugin
class StoragePickerPlugin(private val activity: Activity): Plugin(activity) {
  @Command
  fun pickDirectoryTree(invoke: Invoke) {
    try {
      val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE)
      intent.addFlags(
        Intent.FLAG_GRANT_READ_URI_PERMISSION or
          Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
          Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION or
          Intent.FLAG_GRANT_PREFIX_URI_PERMISSION
      )
      startActivityForResult(invoke, intent, "pickDirectoryTreeResult")
    } catch (ex: Exception) {
      val message = ex.message ?: "Failed to pick directory"
      Logger.error(message)
      invoke.reject(message)
    }
  }

  @ActivityCallback
  fun pickDirectoryTreeResult(invoke: Invoke, result: ActivityResult) {
    try {
      when (result.resultCode) {
        Activity.RESULT_OK -> {
          val intent = result.data
          val uri: Uri? = intent?.data
          if (uri == null) {
            invoke.reject("No directory selected")
            return
          }

          val takeFlags = (intent.flags
            and (Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION))

          // Persist permission so the backend can access it across restarts.
          activity.contentResolver.takePersistableUriPermission(uri, takeFlags)

          val ret = JSObject()
          ret.put("treeUri", uri.toString())
          invoke.resolve(ret)
        }
        Activity.RESULT_CANCELED -> invoke.reject("Directory picker cancelled")
        else -> invoke.reject("Failed to pick directory")
      }
    } catch (ex: Exception) {
      val message = ex.message ?: "Failed to read directory pick result"
      Logger.error(message)
      invoke.reject(message)
    }
  }
}
