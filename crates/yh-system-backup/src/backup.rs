use crate::config::get_system_backup_config;
use crate::registry::dump_table;
use anyhow::{Result, anyhow};
use flate2::Compression;
use flate2::write::GzEncoder;
use glob::Pattern;
use sea_orm::DatabaseConnection;
use std::path::{Path, PathBuf};
use tar::Builder;
use tracing::{error, info, warn};
use walkdir::WalkDir;

pub async fn create_backup_to_file(db: &DatabaseConnection, output_path: &Path) -> Result<()> {
    let config_guard = get_system_backup_config()
        .ok_or_else(|| anyhow!("System backup config not initialized"))?;
    let config = config_guard.read().await;
    let temp_dir_str = config.system_backup.get_temp_dir();

    let include_tables = config.system_backup.get_include_tables();
    let config_files = config.system_backup.get_config_files();
    let include_dirs = config.system_backup.get_include_dirs();
    let exclude_patterns = config.system_backup.get_exclude_patterns();

    let excludes: Vec<Pattern> = exclude_patterns
        .iter()
        .filter_map(|p| {
            Pattern::new(p)
                .map_err(|e| warn!("Invalid exclude pattern {}: {}", p, e))
                .ok()
        })
        .collect();

    let temp_path = Path::new(&temp_dir_str);
    if !temp_path.exists() {
        tokio::fs::create_dir_all(temp_path).await?;
    }

    let file = std::fs::File::create(output_path)?;
    let enc = GzEncoder::new(file, Compression::default());
    let mut tar = Builder::new(enc);

    let tables_to_process: Vec<String> = if include_tables.is_empty() {
        crate::registry::get_registered_tables().await
    } else {
        include_tables
            .iter()
            .map(|s| s.as_ref().to_string())
            .collect()
    };
    for table in tables_to_process {
        info!("Backing up table: {}", table);
        let table_temp_file = temp_path.join(format!("{}.msgpack.tmp", table));
        {
            let mut file = tokio::fs::File::create(&table_temp_file).await?;
            match dump_table(&table, db, &mut file).await {
                Ok(count) => {
                    info!("Dumped {} rows from table {}", count, table);
                }
                Err(e) => {
                    error!("Failed to dump table {}: {}", table, e);
                    let _ = tokio::fs::remove_file(&table_temp_file).await;
                    return Err(e);
                }
            }
        }


        let mut f = std::fs::File::open(&table_temp_file)?;
        let metadata = f.metadata()?;
        let mut header = tar::Header::new_gnu();
        header.set_size(metadata.len());
        header.set_mode(0o644);
        header.set_cksum();
        tar.append_data(&mut header, format!("tables/{}.msgpack", table), &mut f)?;


        let _ = std::fs::remove_file(&table_temp_file);
    }

    for file_path_str in config_files {
        let path = Path::new(file_path_str.as_ref());
        if path.exists() && path.is_file() {
            if should_exclude(path, &excludes) {
                info!("Skipping excluded config file: {:?}", path);
                continue;
            }
            info!("Backing up config file: {:?}", path);
            let mut f = std::fs::File::open(path)?;
            let metadata = f.metadata()?;
            let mut header = tar::Header::new_gnu();
            header.set_size(metadata.len());
            header.set_mode(0o644);
            header.set_cksum();
            let name = path
                .file_name()
                .ok_or_else(|| anyhow!("Invalid config file path: {:?}", path))?
                .to_string_lossy();
            tar.append_data(&mut header, format!("config/{}", name), &mut f)?;
        }
    }

    for dir_path_str in include_dirs {
        let base_path = Path::new(dir_path_str.as_ref());
        if base_path.exists() && base_path.is_dir() {
            info!("Backing up directory: {:?}", base_path);
            for entry in WalkDir::new(base_path).into_iter().filter_map(|e| e.ok()) {
                let path = entry.path();
                if should_exclude(path, &excludes) {
                    continue;
                }
                if path.is_file() {
                    let rel_path = path.strip_prefix(base_path).map_err(|e| {
                        anyhow!("Failed to compute relative path for {:?}: {}", path, e)
                    })?;
                    let mut f = std::fs::File::open(path)?;
                    let metadata = f.metadata()?;
                    let mut header = tar::Header::new_gnu();
                    header.set_size(metadata.len());
                    header.set_mode(0o644);
                    header.set_cksum();
                    let entry_path = format!(
                        "data/{}/{}",
                        dir_path_str,
                        rel_path.to_string_lossy().replace('\\', "/")
                    );
                    tar.append_data(&mut header, entry_path, &mut f)?;
                }
            }
        }
    }
    tar.finish()?;
    Ok(())
}

