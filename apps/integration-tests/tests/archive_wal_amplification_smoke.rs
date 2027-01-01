mod common;

use common::{INITIAL_ADMIN_PASSWORD, TestServer, TestServerOptions};
use serde_json::Value;
use std::process::Command;
use tokio::time::{Duration, sleep};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn archive_wal_amplification_smoke_tracks_sqlite_wal_growth_for_many_file_decompress()
-> Result<(), String> {
    let server = TestServer::start_with_options(
        TestServerOptions::web_api()
            .with_enable_file_compress(true)
            .with_upload_max_file_size(256 * 1024),
    )
    .await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;

    let archive_bytes = build_many_files_7z(160)?;
    client
        .upload_raw("/disk/wal-archive-suite-many.7z", archive_bytes)
        .await?;
    client
        .post_json(
            "/api/v1/file/create-dir",
            serde_json::json!({ "path": "/disk/wal-archive-out" }),
        )
        .await?;

    let wal_path = server.runtime_dir().join("integration-test.db-wal");
    let wal_before = file_size_or_zero(&wal_path);
    let logs_before = server.server_logs();

    let payload = client
        .post_json(
            "/api/v1/file/batch-decompress",
            serde_json::json!({
                "paths": ["/disk/wal-archive-suite-many.7z"],
                "target_path": "/disk/wal-archive-out",
                "overwrite": true,
                "delete_archive": false,
            }),
        )
        .await?;
    let task_id = payload
        .get("task_id")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("batch decompress response missing task_id: {payload}"))?
        .to_string();
    let task = wait_for_task_terminal_state(&client, &task_id).await?;
    if task["status"].as_str() != Some("success") {
        return Err(format!(
            "expected batch decompress task to succeed, got: {task}"
        ));
    }

    let list = client
        .get_json_with_query("/api/v1/file/list", &[("path", "/disk/wal-archive-out")])
        .await?;
    let total = list
        .get("pagination")
        .and_then(|value| value.get("total"))
        .and_then(Value::as_i64)
        .ok_or_else(|| format!("expected pagination total in directory listing, got: {list}"))?;
    if total != 160 {
        return Err(format!(
            "expected 160 decompressed files, got total={total}: {list}"
        ));
    }

    let wal_after = file_size_or_zero(&wal_path);
    if wal_after < wal_before {
        return Err(format!(
            "expected sqlite wal to stay same or grow after decompress, before={} after={}",
            wal_before, wal_after
        ));
    }

    let logs_after = server.server_logs();
    let new_logs = logs_after
        .strip_prefix(&logs_before)
        .unwrap_or(logs_after.as_str());
    if new_logs.contains("sync_index_internal") || new_logs.contains("Background sync") {
        return Err(format!(
            "expected decompress path to avoid extra sync_index passes, new logs were:\n{}",
            new_logs
        ));
    }

    Ok(())
}

fn build_many_files_7z(file_count: usize) -> Result<Vec<u8>, String> {
    let temp_dir = tempfile::tempdir().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let source_dir = temp_dir.path().join("src");
    std::fs::create_dir_all(&source_dir)
        .map_err(|e| format!("failed to create source dir: {e}"))?;
    for index in 0..file_count {
        let file_path = source_dir.join(format!("bulk-file-{index:03}.txt"));
        std::fs::write(&file_path, format!("payload-{index:03}"))
            .map_err(|e| format!("failed to write source file '{}': {e}", file_path.display()))?;
    }
    let archive_path = temp_dir.path().join("bulk.7z");
    let status = Command::new("7z")
        .args([
            "a",
            "-t7z",
            "-mx=0",
            archive_path
                .to_str()
                .ok_or_else(|| "archive path is not valid UTF-8".to_string())?,
            ".",
        ])
        .current_dir(&source_dir)
        .status()
        .map_err(|e| format!("failed to launch 7z command: {e}"))?;
    if !status.success() {
        return Err(format!(
            "7z command failed while building test archive: {status}"
        ));
    }
    std::fs::read(&archive_path).map_err(|e| {
        format!(
            "failed to read generated 7z archive '{}': {e}",
            archive_path.display()
        )
    })
}

fn file_size_or_zero(path: &std::path::Path) -> u64 {
    std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
}

async fn wait_for_task_terminal_state(
    client: &common::AuthenticatedClient,
    task_id: &str,
) -> Result<Value, String> {
    for _ in 0..60 {
        let task = client
            .get_json(&format!("/api/v1/file/task/{task_id}"))
            .await?;
        let status = task
            .get("status")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("task payload missing status: {task}"))?;
        match status {
            "success" | "failed" | "interrupted" => return Ok(task),
            "pending" | "running" | "queued" | "preparing" | "compressing" | "decompressing"
            | "extracting" | "finalizing" => sleep(Duration::from_millis(200)).await,
            other => {
                return Err(format!(
                    "task payload returned unexpected status '{other}': {task}"
                ));
            }
        }
    }
    Err(format!(
        "task {task_id} did not reach a terminal state in time"
    ))
}
