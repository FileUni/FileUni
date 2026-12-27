use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;
use yh_fast_kv_storage_hub::api::helpers as kv_helpers;
use yh_filemanager_vfs_storage_hub::business::services::nextcloud::derive_nextcloud_file_numeric_id;

pub(crate) const DEFAULT_NOTES_PATH: &str = "Notes";
pub(crate) const DEFAULT_FILE_SUFFIX: &str = ".txt";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct NextcloudNotesSettings {
    pub notes_path: String,
    pub file_suffix: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NextcloudNoteMeta {
    pub note_id: u64,
    pub note_dir: String,
    pub note_title: String,
    pub note_suffix: String,
    pub note_category: String,
}

pub(crate) fn default_notes_settings() -> NextcloudNotesSettings {
    NextcloudNotesSettings {
        notes_path: DEFAULT_NOTES_PATH.to_string(),
        file_suffix: DEFAULT_FILE_SUFFIX.to_string(),
    }
}

pub(crate) fn normalize_notes_settings(settings: NextcloudNotesSettings) -> NextcloudNotesSettings {
    NextcloudNotesSettings {
        notes_path: sanitize_notes_path(Some(settings.notes_path.as_str())),
        file_suffix: sanitize_file_suffix(Some(settings.file_suffix.as_str())),
    }
}

pub(crate) fn notes_settings_key(user_id: &str) -> String {
    format!("fileuni:nc-notes:settings:{}", user_id)
}

pub(crate) async fn load_notes_settings_snapshot(
    user_id: &str,
) -> Result<Option<NextcloudNotesSettings>, yh_fast_kv_storage_hub::error::CacheError> {
    Ok(
        kv_helpers::get_json::<NextcloudNotesSettings>(notes_settings_key(user_id).as_str())
            .await?
            .map(normalize_notes_settings),
    )
}

pub(crate) async fn store_notes_settings_snapshot(
    user_id: &str,
    settings: &NextcloudNotesSettings,
) -> Result<(), yh_fast_kv_storage_hub::error::CacheError> {
    let normalized = normalize_notes_settings(settings.clone());
    kv_helpers::set_json(notes_settings_key(user_id).as_str(), &normalized, None).await
}

pub(crate) fn sanitize_notes_path(value: Option<&str>) -> String {
    let value = value.unwrap_or(DEFAULT_NOTES_PATH).replace('\\', "/");
    let mut parts = Vec::new();
    for part in value.split('/') {
        let part = part.trim();
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            let _ = parts.pop();
            continue;
        }
        let sanitized = sanitize_notes_path_segment(part);
        if !sanitized.is_empty() {
            parts.push(sanitized);
        }
    }
    if parts.is_empty() {
        DEFAULT_NOTES_PATH.to_string()
    } else {
        parts.join("/")
    }
}

pub(crate) fn sanitize_file_suffix(value: Option<&str>) -> String {
    let value = value.unwrap_or(DEFAULT_FILE_SUFFIX).trim();
    if value.is_empty() {
        return DEFAULT_FILE_SUFFIX.to_string();
    }
    let cleaned = value
        .trim_start_matches('.')
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.'))
        .collect::<String>();
    if cleaned.is_empty() {
        DEFAULT_FILE_SUFFIX.to_string()
    } else {
        format!(".{}", cleaned)
    }
}

pub(crate) fn logical_notes_root(notes_path: &str) -> String {
    format!("/{}", notes_path.trim_matches('/'))
}

pub(crate) fn allowed_note_suffixes(custom_suffix: &str) -> BTreeSet<String> {
    [".txt", ".md", ".markdown", ".org", ".note"]
        .into_iter()
        .map(str::to_string)
        .chain(std::iter::once(custom_suffix.to_ascii_lowercase()))
        .collect()
}

pub(crate) fn detect_note_suffix(
    path: &str,
    allowed_suffixes: &BTreeSet<String>,
) -> Option<String> {
    let lower = path.to_ascii_lowercase();
    allowed_suffixes
        .iter()
        .find(|suffix| lower.ends_with(suffix.as_str()))
        .cloned()
}

