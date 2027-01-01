mod common;

use common::{INITIAL_ADMIN_PASSWORD, TestServer, TestServerOptions};
use sea_orm::{ConnectionTrait, Database, DbBackend, Statement};
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn debug_search_probe() -> Result<(), String> {
    let server = TestServer::start_with_options(
        TestServerOptions::web_api().with_enable_file_compress(true),
    )
    .await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;

    client
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/pg-contract-suite" }),
        )
        .await?;
    client
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/pg-contract-suite/alpha" }),
        )
        .await?;
    client
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/pg-contract-suite/beta" }),
        )
        .await?;

    for (path, body) in [
        (
            "/disk/pg-contract-suite/Alpha-Report.txt",
            b"pg-search-alpha".to_vec(),
        ),
        (
            "/disk/pg-contract-suite/alpha-notes.md",
            b"pg-search-beta".to_vec(),
        ),
        (
            "/disk/pg-contract-suite/alpha/shared.txt",
            b"pg-shared-alpha".to_vec(),
        ),
        (
            "/disk/pg-contract-suite/beta/shared.txt",
            b"pg-shared-beta".to_vec(),
        ),
    ] {
        client.upload_raw(path, body).await?;
    }

    let search_page = client
        .get_json_with_query(
            "/api/v1/file/search",
            &[
                ("keyword", "ALPHA"),
                ("path", "/disk/pg-contract-suite"),
                ("page", "1"),
                ("page_size", "20"),
                ("sort_by", "name"),
                ("order", "asc"),
            ],
        )
        .await?;
    println!("search_page={search_page}");

    let sqlite_dsn = format!(
        "sqlite://{}",
        server
            .runtime_dir()
            .join("integration-test.db")
            .to_string_lossy()
    );
    let db = Database::connect(&sqlite_dsn)
        .await
        .map_err(|e| format!("connect db failed: {e}"))?;
    let rows = db
        .query_all(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT path, name, is_dir FROM yh_vfs_file_index WHERE row_deleted_at IS NULL AND file_trashed_at IS NULL ORDER BY path".to_string(),
        ))
        .await
        .map_err(|e| format!("query db failed: {e}"))?;
    for row in rows {
        let path: String = row.try_get("", "path").map_err(|e| e.to_string())?;
        let name: String = row.try_get("", "name").map_err(|e| e.to_string())?;
        let is_dir: bool = row.try_get("", "is_dir").map_err(|e| e.to_string())?;
        println!("index_row path={path} name={name:?} is_dir={is_dir}");
    }

    let alpha_rows = db
        .query_all(Statement::from_string(
            DbBackend::Sqlite,
            format!(
                "SELECT path, name, is_dir FROM yh_vfs_file_index WHERE user_id = '{}' AND row_deleted_at IS NULL AND file_trashed_at IS NULL AND (path = '/pg-contract-suite' OR path LIKE '/pg-contract-suite/%') AND (lower(name) LIKE '%alpha%' OR lower(path) LIKE '%alpha%') ORDER BY is_dir DESC, name ASC, path ASC",
                client.user_id(),
            ),
        ))
        .await
        .map_err(|e| format!("query alpha rows failed: {e}"))?;
    for row in alpha_rows {
        let path: String = row.try_get("", "path").map_err(|e| e.to_string())?;
        let name: String = row.try_get("", "name").map_err(|e| e.to_string())?;
        let is_dir: bool = row.try_get("", "is_dir").map_err(|e| e.to_string())?;
        println!("alpha_sql_row path={path} name={name:?} is_dir={is_dir}");
    }

    Ok(())
}
