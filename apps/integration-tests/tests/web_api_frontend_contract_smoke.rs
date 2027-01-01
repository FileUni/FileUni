mod common;

use common::{INITIAL_ADMIN_PASSWORD, TestServer, TestServerOptions};
use flate2::Compression;
use flate2::write::GzEncoder;
use serde_json::{Value, json};
use std::io::Write;
use tokio::time::{Duration, sleep};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_frontend_contract_smoke_covers_capabilities_upload_share_and_task_shapes()
-> Result<(), String> {
    let server = TestServer::start().await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;

    let capabilities = client
        .get_json("/api/v1/system/backend-capabilities-handshake")
        .await?;
    assert_bool_field(&capabilities, "is_config_set_mode", false)?;
    assert_string_field(&capabilities, "runtime_os")?;
    assert_string_field(&capabilities, "jsdelivr_mirror_base")?;
    assert_string_field(&capabilities, "default_login_route")?;
    let thumbnail = capabilities
        .get("thumbnail")
        .ok_or_else(|| format!("capabilities missing thumbnail object: {capabilities}"))?;
    assert_bool_field_exists(thumbnail, "enabled")?;
    assert_bool_field_exists(thumbnail, "image")?;
    assert_bool_field_exists(thumbnail, "video")?;
    assert_bool_field_exists(thumbnail, "pdf")?;
    assert_bool_field_exists(thumbnail, "office")?;
    assert_bool_field_exists(thumbnail, "text")?;
    assert_bool_field_exists(thumbnail, "tex")?;
    assert_bool_field_exists(thumbnail, "model3d")?;

    let suite_dir = "/disk/frontend-contract-suite";
    let uploaded_file = "/disk/frontend-contract-suite/uploaded.txt";
    let copied_dir = "/disk/frontend-contract-suite/copied";
    let copied_file = "/disk/frontend-contract-suite/copied/uploaded.txt";
    let uploaded_body = b"frontend contract upload payload".to_vec();

    client
        .post_json("/api/v1/file/create-dir", json!({ "path": suite_dir }))
        .await?;

    let uploaded = client
        .upload_raw(uploaded_file, uploaded_body.clone())
        .await?;
    assert_string_field(&uploaded, "name")?;
    assert_string_field(&uploaded, "path")?;
    assert_string_field(&uploaded, "modified")?;
    assert_bool_field(&uploaded, "is_dir", false)?;
    assert_number_field(&uploaded, "size", uploaded_body.len() as i64)?;
    assert_number_field(&uploaded, "favorite_color", 0)?;
    assert_eq!(uploaded["path"].as_str(), Some(uploaded_file));
    assert_eq!(uploaded["name"].as_str(), Some("uploaded.txt"));

    let created_share = client
        .post_json(
            "/api/v1/file/shares/create",
            json!({
                "path": uploaded_file,
                "password": "FrontendContract123",
                "enable_direct": true,
                "max_downloads": 5,
            }),
        )
        .await?;
    let share_id = created_share
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("share create response missing id: {created_share}"))?
        .to_string();
    assert_bool_field(&created_share, "enable_direct", true)?;
    assert_number_field(&created_share, "view_count", 0)?;
    assert_number_field(&created_share, "max_downloads", 5)?;
    assert_bool_field(&created_share, "is_public", false)?;

    let updated_share = client
        .patch_json(
            &format!("/api/v1/file/shares/{share_id}"),
            json!({
                "password": null,
                "enable_direct": false,
                "max_downloads": null,
            }),
        )
        .await?;
    assert_bool_field(&updated_share, "enable_direct", false)?;
    assert_bool_field(&updated_share, "is_public", true)?;
    if !updated_share["max_downloads"].is_null() {
        return Err(format!(
            "expected updated share max_downloads to be null, got: {updated_share}"
        ));
    }

    let shares = client
        .get_json_with_query(
            "/api/v1/file/shares/my",
            &[
                ("page", "1"),
                ("page_size", "20"),
                ("has_password", "false"),
                ("enable_direct", "false"),
            ],
        )
        .await?;
    let share_items = shares
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("share list missing data array: {shares}"))?;
    let listed_share = share_items
        .iter()
        .find(|item| item["id"].as_str() == Some(share_id.as_str()))
        .ok_or_else(|| format!("updated share not found in filtered share list: {shares}"))?;
    assert_string_field(listed_share, "created_at")?;
    assert_string_field(listed_share, "file_path")?;
    assert_bool_field(listed_share, "enable_direct", false)?;
    assert_bool_field(listed_share, "has_password", false)?;
    assert_bool_field_exists(listed_share, "can_upload")?;
    assert_number_field(listed_share, "view_count", 0)?;
    assert_eq!(listed_share["file_path"].as_str(), Some(uploaded_file));

    let task_payload = client
        .post_json(
            "/api/v1/file/batch-copy",
            json!({
                "paths": [uploaded_file],
                "target_path": copied_dir,
            }),
        )
        .await?;
    let task_id = task_payload
        .get("task_id")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("batch copy response missing task_id: {task_payload}"))?
        .to_string();
    assert_number_field(&task_payload, "total_items", 1)?;

    let task = wait_for_task_terminal_state(&client, &task_id).await?;
    assert_string_field(&task, "status")?;
    assert_number_field_exists(&task, "progress")?;
    assert_string_field(&task, "updated_at")?;
    if let Some(message) = task.get("message")
        && !message.is_null()
        && !message.is_string()
    {
        return Err(format!("task message must be string or null: {task}"));
    }
    let status = task
        .get("status")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("task payload missing status: {task}"))?;
    if status != "success" {
        return Err(format!("expected batch copy task to succeed, got: {task}"));
    }

    let copied = client
        .get_json_with_query("/api/v1/file/stat", &[("path", copied_file)])
        .await?;
    assert_eq!(copied["path"].as_str(), Some(copied_file));
    assert_number_field(&copied, "size", uploaded_body.len() as i64)?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_frontend_contract_smoke_supports_batch_decompress_retry() -> Result<(), String> {
    let server = TestServer::start_with_options(
        TestServerOptions::web_api().with_enable_file_compress(true),
    )
    .await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;

    let suite_dir = "/disk/frontend-decompress-suite";
    let archive_path = "/disk/frontend-decompress-suite/valid.txt.gz";
    let invalid_archive_path = "/disk/frontend-decompress-suite/invalid.txt.gz";
    let output_dir = "/disk/frontend-decompress-suite/output";

    client
        .post_json("/api/v1/file/create-dir", json!({ "path": suite_dir }))
        .await?;

    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(b"batch decompress retry payload")
        .map_err(|e| format!("failed to write gzip payload: {e}"))?;
    let archive_bytes = encoder
        .finish()
        .map_err(|e| format!("failed to finish gzip payload: {e}"))?;
    client.upload_raw(archive_path, archive_bytes).await?;
    client
        .upload_raw(invalid_archive_path, b"not-a-valid-gzip".to_vec())
        .await?;

    let task_payload = client
        .post_json(
            "/api/v1/file/batch-decompress",
            json!({
                "paths": [archive_path, invalid_archive_path],
                "target_path": output_dir,
                "overwrite": true,
                "delete_archive": false,
            }),
        )
        .await?;
    let task_id = task_payload
        .get("task_id")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("batch decompress response missing task_id: {task_payload}"))?
        .to_string();

    let task = wait_for_task_terminal_state(&client, &task_id).await?;
    if task["status"].as_str() != Some("failed") {
        return Err(format!(
            "expected batch decompress task to fail partially, got: {task}"
        ));
    }

    let stats = client
        .get_json(&format!("/api/v1/file/task/{task_id}/statistics"))
        .await?;
    assert_number_field(&stats, "total", 2)?;
    assert_number_field(&stats, "success", 1)?;
    assert_number_field(&stats, "failed", 1)?;
    let failed_items = stats
        .get("failed_items")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("expected failed_items array, got: {stats}"))?;
    if failed_items
        .iter()
        .all(|item| item["file_path"].as_str() != Some(invalid_archive_path))
    {
        return Err(format!(
            "expected failed_items to contain invalid archive path, got: {stats}"
        ));
    }

    let continue_payload = client
        .post_json(
            &format!("/api/v1/file/admin/file-manager/task/{task_id}/continue"),
            json!({}),
        )
        .await?;
    let retry_task_id = continue_payload
        .get("new_task_id")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("continue response missing new_task_id: {continue_payload}"))?
        .to_string();
    assert_number_field(&continue_payload, "retry_count", 1)?;

    let retry_task = wait_for_task_terminal_state(&client, &retry_task_id).await?;
    if retry_task["status"].as_str() != Some("failed") {
        return Err(format!(
            "expected retry batch decompress task to remain failed, got: {retry_task}"
        ));
    }

    let restored = client
        .get_json_with_query(
            "/api/v1/file/stat",
            &[("path", "/disk/frontend-decompress-suite/output/valid.txt")],
        )
        .await?;
    assert_eq!(
        restored["path"].as_str(),
        Some("/disk/frontend-decompress-suite/output/valid.txt")
    );

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_frontend_contract_smoke_preserves_duplicate_names_in_batch_compress_and_honors_overwrite_flag()
-> Result<(), String> {
    let server = TestServer::start_with_options(
        TestServerOptions::web_api().with_enable_file_compress(true),
    )
    .await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;

    client
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/batch-compress-suite" }),
        )
        .await?;
    client
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/batch-compress-suite/alpha" }),
        )
        .await?;
    client
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/batch-compress-suite/beta" }),
        )
        .await?;

    client
        .upload_raw(
            "/disk/batch-compress-suite/alpha/shared.txt",
            b"alpha-shared-payload".to_vec(),
        )
        .await?;
    client
        .upload_raw(
            "/disk/batch-compress-suite/beta/shared.txt",
            b"beta-shared-payload".to_vec(),
        )
        .await?;

    let compress_payload = client
        .post_json(
            "/api/v1/file/batch-compress",
            json!({
                "paths": [
                    "/disk/batch-compress-suite/alpha/shared.txt",
                    "/disk/batch-compress-suite/beta/shared.txt"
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
    let task_id = compress_payload
        .get("task_id")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("batch compress response missing task_id: {compress_payload}"))?
        .to_string();
    let task = wait_for_task_terminal_state(&client, &task_id).await?;
    if task["status"].as_str() != Some("success") {
        return Err(format!(
            "expected batch compress task to succeed, got: {task}"
        ));
    }

    client
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/batch-compress-suite/extracted" }),
        )
        .await?;
    client
        .upload_raw(
            "/disk/batch-compress-suite/extracted/shared.txt",
            b"existing-target-content".to_vec(),
        )
        .await?;

    let decompress_payload = client
        .post_json(
            "/api/v1/file/batch-decompress",
            json!({
                "paths": [archive_path],
                "target_path": "/disk/batch-compress-suite/extracted",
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
            "expected batch decompress task to succeed, got: {decompress_task}"
        ));
    }

    let extracted_list = client
        .get_json_with_query(
            "/api/v1/file/list",
            &[("path", "/disk/batch-compress-suite/extracted")],
        )
        .await?;
    let extracted_items = extracted_list
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("expected paginated file list, got: {extracted_list}"))?;
    let extracted_names: std::collections::HashSet<String> = extracted_items
        .iter()
        .filter_map(|item| item.get("name").and_then(Value::as_str))
        .map(ToOwned::to_owned)
        .collect();
    if !extracted_names.contains("shared.txt") {
        return Err(format!(
            "expected extracted files to contain original name, got: {extracted_list}"
        ));
    }
    if !extracted_names.contains("shared (2).txt") {
        return Err(format!(
            "expected extracted files to keep duplicate source with suffix, got: {extracted_list}"
        ));
    }

    let original_target = client
        .download_file("/disk/batch-compress-suite/extracted/shared.txt")
        .await?;
    if original_target != b"existing-target-content".to_vec() {
        return Err(format!(
            "expected overwrite=false to preserve existing target, got: {:?}",
            String::from_utf8_lossy(&original_target)
        ));
    }

    let duplicate_payload = client
        .download_file("/disk/batch-compress-suite/extracted/shared (2).txt")
        .await?;
    if duplicate_payload != b"beta-shared-payload".to_vec() {
        return Err(format!(
            "expected duplicate source payload to be preserved, got: {:?}",
            String::from_utf8_lossy(&duplicate_payload)
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_frontend_contract_smoke_searches_paginated_results_case_insensitively()
-> Result<(), String> {
    let server = TestServer::start().await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;

    client
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/search-contract-suite" }),
        )
        .await?;

    for (path, body) in [
        (
            "/disk/search-contract-suite/Alpha-Report.txt",
            b"search-alpha".to_vec(),
        ),
        (
            "/disk/search-contract-suite/alpha-notes.md",
            b"search-beta".to_vec(),
        ),
        ("/disk/search-contract-suite/misc.txt", b"search-gamma".to_vec()),
    ] {
        client.upload_raw(path, body).await?;
    }

    let page_one = client
        .get_json_with_query(
            "/api/v1/file/search",
            &[
                ("keyword", "ALPHA"),
                ("path", "/disk/search-contract-suite"),
                ("page", "1"),
                ("page_size", "1"),
                ("sort_by", "name"),
                ("order", "asc"),
            ],
        )
        .await?;

    let page_one_items = page_one
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("expected paginated search data, got: {page_one}"))?;
    if page_one_items.len() != 1 {
        return Err(format!(
            "expected exactly one search result on first page, got: {page_one}"
        ));
    }
    if page_one_items[0]["name"].as_str() != Some("Alpha-Report.txt") {
        return Err(format!(
            "expected first search page to be name-sorted, got: {page_one}"
        ));
    }

    let pagination = page_one
        .get("pagination")
        .ok_or_else(|| format!("expected pagination object, got: {page_one}"))?;
    assert_number_field(pagination, "total", 2)?;
    assert_bool_field(pagination, "has_next", true)?;

    let page_two = client
        .get_json_with_query(
            "/api/v1/file/search",
            &[
                ("keyword", "ALPHA"),
                ("path", "/disk/search-contract-suite"),
                ("page", "2"),
                ("page_size", "1"),
                ("sort_by", "name"),
                ("order", "asc"),
            ],
        )
        .await?;
    let page_two_items = page_two
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("expected paginated search data, got: {page_two}"))?;
    if page_two_items.len() != 1 || page_two_items[0]["name"].as_str() != Some("alpha-notes.md") {
        return Err(format!(
            "expected second search page to contain remaining match, got: {page_two}"
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_frontend_contract_smoke_batch_compress_all_queues_real_batch_archive()
-> Result<(), String> {
    let server = TestServer::start_with_options(
        TestServerOptions::web_api().with_enable_file_compress(true),
    )
    .await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;

    client
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/batch-compress-all-suite" }),
        )
        .await?;
    client
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/batch-compress-all-suite/a" }),
        )
        .await?;
    client
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/batch-compress-all-suite/b" }),
        )
        .await?;
    client
        .upload_raw(
            "/disk/batch-compress-all-suite/a/shared.txt",
            b"batch-all-alpha".to_vec(),
        )
        .await?;
    client
        .upload_raw(
            "/disk/batch-compress-all-suite/b/shared.txt",
            b"batch-all-beta".to_vec(),
        )
        .await?;

    let payload = client
        .post_json(
            "/api/v1/file/batch-compress-all",
            json!({
                "paths": [
                    "/disk/batch-compress-all-suite/a/shared.txt",
                    "/disk/batch-compress-all-suite/b/shared.txt"
                ],
                "format": "zip",
            }),
        )
        .await?;
    if payload.get("target_path").and_then(Value::as_str) != Some("/disk/archive.zip") {
        return Err(format!(
            "expected batch_compress_all target to be /archive.zip, got: {payload}"
        ));
    }
    let task_id = payload
        .get("task_id")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("batch_compress_all response missing task_id: {payload}"))?
        .to_string();
    let task = wait_for_task_terminal_state(&client, &task_id).await?;
    if task["status"].as_str() != Some("success") {
        return Err(format!(
            "expected batch_compress_all task to succeed, got: {task}"
        ));
    }

    let archive_entries = client
        .get_json_with_query("/api/v1/file/archive/list", &[("path", "/disk/archive.zip")])
        .await?;
    let archive_items = archive_entries
        .as_array()
        .ok_or_else(|| format!("expected archive item array, got: {archive_entries}"))?;
    let archive_names: std::collections::HashSet<String> = archive_items
        .iter()
        .filter_map(|item| item.get("path").and_then(Value::as_str))
        .map(ToOwned::to_owned)
        .collect();
    if !archive_names.contains("shared.txt") || !archive_names.contains("shared (2).txt") {
        return Err(format!(
            "expected batch_compress_all archive to contain both duplicate entries, got: {archive_entries}"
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

fn assert_string_field(value: &Value, field: &str) -> Result<(), String> {
    if value.get(field).and_then(Value::as_str).is_none() {
        return Err(format!("expected string field '{field}', got: {value}"));
    }
    Ok(())
}

fn assert_bool_field(value: &Value, field: &str, expected: bool) -> Result<(), String> {
    if value.get(field).and_then(Value::as_bool) != Some(expected) {
        return Err(format!(
            "expected bool field '{field}' to be {expected}, got: {value}"
        ));
    }
    Ok(())
}

fn assert_bool_field_exists(value: &Value, field: &str) -> Result<(), String> {
    if value.get(field).and_then(Value::as_bool).is_none() {
        return Err(format!("expected bool field '{field}', got: {value}"));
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

fn assert_number_field_exists(value: &Value, field: &str) -> Result<(), String> {
    if value.get(field).and_then(Value::as_i64).is_none() {
        return Err(format!("expected number field '{field}', got: {value}"));
    }
    Ok(())
}