pub(crate) fn note_title_from_path(path: &str, suffix: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|value| value.to_str())
        .map(|value| value.trim_end_matches(suffix).to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "New note".to_string())
}

pub(crate) fn sanitize_category_path(value: Option<&str>) -> String {
    let value = value.unwrap_or_default().replace('\\', "/");
    let mut parts = Vec::new();
    for part in value.split('/') {
        let part = part.trim();
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            let _ = parts.pop();
            continue;
        }
        let sanitized = sanitize_notes_path_segment(part);
        if !sanitized.is_empty() {
            parts.push(sanitized);
        }
    }
    parts.join("/")
}

pub(crate) fn sanitize_note_title(value: Option<&str>) -> String {
    let candidate = value
        .map(sanitize_notes_path_segment)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "New note".to_string());
    if candidate.is_empty() {
        "New note".to_string()
    } else {
        candidate
    }
}

pub(crate) fn note_category_dir(notes_root: &str, category: &str) -> String {
    if category.is_empty() {
        notes_root.to_string()
    } else {
        join_logical_path(notes_root, category)
    }
}

pub(crate) fn join_logical_path(base: &str, child: &str) -> String {
    if base == "/" {
        format!("/{}", child.trim_start_matches('/'))
    } else {
        format!(
            "{}/{}",
            base.trim_end_matches('/'),
            child.trim_start_matches('/'),
        )
    }
}

pub(crate) fn note_category_from_path(notes_root: &str, path: &str) -> String {
    let parent = Path::new(path)
        .parent()
        .and_then(|value| value.to_str())
        .unwrap_or("/")
        .trim_end_matches('/');
    let notes_root = notes_root.trim_end_matches('/');
    if parent == notes_root {
        String::new()
    } else {
        parent
            .strip_prefix(notes_root)
            .unwrap_or(parent)
            .trim_matches('/')
            .to_string()
    }
}

pub(crate) fn note_dir_from_path(path: &str, fallback: &str) -> String {
    Path::new(path)
        .parent()
        .and_then(|value| value.to_str())
        .unwrap_or(fallback)
        .to_string()
}

pub(crate) fn note_suffix_or_default(path: &str, default_suffix: &str) -> String {
    Path::new(path)
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| format!(".{}", value.to_ascii_lowercase()))
        .unwrap_or_else(|| default_suffix.to_string())
}

pub(crate) fn note_meta_from_path(
    user_id: &str,
    notes_root: &str,
    path: &str,
    allowed_suffixes: &BTreeSet<String>,
) -> Option<NextcloudNoteMeta> {
    let note_suffix = detect_note_suffix(path, allowed_suffixes)?;
    Some(note_meta_with_suffix(
        user_id,
        notes_root,
        path,
        note_suffix,
    ))
}

pub(crate) fn note_meta_with_suffix(
    user_id: &str,
    notes_root: &str,
    path: &str,
    note_suffix: String,
) -> NextcloudNoteMeta {
    NextcloudNoteMeta {
        note_id: derive_nextcloud_file_numeric_id(user_id, path),
        note_dir: note_dir_from_path(path, notes_root),
        note_title: note_title_from_path(path, note_suffix.as_str()),
        note_suffix,
        note_category: note_category_from_path(notes_root, path),
    }
}

pub(crate) fn sanitize_notes_path_segment(value: &str) -> String {
    let out = value
        .chars()
        .filter(|ch| !matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect::<String>()
        .trim()
        .trim_matches('.')
        .to_string();
    if out == ".deleted" || out.starts_with(".recycle") {
        String::new()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_meta_derives_category_and_title() {
        let allowed = allowed_note_suffixes(".txt");
        let meta = note_meta_from_path("user-1", "/Notes", "/Notes/work/demo.md", &allowed)
            .expect("note meta should exist");

        assert_eq!(meta.note_dir, "/Notes/work");
        assert_eq!(meta.note_title, "demo");
        assert_eq!(meta.note_suffix, ".md");
        assert_eq!(meta.note_category, "work");
    }

    #[test]
    fn sanitize_category_path_compacts_segments() {
        assert_eq!(
            sanitize_category_path(Some("recipes/../work//today")),
            "work/today"
        );
    }
}
