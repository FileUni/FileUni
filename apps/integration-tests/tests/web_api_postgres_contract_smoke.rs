mod common;

use common::{INITIAL_ADMIN_PASSWORD, TestServer, TestServerOptions};
use flate2::Compression;
use flate2::write::GzEncoder;
use serde_json::{Value, json};
use std::io::Write;
use tokio::time::{Duration, sleep};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_postgres_contract_smoke_covers_search_and_archive_behavior() -> Result<(), String>
{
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
                ("page_size", "1"),
                ("sort_by", "name"),
                ("order", "asc"),
            ],
        )
        .await?;
    let page_one_items = search_page
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("search response missing data: {search_page}"))?;
    if page_one_items.len() != 1 {
        return Err(format!(
            "expected one paginated search result on page one, got: {search_page}"
        ));
    }
    let page_one_name = page_one_items[0]["name"]
        .as_str()
        .ok_or_else(|| format!("search page one item missing name: {search_page}"))?
        .to_string();
    let pagination = search_page
        .get("pagination")
        .ok_or_else(|| format!("search response missing pagination: {search_page}"))?;
    assert_number_field(pagination, "total", 4)?;
    assert_bool_field(pagination, "has_next", true)?;

    let search_page_two = client
        .get_json_with_query(
            "/api/v1/file/search",
            &[
                ("keyword", "ALPHA"),
                ("path", "/disk/pg-contract-suite"),
                ("page", "2"),
                ("page_size", "1"),
                ("sort_by", "name"),
                ("order", "asc"),
            ],
        )
        .await?;
    let search_page_two_items = search_page_two
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("search page 2 missing data: {search_page_two}"))?;
    if search_page_two_items.len() != 1 {
        return Err(format!(
            "expected one paginated search result, got: {search_page_two}"
        ));
    }
    let page_two_name = search_page_two_items[0]["name"]
        .as_str()
        .ok_or_else(|| format!("search page two item missing name: {search_page_two}"))?;
    if !page_two_name.to_ascii_lowercase().contains("alpha") || page_two_name == page_one_name {
        return Err(format!(
            "expected second page to contain a different alpha match, got: {search_page_two}"
        ));
    }

    let compress_payload = client
        .post_json(
            "/api/v1/file/batch-compress",
            json!({
                "paths": [
                    "/disk/pg-contract-suite/alpha/shared.txt",
                    "/disk/pg-contract-suite/beta/shared.txt"
                ],
                "format": "zip",
                "delete_source": false,
            }),
        )
        .await?;
    let archive_path = compress_payload
        .get("target_path")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("batch compress response missing target_path: {compress_payload}"))?
        .to_string();
    let compress_task_id = compress_payload
        .get("task_id")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("batch compress response missing task_id: {compress_payload}"))?
        .to_string();
    let compress_task = wait_for_task_terminal_state(&client, &compress_task_id).await?;
    if compress_task["status"].as_str() != Some("success") {
        return Err(format!(
            "expected postgres batch compress task to succeed, got: {compress_task}"
        ));
    }

    let compress_all_payload = client
        .post_json(
            "/api/v1/file/batch-compress-all",
            json!({
                "paths": [
                    "/disk/pg-contract-suite/alpha/shared.txt",
                    "/disk/pg-contract-suite/beta/shared.txt"
                ],
                "format": "zip",
            }),
        )
        .await?;
    let compress_all_task_id = compress_all_payload
        .get("task_id")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("batch compress all missing task_id: {compress_all_payload}"))?
        .to_string();
    let compress_all_target = compress_all_payload
        .get("target_path")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("batch compress all missing target_path: {compress_all_payload}"))?;
    if compress_all_target != "/disk/archive.zip" {
        return Err(format!(
            "expected batch_compress_all to target /archive.zip, got: {compress_all_payload}"
        ));
    }
    let compress_all_task = wait_for_task_terminal_state(&client, &compress_all_task_id).await?;
    if compress_all_task["status"].as_str() != Some("success") {
        return Err(format!(
            "expected batch_compress_all task to succeed, got: {compress_all_task}"
        ));
    }

    let archive_entries = client
        .get_json_with_query(
            "/api/v1/file/archive/list",
            &[("path", archive_path.as_str())],
        )
        .await?;
    let archive_list = archive_entries
        .as_array()
        .ok_or_else(|| format!("expected archive list array, got: {archive_entries}"))?;
    let archive_names: std::collections::HashSet<String> = archive_list
        .iter()
        .filter_map(|item| item.get("path").and_then(Value::as_str))
        .map(ToOwned::to_owned)
        .collect();
    if !archive_names.contains("shared.txt") || !archive_names.contains("shared (2).txt") {
        return Err(format!(
            "expected archive entries to preserve duplicate names, got: {archive_entries}"
        ));
    }

    client
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/pg-contract-suite/extracted" }),
        )
        .await?;
    client
        .upload_raw(
            "/disk/pg-contract-suite/extracted/shared.txt",
            b"existing-postgres-target".to_vec(),
        )
        .await?;

    let decompress_payload = client
        .post_json(
            "/api/v1/file/batch-decompress",
            json!({
                "paths": [archive_path],
                "target_path": "/disk/pg-contract-suite/extracted",
                "overwrite": false,
                "delete_archive": false,
            }),
        )
        .await?;
    let decompress_task_id = decompress_payload
        .get("task_id")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("batch decompress response missing task_id: {decompress_payload}"))?
        .to_string();
    let decompress_task = wait_for_task_terminal_state(&client, &decompress_task_id).await?;
    if decompress_task["status"].as_str() != Some("success") {
        return Err(format!(
            "expected postgres batch decompress task to succeed, got: {decompress_task}"
        ));
    }

    let existing_target = client
        .download_file("/disk/pg-contract-suite/extracted/shared.txt")
        .await?;
    if existing_target != b"existing-postgres-target".to_vec() {
        return Err(format!(
            "expected overwrite=false to preserve postgres target, got: {:?}",
            String::from_utf8_lossy(&existing_target)
        ));
    }

    let duplicate_target = client
        .download_file("/disk/pg-contract-suite/extracted/shared (2).txt")
        .await?;
    if duplicate_target != b"pg-shared-beta".to_vec() {
        return Err(format!(
            "expected duplicate postgres archive entry to survive, got: {:?}",
            String::from_utf8_lossy(&duplicate_target)
        ));
    }

    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(b"postgres gzip payload")
        .map_err(|e| format!("failed to write gzip payload: {e}"))?;
    let gzip_archive = encoder
        .finish()
        .map_err(|e| format!("failed to finish gzip payload: {e}"))?;
    client
        .upload_raw("/disk/pg-contract-suite/plain.txt.gz", gzip_archive)
        .await?;
    let gzip_task = client
        .post_json(
            "/api/v1/file/batch-decompress",
            json!({
                "paths": ["/disk/pg-contract-suite/plain.txt.gz"],
                "target_path": "/disk/pg-contract-suite/gzip-out",
                "overwrite": true,
                "delete_archive": false,
            }),
        )
        .await?;
    let gzip_task_id = gzip_task
        .get("task_id")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("gzip decompress response missing task_id: {gzip_task}"))?
        .to_string();
    let gzip_done = wait_for_task_terminal_state(&client, &gzip_task_id).await?;
    if gzip_done["status"].as_str() != Some("success") {
        return Err(format!(
            "expected gzip decompress task to succeed, got: {gzip_done}"
        ));
    }
    let gzip_output = client
        .download_file("/disk/pg-contract-suite/gzip-out/plain.txt")
        .await?;
    if gzip_output != b"postgres gzip payload".to_vec() {
        return Err(format!(
            "expected gzip output payload to match, got: {:?}",
            String::from_utf8_lossy(&gzip_output)
        ));
    }

    Ok(())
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

fn assert_bool_field(value: &Value, field: &str, expected: bool) -> Result<(), String> {
    if value.get(field).and_then(Value::as_bool) != Some(expected) {
        return Err(format!(
            "expected bool field '{field}' to be {expected}, got: {value}"
        ));
    }
    Ok(())
}

fn assert_number_field(value: &Value, field: &str, expected: i64) -> Result<(), String> {
    if value.get(field).and_then(Value::as_i64) != Some(expected) {
        return Err(format!(
            "expected number field '{field}' to be {expected}, got: {value}"
        ));
    }
    Ok(())
}
