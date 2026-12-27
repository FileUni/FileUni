use std::path::Path;
use yh_console_log::yhlog;

fn sqlite_path_from_dsn_inner(dsn: &str) -> Option<String> {
    let (path_part, _) = yh_config_infra::utils::split_sqlite_dsn_path_and_query(dsn)?;
    let trimmed = path_part.trim();
    if trimmed.is_empty() || trimmed == ":memory:" {
        return None;
    }
    Some(trimmed.to_string())
}


pub fn sqlite_path_from_dsn(dsn: &str) -> Option<String> {
    sqlite_path_from_dsn_inner(dsn)
}


pub async fn ensure_sqlite_ready_for_dsn(dsn: &str, strict_mode: bool) -> Result<(), String> {
    let Some(path) = sqlite_path_from_dsn_inner(dsn) else {
        return Ok(());
    };
    ensure_sqlite_directory_safe(&path, strict_mode).await?;
    cleanup_sqlite_wal_shm(&path, false).await?;
    Ok(())
}

async fn path_exists(path: &Path) -> Result<bool, String> {
    tokio::fs::try_exists(path)
        .await
        .map_err(|e| format!("Failed to check path {} existence: {}", path.display(), e))
}

pub async fn ensure_sqlite_directory_safe(db_path: &str, strict_mode: bool) -> Result<(), String> {
    let path = Path::new(db_path);

    if db_path == ":memory:" {
        return Ok(());
    }

    if db_path.contains("..") {
        return Err(format!(
            "Path traversal detected in original path: {}",
            db_path
        ));
    }


    let parent = if path_exists(path).await? {

        let canonical_path = tokio::fs::canonicalize(path)
            .await
            .map_err(|e| format!("Failed to canonicalize path: {}", e))?;
        canonical_path
            .parent()
            .ok_or_else(|| format!("Invalid SQLite path: {}", db_path))?
            .to_path_buf()
    } else {

        let raw_parent = path
            .parent()
            .ok_or_else(|| format!("Invalid SQLite path: {}", db_path))?;


        if raw_parent.as_os_str().is_empty() {
            std::path::PathBuf::from(".")
        } else {
            raw_parent.to_path_buf()
        }
    };

    if !path_exists(&parent).await? {
        tokio::fs::create_dir_all(&parent)
            .await
            .map_err(|e| format!("Failed to create directory {}: {}", parent.display(), e))?;
    }

    if !path_exists(path).await? {
        match tokio::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .await
        {
            Ok(_) => yhlog(
                "info",
                &format!("Created new SQLite database file: {}", path.display()),
            ),
            Err(e) => {
                return Err(format!(
                    "Failed to create SQLite database file {}: {}",
                    path.display(),
                    e
                ));
            }
        }
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let metadata = tokio::fs::metadata(&parent)
            .await
            .map_err(|e| format!("Failed to read directory metadata: {}", e))?;
        let mode = metadata.permissions().mode();

        if mode & 0o077 != 0 {
            let warning_msg = format!(
                "SQLite directory {} has loose permissions: {:o}",
                parent.display(),
                mode
            );
            yhlog("warn", &warning_msg);
            if strict_mode {
                return Err(format!("{} (strict mode enabled)", warning_msg));
            }
        }

        use nix::unistd::{Uid, User};
        let current_uid = Uid::effective();
        if let Ok(Some(dir_user)) = User::from_uid(Uid::from_raw(metadata.uid()))
            && dir_user.uid != current_uid
        {
            let warning_msg = format!(
                "SQLite directory {} is owned by different user: directory owner={}, current user={}",
                parent.display(),
                dir_user.name,
                current_uid
            );
            yhlog("warn", &warning_msg);
            if strict_mode {
                return Err(format!("{} (strict mode enabled)", warning_msg));
            }
        }
    }

    #[cfg(windows)]
    {
        let metadata = tokio::fs::metadata(&parent)
            .await
            .map_err(|e| format!("Failed to read directory metadata: {}", e))?;
        use std::os::windows::fs::MetadataExt;
        let file_attributes = metadata.file_attributes();

        if file_attributes & 0x10 == 0 {
            let warning_msg = format!(
                "SQLite directory {} may not be a valid directory",
                parent.display()
            );
            yhlog("warn", &warning_msg);
            if strict_mode {
                return Err(format!("{} (strict mode enabled)", warning_msg));
            }
        }
        yhlog(
            "info",
            &format!(
                "SQLite directory permissions checked: {} (Windows ACL applies)",
                parent.display()
            ),
        );
    }
    Ok(())
}