pub async fn backup_to_local(db: &DatabaseConnection) -> Result<PathBuf> {
    let config_guard = get_system_backup_config()
        .ok_or_else(|| anyhow!("System backup config not initialized"))?;
    let config = config_guard.read().await;

    let local_dir = config.system_backup.get_local_backup_dir();
    let local_path = Path::new(&local_dir);
    if !local_path.exists() {
        tokio::fs::create_dir_all(local_path).await?;
    }

    let filename = format!(
        "backup_fileuni_{}.tar.gz",
        chrono::Local::now().format("%Y%m%d%H%M%S")
    );
    let output_path = local_path.join(&filename);

    create_backup_to_file(db, &output_path).await?;

    info!("Local backup created: {:?}", output_path);
    Ok(output_path)
}

pub async fn create_backup_stream(db: &DatabaseConnection) -> Result<Vec<u8>> {
    let config_guard = get_system_backup_config()
        .ok_or_else(|| anyhow!("System backup config not initialized"))?;
    let config = config_guard.read().await;
    let temp_dir_str = config.system_backup.get_temp_dir();
    let temp_path = Path::new(&temp_dir_str);

    let backup_file = temp_path.join(format!("backup_stream_{}.tar.gz", uuid::Uuid::now_v7()));
    create_backup_to_file(db, &backup_file).await?;

    let bytes = tokio::fs::read(&backup_file).await?;
    let _ = tokio::fs::remove_file(&backup_file).await;

    Ok(bytes)
}
fn should_exclude(path: &Path, patterns: &[Pattern]) -> bool {
    let path_str = path.to_string_lossy();
    for pattern in patterns {
        if pattern.matches(&path_str) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn pat(input: &str) -> Pattern {
        match Pattern::new(input) {
            Ok(v) => v,
            Err(e) => panic!("invalid glob pattern '{input}': {e}"),
        }
    }


    #[test]
    fn test_should_exclude_matches_wildcard() {
        let patterns = vec![pat("*.log")];
        assert!(should_exclude(
            &PathBuf::from("/var/log/app.log"),
            &patterns
        ));
        assert!(!should_exclude(
            &PathBuf::from("/var/log/app.txt"),
            &patterns
        ));
    }

    #[test]
    fn test_should_exclude_matches_directory() {
        let patterns = vec![pat("/tmp/**")];
        assert!(should_exclude(&PathBuf::from("/tmp/file.txt"), &patterns));
        assert!(should_exclude(
            &PathBuf::from("/tmp/subdir/file.txt"),
            &patterns
        ));
        assert!(!should_exclude(
            &PathBuf::from("/home/user/file.txt"),
            &patterns
        ));
    }

    #[test]
    fn test_should_exclude_multiple_patterns() {
        let patterns = vec![pat("*.tmp"), pat("*.bak"), pat("*.cache")];
        assert!(should_exclude(&PathBuf::from("/data/file.tmp"), &patterns));
        assert!(should_exclude(&PathBuf::from("/data/file.bak"), &patterns));
        assert!(should_exclude(
            &PathBuf::from("/data/file.cache"),
            &patterns
        ));
        assert!(!should_exclude(&PathBuf::from("/data/file.txt"), &patterns));
    }

    #[test]
    fn test_should_exclude_empty_patterns() {
        let patterns: Vec<Pattern> = vec![];
        assert!(!should_exclude(
            &PathBuf::from("/any/path/file.txt"),
            &patterns
        ));
    }

    #[test]
    fn test_should_exclude_exact_match() {
        let patterns = vec![pat("/etc/passwd")];
        assert!(should_exclude(&PathBuf::from("/etc/passwd"), &patterns));
        assert!(!should_exclude(
            &PathBuf::from("/etc/passwd.bak"),
            &patterns
        ));
    }

    #[test]
    fn test_should_exclude_question_mark_wildcard() {


        let patterns = vec![pat("**/file?.txt")];
        assert!(should_exclude(&PathBuf::from("/data/file1.txt"), &patterns));
        assert!(should_exclude(&PathBuf::from("/data/fileA.txt"), &patterns));
        assert!(!should_exclude(&PathBuf::from("/data/file.txt"), &patterns));
        assert!(!should_exclude(
            &PathBuf::from("/data/file12.txt"),
            &patterns
        ));
    }

    #[test]
    fn test_should_exclude_hidden_files() {

        let patterns = vec![pat("**/.*")];
        assert!(should_exclude(
            &PathBuf::from("/home/user/.gitignore"),
            &patterns
        ));
        assert!(should_exclude(&PathBuf::from("/home/user/.env"), &patterns));
        assert!(!should_exclude(
            &PathBuf::from("/home/user/config.toml"),
            &patterns
        ));
    }
}
