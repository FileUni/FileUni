import Foundation
import SwiftRs
import Tauri
import UIKit
import UniformTypeIdentifiers

enum DirectoryPickerEvent {
  case selected(URL)
  case cancelled
  case error(String)
}

final class DirectoryPickerController: NSObject, UIDocumentPickerDelegate {
  private weak var plugin: StoragePickerPlugin?

  init(_ plugin: StoragePickerPlugin) {
    self.plugin = plugin
  }

  func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
    guard let url = urls.first else {
      plugin?.onPickerEvent(.error("No directory selected"))
      return
    }
    plugin?.onPickerEvent(.selected(url))
  }

  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
    plugin?.onPickerEvent(.cancelled)
  }
}

class StoragePickerPlugin: Plugin {
  private var controller: DirectoryPickerController!
  private var onResult: ((DirectoryPickerEvent) -> Void)? = nil

  override init() {
    super.init()
    controller = DirectoryPickerController(self)
  }

  @objc public func pickDirectoryBookmark(_ invoke: Invoke) throws {
    onResult = { (event: DirectoryPickerEvent) -> Void in
      switch event {
      case .selected(let url):
        do {
          let accessed = url.startAccessingSecurityScopedResource()
          defer {
            if accessed {
              url.stopAccessingSecurityScopedResource()
            }
          }

          // Create a security-scoped bookmark so we can persist access.
          let data = try url.bookmarkData(
            options: [],
            includingResourceValuesForKeys: nil,
            relativeTo: nil)
          let base64 = data.base64EncodedString()
          invoke.resolve([
            "bookmarkB64": base64,
            "display": url.path
          ])
        } catch {
          invoke.reject("Failed to create bookmark: \(error)")
        }
      case .cancelled:
        invoke.reject("Directory picker cancelled")
      case .error(let message):
        invoke.reject(message)
      }
    }

    DispatchQueue.main.async {
      if #available(iOS 14, *) {
        let picker = UIDocumentPickerViewController(
          forOpeningContentTypes: [UTType.folder],
          asCopy: false)
        picker.delegate = self.controller
        picker.allowsMultipleSelection = false
        picker.modalPresentationStyle = .fullScreen
        self.present(picker)
      } else {
        invoke.reject("iOS directory picker requires iOS 14+")
      }
    }
  }

  fileprivate func onPickerEvent(_ event: DirectoryPickerEvent) {
    onResult?(event)
    onResult = nil
  }

  private func present(_ vc: UIViewController) {
    self.manager.viewController?.present(vc, animated: true, completion: nil)
  }
}

@_cdecl("init_plugin_storage_picker")
public func init_plugin_storage_picker() -> Plugin {
  return StoragePickerPlugin()
}
