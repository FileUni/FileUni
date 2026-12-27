use crate::config::get_system_backup_config;
use crate::registry::restore_table;
use anyhow::{Result, anyhow};
use flate2::read::GzDecoder;
use sea_orm::sqlx::postgres::PgConnectOptions;
use sea_orm::sqlx::sqlite::SqliteConnectOptions;
use sea_orm::{ConnectOptions, Database, DatabaseConnection, TransactionTrait};
use std::path::Path;
use tar::Archive;
use tracing::info;

async fn open_restore_connection() -> Result<DatabaseConnection> {
    let manager = yh_database::get_database_config_manager()
        .ok_or_else(|| anyhow!("Database config manager not initialized"))?;
    let runtime = manager.get_pool_runtime_config().await;
    match runtime {
        yh_database::config::DatabasePoolRuntimeConfig::Sqlite(sc) => {
            let dsn =
                yh_config_infra::utils::resolve_sqlite_dsn_against_runtime_dir(sc.db_dsn.as_ref());
            yh_database::connection::ensure_sqlite_ready_for_dsn(&dsn, false)
                .await
                .map_err(|e| anyhow!(e))?;
            let mut options = ConnectOptions::new(&dsn);
            options
                .max_connections(1)
                .min_connections(1)
                .connect_timeout(std::time::Duration::from_secs(sc.connect_timeout))
                .idle_timeout(std::time::Duration::from_secs(sc.idle_timeout))
                .max_lifetime(std::time::Duration::from_secs(sc.max_lifetime))
                .sqlx_logging(false)
                .map_sqlx_sqlite_opts(move |opts: SqliteConnectOptions| opts.foreign_keys(false));
            Ok(Database::connect(options).await?)
        }
        yh_database::config::DatabasePoolRuntimeConfig::Postgres(pc) => {
            let mut options = ConnectOptions::new(pc.db_dsn.as_ref());
            options
                .max_connections(1)
                .min_connections(1)
                .connect_timeout(std::time::Duration::from_secs(pc.connect_timeout))
                .idle_timeout(std::time::Duration::from_secs(pc.idle_timeout))
                .max_lifetime(std::time::Duration::from_secs(pc.max_lifetime))
                .sqlx_logging(false)
                .map_sqlx_postgres_opts(move |opts: PgConnectOptions| {
                    let mut startup_options =
                        vec![("session_replication_role", "replica".to_string())];
                    if pc.statement_timeout_seconds > 0 {
                        startup_options.push((
                            "statement_timeout",
                            format!("{}ms", pc.statement_timeout_seconds.saturating_mul(1000)),
                        ));
                    }
                    if pc.lock_timeout > 0 {
                        startup_options.push(("lock_timeout", format!("{}ms", pc.lock_timeout)));
                    }
                    opts.options(startup_options)
                });
            Ok(Database::connect(options).await?)
        }
    }
}


pub async fn restore_backup(_db: &DatabaseConnection, backup_data: &[u8]) -> Result<()> {
    let config_guard = get_system_backup_config()
        .ok_or_else(|| anyhow!("System backup config not initialized"))?;
    let config = config_guard.read().await;
    let temp_dir_str = config.system_backup.get_temp_dir();
    let temp_dir = Path::new(&temp_dir_str);


    let restore_id = chrono::Local::now().format("%Y%m%d%H%M%S").to_string();
    let restore_temp = temp_dir.join(format!("restore_{}", restore_id));
    if !restore_temp.exists() {
        tokio::fs::create_dir_all(&restore_temp).await?;
    }
    let backup_data_owned = backup_data.to_vec();
    let restore_temp_inner = restore_temp.to_owned();

    tokio::task::spawn_blocking(move || {
        let cursor = std::io::Cursor::new(backup_data_owned);
        let decoder = GzDecoder::new(cursor);
        let mut archive = Archive::new(decoder);
        for entry in archive.entries()? {
            let mut entry = entry?;
            let path = entry.path()?.to_path_buf();


            if path
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
            {
                return Err(anyhow!(
                    "Path traversal detected in backup file: {:?}",
                    path
                ));
            }

            let dest = restore_temp_inner.join(&path);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            entry.unpack(dest)?;
        }
        Ok::<(), anyhow::Error>(())
    })
    .await??;

    let restore_db = open_restore_connection().await?;

    let txn = restore_db.begin().await?;

    let tables_dir = restore_temp.join("tables");
    if tables_dir.exists() {
        let mut entries = tokio::fs::read_dir(tables_dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "msgpack") {
                let table_name = match path.file_stem().and_then(|s| s.to_str()) {
                    Some(v) => v,
                    None => {
                        return Err(anyhow!("Invalid table backup file name: {:?}", path));
                    }
                };
                info!("Restoring database table: {}", table_name);
                let mut file = tokio::fs::File::open(&path).await?;
                restore_table(table_name, &txn, &mut file).await?;
            }
        }
    }

    txn.commit().await?;
    let _ = restore_db.close().await;
    info!("Database restore completed successfully");

    let config_backup_dir = restore_temp.join("config");
    if config_backup_dir.exists() {
        let mut entries = tokio::fs::read_dir(config_backup_dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.is_file() {
                let filename = path.file_name().ok_or_else(|| {
                    anyhow!("Invalid config filename in backup archive: {:?}", path)
                })?;
                info!("Restoring config file: {:?}", filename);
                tokio::fs::copy(&path, filename).await?;
            }
        }
    }

    let data_dir = restore_temp.join("data");
    if data_dir.exists() {

        restore_dir_recursive(&data_dir, Path::new(".")).await?;
    }

    let _ = tokio::fs::remove_dir_all(&restore_temp).await;
    info!("System restore completed successfully");
    Ok(())
}
#[async_recursion::async_recursion]
async fn restore_dir_recursive(src: &Path, dst_base: &Path) -> Result<()> {
    let mut entries = tokio::fs::read_dir(src).await?;
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        let name = path
            .file_name()
            .ok_or_else(|| anyhow!("Invalid file name during restore: {:?}", path))?;
        let dest = dst_base.join(name);

        if path.is_dir() {
            if !dest.exists() {
                tokio::fs::create_dir_all(&dest).await?;
            }
            restore_dir_recursive(&path, &dest).await?;
        } else {
            if let Some(parent) = dest.parent()
                && !parent.exists()
            {
                tokio::fs::create_dir_all(parent).await?;
            }
            tokio::fs::copy(&path, &dest).await?;
        }
    }
    Ok(())
}
