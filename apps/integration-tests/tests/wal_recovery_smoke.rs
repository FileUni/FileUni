mod common;

use std::env;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use chrono::Utc;
use common::{INITIAL_ADMIN_PASSWORD, TestServer, TestServerOptions};
use futures::{StreamExt, stream};
use reqwest::StatusCode;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Database, EntityTrait, QueryFilter, QueryOrder, Set,
    prelude::DateTimeWithTimeZone,
};
use serde_json::json;
use yh_filemanager_vfs_storage_hub::vfs::wal::{WalOperation, entity};

const INFLIGHT_WAL_FILE_SIZE: u64 = 1024 * 1024 * 1024;
const INFLIGHT_WAL_CHUNK_SIZE: usize = 4 * 1024 * 1024;

async fn connect_wal_database(server: &TestServer) -> Result<sea_orm::DatabaseConnection, String> {
    if env::var("FILEUNI_TEST_DB_BACKEND")
        .ok()
        .is_some_and(|value| matches!(value.to_ascii_lowercase().as_str(), "postgres" | "pgsql"))
    {
        let dsn = server
            .postgres_dsn()
            .ok_or_else(|| "missing effective postgres dsn for WAL smoke".to_string())?;
        return Database::connect(dsn)
            .await
            .map_err(|e| format!("failed to connect to postgres WAL test database '{dsn}': {e}"));
    }

    let db_path = server.runtime_dir().join("integration-test.db");
    let dsn = format!("sqlite://{}", db_path.to_string_lossy());
    Database::connect(&dsn).await.map_err(|e| {
        format!(
            "failed to connect to WAL sqlite database '{}': {e}",
            db_path.display()
        )
    })
}

