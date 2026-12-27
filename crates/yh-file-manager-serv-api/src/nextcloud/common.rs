use super::notes_shared::detect_note_suffix;
use sea_orm::DatabaseConnection;
use std::collections::BTreeSet;
use std::sync::Arc;
use yh_filemanager_vfs_storage_hub::business::entities::file_index;
use yh_filemanager_vfs_storage_hub::business::services::FileIndexService;
use yh_filemanager_vfs_storage_hub::business::services::nextcloud::{
    derive_nextcloud_file_numeric_id, derive_nextcloud_remote_id,
};
use yh_filemanager_vfs_storage_hub::vfs::{VfsError, VfsStorage};

#[derive(Debug)]
pub(crate) enum EnsureIndexedFileError {
    Lookup,
    Storage(VfsError),
    Upsert,
}

pub(crate) async fn ensure_indexed_file_by_path(
    db: &Arc<DatabaseConnection>,
    storage: &dyn VfsStorage,
    user_id: &str,
    path: &str,
) -> Result<Option<file_index::Model>, EnsureIndexedFileError> {
    let index_service = FileIndexService::new(Arc::clone(db));
    if let Some(entry) = index_service
        .get_file_metadata(user_id, path)
        .await
        .map_err(|_| EnsureIndexedFileError::Lookup)?
    {
        return Ok(Some(entry));
    }

    let stat = match storage.stat(path).await {
        Ok(stat) => stat,
        Err(VfsError::NotFound(_)) => return Ok(None),
        Err(err) => return Err(EnsureIndexedFileError::Storage(err)),
    };

    index_service
        .upsert_file(user_id, path, &stat)
        .await
        .map(Some)
        .map_err(|_| EnsureIndexedFileError::Upsert)
}

pub(crate) fn nextcloud_file_id_matches(user_id: &str, path: &str, file_id: &str) -> bool {
    let numeric_file_id = file_id.parse::<u64>().ok();
    numeric_file_id.is_some_and(|value| derive_nextcloud_file_numeric_id(user_id, path) == value)
        || derive_nextcloud_remote_id(user_id, path) == file_id
}

pub(crate) async fn resolve_indexed_file_by_nextcloud_id<F>(
    db: &Arc<DatabaseConnection>,
    storage: &dyn VfsStorage,
    user_id: &str,
    search_root: &str,
    file_id: &str,
    predicate: F,
) -> Result<Option<file_index::Model>, EnsureIndexedFileError>
where
    F: Fn(&str, bool) -> bool,
{
    let index_service = FileIndexService::new(Arc::clone(db));
    if let Some(entry) = index_service
        .list_files_recursive(user_id, search_root)
        .await
        .map_err(|_| EnsureIndexedFileError::Lookup)?
        .into_iter()
        .find(|entry| {
            predicate(entry.path.as_str(), entry.is_dir)
                && nextcloud_file_id_matches(user_id, entry.path.as_str(), file_id)
        })
    {
        return Ok(Some(entry));
    }

    let entries = storage
        .list_recursive(search_root)
        .await
        .map_err(EnsureIndexedFileError::Storage)?;
    for entry in entries
        .into_iter()
        .filter(|entry| predicate(entry.path.as_ref(), entry.is_dir))
    {
        if !nextcloud_file_id_matches(user_id, entry.path.as_ref(), file_id) {
            continue;
        }
        let indexed = index_service
            .upsert_file(user_id, entry.path.as_ref(), &entry)
            .await
            .map_err(|_| EnsureIndexedFileError::Upsert)?;
        return Ok(Some(indexed));
    }
    Ok(None)
}

pub(crate) async fn resolve_note_file_by_nextcloud_id(
    db: &Arc<DatabaseConnection>,
    storage: &dyn VfsStorage,
    user_id: &str,
    notes_root: &str,
    file_id: &str,
    allowed_suffixes: &BTreeSet<String>,
) -> Result<Option<file_index::Model>, EnsureIndexedFileError> {
    resolve_indexed_file_by_nextcloud_id(
        db,
        storage,
        user_id,
        notes_root,
        file_id,
        |path, is_dir| !is_dir && detect_note_suffix(path, allowed_suffixes).is_some(),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nextcloud_file_id_matches_numeric_and_remote_id() {
        let user_id = "user-1";
        let path = "/Docs/demo.md";
        let numeric = derive_nextcloud_file_numeric_id(user_id, path).to_string();
        let remote = derive_nextcloud_remote_id(user_id, path);

        assert!(nextcloud_file_id_matches(user_id, path, numeric.as_str()));
        assert!(nextcloud_file_id_matches(user_id, path, remote.as_str()));
        assert!(!nextcloud_file_id_matches(user_id, path, "123456"));
    }
}