pub async fn cleanup_sqlite_wal_shm(db_path: &str, force: bool) -> Result<(), String> {
    let path = Path::new(db_path);
    if db_path == ":memory:" {
        return Ok(());
    }
    let db_file_exists = path_exists(path).await?;
    let wal_path = path.with_extension("db-wal");
    let shm_path = path.with_extension("db-shm");
    let safe_to_clean = !db_file_exists;


    let wal_is_stale = if db_file_exists && path_exists(&wal_path).await? {
        if let (Ok(db_meta), Ok(wal_meta)) = (
            tokio::fs::metadata(path).await,
            tokio::fs::metadata(&wal_path).await,
        ) {
            if let (Ok(db_modified), Ok(wal_modified)) = (db_meta.modified(), wal_meta.modified()) {
                let age = match wal_modified.duration_since(db_modified) {
                    Ok(v) => v,
                    Err(e) => {
                        yhlog(
                            "warn",
                            &format!("Failed to compute WAL staleness duration: {}", e),
                        );
                        std::time::Duration::from_secs(0)
                    }
                };
                age.as_secs() > 300
            } else {
                false
            }
        } else {
            false
        }
    } else {
        false
    };
    if path_exists(&wal_path).await? && wal_is_stale && !force && !safe_to_clean {
        yhlog(
            "warn",
            &format!(
                "SQLite WAL file looks stale but will not be removed automatically to avoid data loss: {}",
                wal_path.display()
            ),
        );
    }
    if path_exists(&wal_path).await? && (safe_to_clean || force) {
        match tokio::fs::remove_file(&wal_path).await {
            Ok(_) => {
                let reason = if wal_is_stale { "stale" } else { "residual" };
                yhlog(
                    "info",
                    &format!("Cleaned up {} WAL file: {}", reason, wal_path.display()),
                );
            }
            Err(e) => {
                let warn_msg = format!("Failed to clean up WAL file {}: {}", wal_path.display(), e);
                yhlog("warn", &warn_msg);
                if !force {
                    return Err(warn_msg);
                }
            }
        }
    }
    if path_exists(&shm_path).await? && wal_is_stale && !force && !safe_to_clean {
        yhlog(
            "warn",
            &format!(
                "SQLite SHM file looks stale but will not be removed automatically to avoid data loss: {}",
                shm_path.display()
            ),
        );
    }
    if path_exists(&shm_path).await? && (safe_to_clean || force) {
        match tokio::fs::remove_file(&shm_path).await {
            Ok(_) => {
                let reason = if wal_is_stale { "stale" } else { "residual" };
                yhlog(
                    "info",
                    &format!("Cleaned up {} SHM file: {}", reason, shm_path.display()),
                );
            }
            Err(e) => {
                let warn_msg = format!("Failed to clean up SHM file {}: {}", shm_path.display(), e);
                yhlog("warn", &warn_msg);
                if !force {
                    return Err(warn_msg);
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::sqlite_path_from_dsn;

    #[test]
    fn test_sqlite_path_from_dsn_keeps_windows_verbatim_drive_prefix() {
        let path = sqlite_path_from_dsn(r"sqlite://\\?\C:\data\fileuni.db?mode=rwc");
        assert_eq!(path.as_deref(), Some(r"\\?\C:\data\fileuni.db"));
    }

    #[test]
    fn test_sqlite_path_from_dsn_keeps_windows_verbatim_unc_prefix() {
        let path = sqlite_path_from_dsn(r"sqlite://\\?\UNC\server\share\fileuni.db?cache=shared");
        assert_eq!(path.as_deref(), Some(r"\\?\UNC\server\share\fileuni.db"));
    }

    #[test]
    fn test_sqlite_path_from_dsn_trims_regular_query_string() {
        let path = sqlite_path_from_dsn("sqlite:///var/lib/fileuni/fileuni.db?mode=rwc");
        assert_eq!(path.as_deref(), Some("/var/lib/fileuni/fileuni.db"));
    }
}