async fn connect_wal_database_for_runtime(
    runtime_dir: &std::path::Path,
) -> Result<sea_orm::DatabaseConnection, String> {
    if env::var("FILEUNI_TEST_DB_BACKEND")
        .ok()
        .is_some_and(|value| matches!(value.to_ascii_lowercase().as_str(), "postgres" | "pgsql"))
    {
        let dsn = common::test_postgres_dsn_for_runtime(runtime_dir)?
            .ok_or_else(|| "missing effective postgres dsn for WAL runtime".to_string())?;
        return Database::connect(&dsn).await.map_err(|e| {
            format!("failed to connect to postgres WAL runtime database '{dsn}': {e}")
        });
    }

    let db_path = runtime_dir.join("integration-test.db");
    let dsn = format!("sqlite://{}", db_path.to_string_lossy());
    Database::connect(&dsn).await.map_err(|e| {
        format!(
            "failed to connect to WAL sqlite database '{}': {e}",
            db_path.display()
        )
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wal_recovery_smoke_recovers_seeded_create_and_delete_operations() -> Result<(), String> {
    let mut server = TestServer::start().await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;
    let delete_target = "/disk/wal-recovery/delete-me.txt";
    let recovered_dir = "/disk/wal-recovery/recovered-dir";

    client
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/wal-recovery" }),
        )
        .await?;
    client
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": delete_target,
                "content": "seed file for WAL delete recovery",
                "is_base64": false,
            }),
        )
        .await?;

    server.kill()?;

    seed_pending_wal(
        server.runtime_dir(),
        client.user_id(),
        WalOperation::Delete {
            path: delete_target.to_string(),
        },
    )
    .await?;
    seed_pending_wal(
        server.runtime_dir(),
        client.user_id(),
        WalOperation::CreateDir {
            path: recovered_dir.to_string(),
        },
    )
    .await?;

    server.restart().await?;

    wait_for_recovery_log(
        &server,
        "WAL recovery completed: 2 operations recovered, 0 failed",
    )
    .await?;

    let admin = server.login(INITIAL_ADMIN_PASSWORD).await?;
    common::expect_error(
        admin
            .get_raw_with_query("/api/v1/file/stat", &[("path", delete_target)])
            .await?,
        StatusCode::NOT_FOUND,
        "FILE_NOT_FOUND",
    )
    .await?;

    let recovered_dir_stat = admin
        .get_json_with_query("/api/v1/file/stat", &[("path", recovered_dir)])
        .await?;
    assert_eq!(recovered_dir_stat["path"].as_str(), Some(recovered_dir));
    assert_eq!(recovered_dir_stat["is_dir"].as_bool(), Some(true));

    admin
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/disk/wal-recovery/recovered-dir/post-restart-check.txt",
                "content": "service remains writable after WAL recovery",
                "is_base64": false,
            }),
        )
        .await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wal_recovery_smoke_handles_real_inflight_stream_upload_when_enabled() -> Result<(), String>
{
    if env::var("FILEUNI_TEST_ENABLE_WAL_INFLIGHT").ok().as_deref() != Some("1") {
        return Ok(());
    }

    let mut server = TestServer::start_with_options(
        TestServerOptions::web_api()
            .with_wal_min_size_bytes(1)
            .with_upload_max_file_size(INFLIGHT_WAL_FILE_SIZE + INFLIGHT_WAL_CHUNK_SIZE as u64),
    )
    .await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;
    let logical_path = "/disk/wal-recovery/inflight-upload.bin";
    let chunk_count = INFLIGHT_WAL_FILE_SIZE / INFLIGHT_WAL_CHUNK_SIZE as u64;
    let chunk = Bytes::from(vec![b'R'; INFLIGHT_WAL_CHUNK_SIZE]);

    client
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/wal-recovery" }),
        )
        .await?;

    let upload_stream =
        stream::iter((0..chunk_count).map(move |_| Ok::<Bytes, std::io::Error>(chunk.clone())))
            .boxed();
    let upload_client = client.clone();
    let upload_task = tokio::spawn(async move {
        upload_client
            .upload_raw_stream_raw(logical_path, INFLIGHT_WAL_FILE_SIZE, upload_stream)
            .await
    });

    wait_for_active_wal_for_path(server.runtime_dir(), logical_path).await?;
    if upload_task.is_finished() {
        return Err("upload finished before inflight WAL interception".to_string());
    }

    server.kill()?;

    let active_rows_before_restart =
        load_active_wal_rows_for_path(server.runtime_dir(), logical_path).await?;
    if active_rows_before_restart.is_empty() {
        return Err("expected active WAL rows before restart, found none".to_string());
    }

    let _ = upload_task.await;

    server.restart().await?;
    wait_until_no_active_wal_for_path(server.runtime_dir(), logical_path).await?;

    let admin = server.login(INITIAL_ADMIN_PASSWORD).await?;
    let stat_response = admin
        .get_raw_with_query("/api/v1/file/stat", &[("path", logical_path)])
        .await?;
    if stat_response.status() == StatusCode::OK {
        let stat = common::expect_success_data(stat_response).await?;
        if stat["size"].as_u64() != Some(INFLIGHT_WAL_FILE_SIZE) {
            return Err(format!(
                "inflight WAL recovery produced partial file instead of full-size file: {stat}"
            ));
        }
    } else {
        common::expect_error(stat_response, StatusCode::NOT_FOUND, "FILE_NOT_FOUND").await?;
    }

    admin
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/disk/wal-recovery/inflight-post-restart-check.txt",
                "content": "service remains writable after inflight WAL recovery",
                "is_base64": false,
            }),
        )
        .await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wal_recovery_smoke_repairs_copy_metadata_after_physical_copy() -> Result<(), String> {
    let mut server = TestServer::start_with_forced_wal().await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;
    let src_path = "/disk/wal-recovery-copy/source.txt";
    let dst_path = "/disk/wal-recovery-copy/copied.txt";
    let content = b"copy wal recovery payload".to_vec();

    client
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/wal-recovery-copy" }),
        )
        .await?;
    client.upload_raw(src_path, content.clone()).await?;

    server.kill()?;

    let runtime_vfs_dir = server.runtime_dir().join("vfs").join(client.user_id());
    std::fs::create_dir_all(runtime_vfs_dir.join("wal-recovery-copy")).map_err(|e| {
        format!(
            "failed to create physical copy destination directory '{}': {e}",
            runtime_vfs_dir.join("wal-recovery-copy").display()
        )
    })?;
    std::fs::copy(
        runtime_vfs_dir.join(src_path.trim_start_matches('/')),
        runtime_vfs_dir.join(dst_path.trim_start_matches('/')),
    )
    .map_err(|e| {
        format!(
            "failed to create physical copied file '{}': {e}",
            runtime_vfs_dir
                .join(dst_path.trim_start_matches('/'))
                .display()
        )
    })?;

    seed_wal_with_status(
        server.runtime_dir(),
        client.user_id(),
        WalOperation::Copy {
            src: src_path.to_string(),
            dst: dst_path.to_string(),
            protected: None,
        },
        "COPY",
        "physical_done",
    )
    .await?;

    server.restart().await?;
    wait_for_recovery_log(
        &server,
        "WAL recovery completed: 1 operations recovered, 0 failed",
    )
    .await?;

    let admin = server.login(INITIAL_ADMIN_PASSWORD).await?;
    let copied_stat = admin
        .get_json_with_query("/api/v1/file/stat", &[("path", dst_path)])
        .await?;
    assert_eq!(copied_stat["path"].as_str(), Some(dst_path));
    assert_eq!(copied_stat["size"].as_u64(), Some(content.len() as u64));
    assert_eq!(admin.download_file(dst_path).await?, content);

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wal_recovery_smoke_repairs_protected_copy_metadata_from_planned_copy_wal()
-> Result<(), String> {
    let mut server = TestServer::start_with_options(
        TestServerOptions::default()
            .with_wal_min_size_bytes(1)
            .with_enable_feature_modules(true),
    )
    .await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;
    let protected_root = "/disk/wal-protected";
    let src_dir = "/disk/wal-protected/src";
    let dst_dir = "/disk/wal-protected/dst";
    let dst_file = "/disk/wal-protected/dst/a.txt";
    let content = b"protected planned copy wal payload".to_vec();

    client
        .post_json("/api/v1/file/create-dir", json!({ "path": protected_root }))
        .await?;
    client
        .post_json(
            "/api/v1/file/protected-storage/enable",
            json!({ "root": protected_root }),
        )
        .await?;
    client
        .post_json("/api/v1/file/create-dir", json!({ "path": src_dir }))
        .await?;
    client
        .upload_raw("/disk/wal-protected/src/a.txt", content.clone())
        .await?;

    let copy_task = client
        .post_json(
            "/api/v1/file/copy",
            json!({
                "source_path": src_dir,
                "dest_path": dst_dir,
            }),
        )
        .await?;
    if copy_task
        .get("success")
        .and_then(serde_json::Value::as_bool)
        == Some(false)
    {
        return Err(format!(
            "protected copy returned failure payload: {copy_task}"
        ));
    }

    server.kill()?;

    let db = connect_wal_database(&server).await?;
    let wal_row = entity::Entity::find()
        .filter(entity::Column::OperationType.eq("COPY"))
        .order_by_desc(entity::Column::Id)
        .one(&db)
        .await
        .map_err(|e| format!("failed to query protected copy wal row: {e}"))?
        .ok_or_else(|| "expected COPY wal row for protected copy".to_string())?;

    let operation: WalOperation = serde_json::from_str(&wal_row.operation_data)
        .map_err(|e| format!("failed to parse protected copy wal payload: {e}"))?;
    let WalOperation::Copy {
        protected: Some(plan),
        ..
    } = operation
    else {
        return Err(format!(
            "expected protected planned COPY wal payload, got: {}",
            wal_row.operation_data
        ));
    };

    for entry in &plan.entries {
        if entry.is_dir {
            continue;
        }
        if let Some(backend_key) = entry.dst_backend_key.as_deref() {
            let exists =
                std::fs::metadata(server.runtime_dir().join("vfs").join(backend_key)).is_ok();
            if !exists {
                return Err(format!(
                    "expected protected copied backend blob to exist before restart: {}",
                    backend_key
                ));
            }
        }
    }

    let db = Arc::new(db);
    remove_file_index_paths(&db, client.user_id(), &[dst_dir, dst_file]).await?;
    set_wal_status(&db, wal_row.id, "physical_done").await?;

    server.restart().await?;
    wait_for_recovery_log(
        &server,
        "WAL recovery completed: 1 operations recovered, 0 failed",
    )
    .await?;

    let admin = server.login(INITIAL_ADMIN_PASSWORD).await?;
    let copied_stat = admin
        .get_json_with_query("/api/v1/file/stat", &[("path", dst_file)])
        .await?;
    assert_eq!(copied_stat["path"].as_str(), Some(dst_file));
    assert_eq!(admin.download_file(dst_file).await?, content);

    Ok(())
}

