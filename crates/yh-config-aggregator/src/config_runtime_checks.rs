use redis::Commands;
use sea_orm::sea_query::{Alias, ColumnDef, Expr, Query, Table};
use sea_orm::{ConnectionTrait, Database, DbBackend};
use serde::Deserialize;
use utoipa::ToSchema;

#[derive(Debug, Deserialize, ToSchema)]
pub struct DbCheckRequest {
    pub db_type: String,
    pub connection_string: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct KvCheckRequest {
    pub kv_type: String,
    pub connection_string: String,
}

pub async fn verify_database_roundtrip(
    db_type: &str,
    connection_string: &str,
) -> Result<(), String> {
    let effective_connection_string = if connection_string.starts_with("sqlite") {
        yh_config_infra::utils::resolve_sqlite_dsn_against_runtime_dir(connection_string)
    } else {
        connection_string.to_string()
    };

    let (sqlite_path, existed_before) = if effective_connection_string.starts_with("sqlite") {
        let sqlite_path =
            yh_database::connection::sqlite_path_from_dsn(&effective_connection_string);
        let existed_before = match &sqlite_path {
            Some(path) => tokio::fs::try_exists(path)
                .await
                .map_err(|e| format!("Failed to inspect SQLite path existence: {}", e))?,
            None => true,
        };
        yh_database::connection::ensure_sqlite_ready_for_dsn(&effective_connection_string, false)
            .await
            .map_err(|e| format!("DB_CONNECT_FAILED: {}", e))?;
        (sqlite_path, existed_before)
    } else {
        (None, true)
    };

    let db = Database::connect(&effective_connection_string)
        .await
        .map_err(|e| format!("Database connection failed: {}", e))?;

    let table_name = format!(
        "yh_shared_config_db_check_{}",
        chrono::Utc::now().timestamp_millis()
    );
    let backend = if db_type.eq_ignore_ascii_case("sqlite") {
        DbBackend::Sqlite
    } else {
        DbBackend::Postgres
    };

    let test_result = async {
        let mut id_column = ColumnDef::new(Alias::new("id"));
        if backend == DbBackend::Sqlite {
            id_column.integer().not_null().primary_key();
        } else {
            id_column.big_integer().not_null().primary_key();
        }
        let create_stmt = Table::create()
            .table(Alias::new(&table_name))
            .col(id_column)
            .col(ColumnDef::new(Alias::new("v")).text().not_null())
            .to_owned();
        db.execute(backend.build(&create_stmt))
            .await
            .map_err(|e| format!("Database create table test failed: {}", e))?;

        let insert_stmt = Query::insert()
            .into_table(Alias::new(&table_name))
            .columns([Alias::new("id"), Alias::new("v")])
            .values_panic([Expr::val(1).into(), Expr::val("ok").into()])
            .to_owned();
        db.execute(backend.build(&insert_stmt))
            .await
            .map_err(|e| format!("Database write test failed: {}", e))?;

        let drop_stmt = Table::drop().table(Alias::new(&table_name)).to_owned();
        db.execute(backend.build(&drop_stmt))
            .await
            .map_err(|e| format!("Database cleanup test failed: {}", e))?;

        Ok::<(), String>(())
    }
    .await;

    let _ = db.close().await;
    if let Some(path) = sqlite_path.as_deref()
        && !existed_before
    {
        let _ = tokio::fs::remove_file(path).await;
        let _ = yh_database::connection::cleanup_sqlite_wal_shm(path, true).await;
    }

    test_result
}

pub async fn verify_kv_connection(kv_type: &str, connection_string: &str) -> Result<(), String> {
    if connection_string.trim().is_empty() {
        return Err("Connection string is empty".to_string());
    }

    let conn = connection_string.to_string();
    let kv_type = kv_type.to_string();
    tokio::task::spawn_blocking(move || -> Result<(), String> {
        let client =
            redis::Client::open(conn.as_str()).map_err(|e| format!("Invalid Redis URL: {}", e))?;
        let mut connection = client
            .get_connection()
            .map_err(|e| format!("Failed to connect to {}: {}", kv_type, e))?;
        let key = format!(
            "fileuni:shared-config:test:{}",
            chrono::Utc::now().timestamp_millis()
        );
        let _: () = connection
            .set(&key, "ok")
            .map_err(|e| format!("Failed to write to {}: {}", kv_type, e))?;
        let value: String = connection
            .get(&key)
            .map_err(|e| format!("Failed to read from {}: {}", kv_type, e))?;
        if value != "ok" {
            return Err(format!("Unexpected {} test value returned", kv_type));
        }
        let _: () = connection
            .del(&key)
            .map_err(|e| format!("Failed to delete {} test key: {}", kv_type, e))?;
        Ok(())
    })
    .await
    .map_err(|e| format!("KV check task failed: {}", e))?
}
