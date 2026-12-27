use crate::services::types::FileInfo;
use yh_filemanager_vfs_storage_hub::business::entities::file_index;
use yh_filemanager_vfs_storage_hub::vfs::{VfsFileInfo, VfsStorage};

const IMAGE_PREVIEW_EXTS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "svg", "bmp", "ico", "tiff", "tif",
];
const VIDEO_PREVIEW_EXTS: &[&str] = &["mp4", "webm", "mov", "flv", "avi", "mkv", "wmv"];
const AUDIO_PREVIEW_EXTS: &[&str] = &["mp3", "wav", "flac", "aac", "ogg", "m4a", "wma"];
const TEXT_PREVIEW_EXTS: &[&str] = &[
    "txt",
    "json",
    "js",
    "ts",
    "tsx",
    "jsx",
    "rs",
    "py",
    "yml",
    "yaml",
    "toml",
    "html",
    "css",
    "sql",
    "sh",
    "bash",
    "xml",
    "conf",
    "ini",
    "log",
    "csv",
    "tsv",
    "latex",
    "cnf",
    "cfg",
    "dockerfile",
    "makefile",
];
const TEX_PREVIEW_EXTS: &[&str] = &["tex", "latex"];
const MARKDOWN_PREVIEW_EXTS: &[&str] = &["md"];
const PDF_PREVIEW_EXTS: &[&str] = &["pdf"];
const OFFICE_PREVIEW_EXTS: &[&str] = &[
    "docx", "dotx", "docm", "dotm", "xlsx", "xltx", "xlsm", "xltm", "csv", "tsv", "pptx", "potx",
    "pptm", "ppsx",
];

fn file_extension(name: &str) -> &str {
    name.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("")
}

pub fn preview_kind_from_name(name: &str, is_dir: bool) -> String {
    if is_dir {
        return "none".to_string();
    }
    let ext = file_extension(name).to_ascii_lowercase();
    let ext = ext.as_str();
    if IMAGE_PREVIEW_EXTS.contains(&ext) {
        "image".to_string()
    } else if VIDEO_PREVIEW_EXTS.contains(&ext) {
        "video".to_string()
    } else if AUDIO_PREVIEW_EXTS.contains(&ext) {
        "audio".to_string()
    } else if MARKDOWN_PREVIEW_EXTS.contains(&ext) {
        "markdown".to_string()
    } else if TEX_PREVIEW_EXTS.contains(&ext) {
        "tex".to_string()
    } else if TEXT_PREVIEW_EXTS.contains(&ext) {
        "text".to_string()
    } else if PDF_PREVIEW_EXTS.contains(&ext) {
        "pdf".to_string()
    } else if OFFICE_PREVIEW_EXTS.contains(&ext) {
        "office".to_string()
    } else {
        "none".to_string()
    }
}
pub async fn copy_dir_recursive<S: VfsStorage + ?Sized>(
    src: &str,
    dst: &str,
    storage: &S,
) -> Result<(), Box<dyn std::error::Error>> {
    storage
        .create_dir_all(dst)
        .await
        .map_err(|e| format!("Failed to create directory {}: {}", dst, e))?;
    let entries = storage
        .list(src)
        .await
        .map_err(|e| format!("Failed to read directory {}: {}", src, e))?;
    for entry in entries {
        let entry_path = format!("{}/{}", src.trim_end_matches('/'), entry.name);
        let dst_path = format!("{}/{}", dst.trim_end_matches('/'), entry.name);
        if entry.is_dir {
            Box::pin(copy_dir_recursive(&entry_path, &dst_path, storage))
                .await
                .map_err(|e| format!("Failed to copy subdirectory {}: {}", entry_path, e))?;
        } else {
            storage
                .copy_file(&entry_path, &dst_path)
                .await
                .map_err(|e| {
                    format!("Failed to copy file {} to {}: {}", entry_path, dst_path, e)
                })?;
        }
    }
    Ok(())
}
pub async fn search_directory_recursive<S: VfsStorage + ?Sized>(
    dir: &str,
    keyword: &str,
    results: &mut Vec<FileInfo>,
    storage: &S,
) -> Result<(), Box<dyn std::error::Error>> {
    let entries = storage
        .list(dir)
        .await
        .map_err(|e| format!("Failed to read directory {}: {}", dir, e))?;

    let keyword_lower = keyword.to_lowercase();
    for entry in entries {

        let entry_name = entry.name.to_owned();
        let entry_is_dir = entry.is_dir;
        let entry_path = format!("{}/{}", dir.trim_end_matches('/'), entry_name);

        if entry_name.to_lowercase().contains(&keyword_lower) {
            results.push(vfs_info_to_file_info(entry.to_owned()));
        }

        if entry_is_dir {
            Box::pin(search_directory_recursive(
                &entry_path,
                keyword,
                results,
                storage,
            ))
            .await
            .map_err(|e| format!("Failed to search subdirectory {}: {}", entry_path, e))?;
        }
    }
    Ok(())
}

pub fn vfs_info_to_file_info(info: VfsFileInfo) -> FileInfo {
    FileInfo {
        name: info.name.to_string(),
        path: info.path.to_string(),
        is_dir: info.is_dir,
        size: info.size,
        modified: match info.modified {
            Some(v) => v.format("%Y-%m-%d %H:%M:%S").to_string(),
            None => String::new(),
        },
        favorite_color: info.favorite_color,
        has_active_share: info.has_active_share,
        has_active_direct: info.has_active_direct,
        trashed_at: info.trashed_at.map(|t| t.to_rfc3339()),
        original_path: info.original_path.map(|p| p.to_string()),
        mount_id: None,
        mount_name: None,
        mount_driver: None,
        mount_dir: None,
        is_mount_root: false,
        mount_sync_status: None,
        mount_last_sync_at: None,
        mount_next_sync_at: None,
        mount_last_error: None,
        delete_behavior: "trash".to_string(),
        preview_kind: preview_kind_from_name(info.name.as_ref(), info.is_dir),
    }
}

pub fn file_index_to_file_info(info: file_index::Model) -> FileInfo {
    let preview_kind = preview_kind_from_name(&info.name, info.is_dir);
    FileInfo {
        name: info.name,
        path: info.path,
        is_dir: info.is_dir,
        size: info.size.max(0) as u64,
        modified: info
            .file_updated_at
            .unwrap_or(info.row_updated_at)
            .format("%Y-%m-%d %H:%M:%S")
            .to_string(),
        favorite_color: info.favorite_color,
        has_active_share: None,
        has_active_direct: None,
        trashed_at: info.file_trashed_at.map(|t| t.to_rfc3339()),
        original_path: info.original_path,
        mount_id: None,
        mount_name: None,
        mount_driver: None,
        mount_dir: None,
        is_mount_root: false,
        mount_sync_status: None,
        mount_last_sync_at: None,
        mount_next_sync_at: None,
        mount_last_error: None,
        delete_behavior: "trash".to_string(),
        preview_kind,
    }
}

pub async fn get_unique_path<S: VfsStorage + ?Sized>(
    path: &str,
    storage: &S,
) -> Result<String, Box<dyn std::error::Error>> {
    storage.get_unique_path(path).await.map_err(|e| e.into())
}