async fn seed_pending_wal(
    runtime_dir: &std::path::Path,
    user_id: &str,
    operation: WalOperation,
) -> Result<(), String> {
    let operation_type = operation.as_str().to_string();
    seed_wal_with_status(runtime_dir, user_id, operation, &operation_type, "pending").await
}

async fn seed_wal_with_status(
    runtime_dir: &std::path::Path,
    user_id: &str,
    operation: WalOperation,
    operation_type: &str,
    status: &str,
) -> Result<(), String> {
    let db = connect_wal_database_for_runtime(runtime_dir).await?;
    let now: DateTimeWithTimeZone = Utc::now().fixed_offset();
    let operation_data = serde_json::to_string(&operation)
        .map_err(|e| format!("failed to serialize WAL operation for test seeding: {e}"))?;

    entity::ActiveModel {
        user_id: Set(user_id.to_string()),
        operation_type: Set(operation_type.to_string()),
        operation_data: Set(operation_data),
        status: Set(status.to_string()),
        failure_reason: Set(None),
        created_at: Set(now),
        updated_at: Set(now),
        completed_at: Set(None),
        ..Default::default()
    }
    .insert(&db)
    .await
    .map_err(|e| format!("failed to insert seeded WAL row: {e}"))?;

    Ok(())
}

async fn wait_for_recovery_log(server: &TestServer, expected_fragment: &str) -> Result<(), String> {
    for _ in 0..40 {
        if server.server_logs().contains(expected_fragment) {
            return Ok(());
        }

        tokio::time::sleep(Duration::from_millis(250)).await;
    }

    let wal_rows = load_wal_rows(server.runtime_dir()).await?;

    Err(format!(
        "timed out waiting for WAL recovery log fragment '{}'
wal rows:
{}
server logs:
{}",
        expected_fragment,
        wal_rows,
        server.server_logs()
    ))
}

async fn load_wal_rows(runtime_dir: &std::path::Path) -> Result<String, String> {
    let db = connect_wal_database_for_runtime(runtime_dir).await?;
    let rows = entity::Entity::find()
        .filter(entity::Column::Status.ne("completed"))
        .all(&db)
        .await
        .map_err(|e| format!("failed to load WAL rows: {e}"))?;
    Ok(rows
        .into_iter()
        .map(|row| {
            format!(
                "id={} type={} status={} failure={:?} data={}",
                row.id, row.operation_type, row.status, row.failure_reason, row.operation_data
            )
        })
        .collect::<Vec<_>>()
        .join("\n"))
}

async fn wait_for_active_wal_for_path(
    runtime_dir: &std::path::Path,
    logical_path: &str,
) -> Result<(), String> {
    for _ in 0..600 {
        if !load_active_wal_rows_for_path(runtime_dir, logical_path)
            .await?
            .is_empty()
        {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    Err(format!(
        "timed out waiting for active WAL rows for path '{}'",
        logical_path
    ))
}

async fn wait_until_no_active_wal_for_path(
    runtime_dir: &std::path::Path,
    logical_path: &str,
) -> Result<(), String> {
    for _ in 0..400 {
        if load_active_wal_rows_for_path(runtime_dir, logical_path)
            .await?
            .is_empty()
        {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    Err(format!(
        "timed out waiting for active WAL rows to clear for path '{}'",
        logical_path
    ))
}

async fn load_active_wal_rows_for_path(
    runtime_dir: &std::path::Path,
    logical_path: &str,
) -> Result<Vec<entity::Model>, String> {
    let db = connect_wal_database_for_runtime(runtime_dir).await?;
    entity::Entity::find()
        .filter(entity::Column::Status.ne("completed"))
        .filter(entity::Column::OperationType.is_in(["WRITE", "COPY"]))
        .all(&db)
        .await
        .map_err(|e| format!("failed to load active WAL rows for '{}': {e}", logical_path))
        .map(|rows| {
            rows.into_iter()
                .filter(|row| row.operation_data.contains(logical_path))
                .collect()
        })
}

async fn remove_file_index_paths(
    db: &Arc<sea_orm::DatabaseConnection>,
    user_id: &str,
    paths: &[&str],
) -> Result<(), String> {
    let index_service =
        yh_filemanager_vfs_storage_hub::business::services::FileIndexService::new(Arc::clone(db));
    for path in paths {
        index_service
            .delete_file(user_id, path)
            .await
            .map_err(|e| format!("failed to delete file index path '{}': {e}", path))?;
    }
    Ok(())
}

async fn set_wal_status(
    db: &Arc<sea_orm::DatabaseConnection>,
    wal_id: i64,
    status: &str,
) -> Result<(), String> {
    let now: DateTimeWithTimeZone = Utc::now().fixed_offset();
    entity::ActiveModel {
        id: Set(wal_id),
        status: Set(status.to_string()),
        updated_at: Set(now),
        completed_at: Set(None),
        ..Default::default()
    }
    .update(db.as_ref())
    .await
    .map_err(|e| format!("failed to update wal row status: {e}"))?;
    Ok(())
}
