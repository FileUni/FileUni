mod common;

use bytes::Bytes;
use common::{
    ADMIN_USERNAME, INITIAL_ADMIN_PASSWORD, TestServer, UPDATED_ADMIN_PASSWORD, expect_error,
    frontend_password_digest,
};
use futures::StreamExt;
use futures::stream;
use reqwest::StatusCode;
use sea_orm::{ConnectionTrait, Database, DbBackend, Statement};
use serde_json::json;
use std::env;
use std::net::TcpStream;
use std::process::Command;
use std::time::Duration;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_admin_config_save_smoke_requires_restart() -> Result<(), String> {
    let server = TestServer::start().await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;

    let raw = client.get_json("/api/v1/admin/system/config/raw").await?;
    let current_content = raw["content"]
        .as_str()
        .ok_or_else(|| format!("missing content in admin config raw payload: {raw}"))?;

    let test_payload = client
        .post_json(
            "/api/v1/admin/system/config/test",
            json!({
                "content": current_content,
            }),
        )
        .await?;
    if !test_payload["message"]
        .as_str()
        .is_some_and(|message| message.contains("Configuration test passed"))
    {
        return Err(format!(
            "unexpected admin config test payload before save: {test_payload}"
        ));
    }

    let save_payload = client
        .post_json(
            "/api/v1/admin/system/config/save",
            json!({
                "content": current_content,
            }),
        )
        .await?;
    if !save_payload["message"]
        .as_str()
        .is_some_and(|message| message.contains("Restart the backend"))
    {
        return Err(format!(
            "unexpected admin config save payload: {save_payload}"
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_smoke_covers_auth_and_basic_file_lifecycle() -> Result<(), String> {
    let server = TestServer::start().await?;

    let initial_client = server.login(INITIAL_ADMIN_PASSWORD).await?;
    let initial_password = initial_client.password().to_string();

    let me = initial_client.get_json("/api/v1/users/auth/me").await?;
    assert_eq!(me["username"].as_str(), Some(ADMIN_USERNAME));
    assert_eq!(me["id"].as_str(), Some(initial_client.user_id()));

    let change_password_path = format!(
        "/api/v1/users/auth/{}/change-password",
        initial_client.user_id()
    );
    initial_client
        .post_json(
            &change_password_path,
            json!({
                "old_password": frontend_password_digest(&initial_password),
                "new_password": frontend_password_digest(UPDATED_ADMIN_PASSWORD),
            }),
        )
        .await?;

    let old_login_response = server.login_raw(INITIAL_ADMIN_PASSWORD).await?;
    expect_error(
        old_login_response,
        StatusCode::UNAUTHORIZED,
        "INVALID_CREDENTIALS",
    )
    .await?;

    let client = server.login(UPDATED_ADMIN_PASSWORD).await?;
    assert!(!client.refresh_token().is_empty());

    let refreshed = server.refresh_token(client.refresh_token()).await?;
    assert_eq!(refreshed["user"]["id"].as_str(), Some(client.user_id()));
    assert!(
        refreshed["tokens"]["access_token"]
            .as_str()
            .is_some_and(|token| !token.is_empty())
    );

    let suite_dir = "/disk/integration-suite";
    let created_file = "/disk/integration-suite/created.txt";
    let renamed_file = "/disk/integration-suite/renamed.txt";
    let copied_file = "/disk/integration-suite/copied.txt";
    let moved_dir = "/disk/integration-suite/nested";
    let moved_file = "/disk/integration-suite/nested/moved.txt";
    let raw_uploaded_file = "/disk/integration-suite/hello.txt";
    let created_body = "created by integration smoke test";
    let updated_body = "updated by integration smoke test";
    let raw_upload_body = b"hello from integration smoke test".to_vec();

    client
        .post_json("/api/v1/file/create-dir", json!({ "path": suite_dir }))
        .await?;

    client
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": created_file,
                "content": created_body,
                "is_base64": false,
            }),
        )
        .await?;

    let created_download = client.download_file(created_file).await?;
    assert_eq!(created_download, created_body.as_bytes());

    client
        .put_json(
            "/api/v1/file/content",
            json!({
                "path": created_file,
                "content": updated_body,
                "is_base64": false,
            }),
        )
        .await?;

    let updated_download = client.download_file(created_file).await?;
    assert_eq!(updated_download, updated_body.as_bytes());

    client
        .post_json(
            "/api/v1/file/rename",
            json!({
                "old_path": created_file,
                "new_path": renamed_file,
            }),
        )
        .await?;

    let renamed_stat = client
        .get_json_with_query("/api/v1/file/stat", &[("path", renamed_file)])
        .await?;
    assert_eq!(renamed_stat["path"].as_str(), Some(renamed_file));
    assert_eq!(
        client.download_file(renamed_file).await?,
        updated_body.as_bytes()
    );
    expect_error(
        client
            .get_raw_with_query("/api/v1/file/stat", &[("path", created_file)])
            .await?,
        StatusCode::NOT_FOUND,
        "FILE_NOT_FOUND",
    )
    .await?;

    client
        .post_json(
            "/api/v1/file/copy",
            json!({
                "source_path": renamed_file,
                "dest_path": copied_file,
            }),
        )
        .await?;
    assert_eq!(
        client.download_file(copied_file).await?,
        updated_body.as_bytes()
    );

    client
        .post_json("/api/v1/file/create-dir", json!({ "path": moved_dir }))
        .await?;
    client
        .post_json(
            "/api/v1/file/move",
            json!({
                "old_path": copied_file,
                "new_path": moved_file,
            }),
        )
        .await?;
    assert_eq!(
        client.download_file(moved_file).await?,
        updated_body.as_bytes()
    );
    expect_error(
        client
            .get_raw_with_query("/api/v1/file/stat", &[("path", copied_file)])
            .await?,
        StatusCode::NOT_FOUND,
        "FILE_NOT_FOUND",
    )
    .await?;

    client
        .post_json(
            "/api/v1/file/delete-permanent",
            json!({ "path": moved_file }),
        )
        .await?;
    expect_error(
        client
            .get_raw_with_query("/api/v1/file/stat", &[("path", moved_file)])
            .await?,
        StatusCode::NOT_FOUND,
        "FILE_NOT_FOUND",
    )
    .await?;

    client
        .upload_raw(raw_uploaded_file, raw_upload_body.clone())
        .await?;

    let listing = client
        .get_json_with_query("/api/v1/file/list", &[("path", suite_dir)])
        .await?;
    let entries = listing["data"]
        .as_array()
        .ok_or_else(|| format!("expected file listing array, got: {listing}"))?;
    let uploaded = entries
        .iter()
        .find(|entry| entry["path"].as_str() == Some(raw_uploaded_file))
        .ok_or_else(|| format!("uploaded file not found in listing: {listing}"))?;
    assert_eq!(uploaded["name"].as_str(), Some("hello.txt"));
    assert_eq!(
        uploaded["size"].as_u64(),
        Some(raw_upload_body.len() as u64)
    );

    let stat = client
        .get_json_with_query("/api/v1/file/stat", &[("path", raw_uploaded_file)])
        .await?;
    assert_eq!(stat["path"].as_str(), Some(raw_uploaded_file));
    assert_eq!(stat["size"].as_u64(), Some(raw_upload_body.len() as u64));
    assert_eq!(stat["is_dir"].as_bool(), Some(false));

    let downloaded = client.download_file(raw_uploaded_file).await?;
    assert_eq!(downloaded, raw_upload_body);

    client
        .delete_json("/api/v1/file/delete", json!({ "path": raw_uploaded_file }))
        .await?;

    expect_error(
        client
            .get_raw_with_query("/api/v1/file/stat", &[("path", raw_uploaded_file)])
            .await?,
        StatusCode::NOT_FOUND,
        "FILE_NOT_FOUND",
    )
    .await?;

    let recycle_listing = client.get_json("/api/v1/file/recycle-bin/list").await?;
    let recycle_entries = recycle_listing["data"]
        .as_array()
        .ok_or_else(|| format!("expected recycle-bin listing array, got: {recycle_listing}"))?;
    let trashed_entry = recycle_entries
        .iter()
        .find(|entry| entry["original_path"].as_str() == Some(raw_uploaded_file))
        .ok_or_else(|| format!("trashed file not found in recycle bin: {recycle_listing}"))?;
    let trashed_path = trashed_entry["path"]
        .as_str()
        .ok_or_else(|| format!("recycle-bin entry missing trash path: {trashed_entry}"))?
        .to_string();

    client
        .post_json(
            "/api/v1/file/recycle-bin/restore",
            json!({ "paths": [trashed_path.as_str()] }),
        )
        .await?;
    assert_eq!(
        client.download_file(raw_uploaded_file).await?,
        raw_upload_body
    );

    client
        .delete_json("/api/v1/file/delete", json!({ "path": raw_uploaded_file }))
        .await?;

    let recycle_listing_again = client.get_json("/api/v1/file/recycle-bin/list").await?;
    let recycle_entries_again = recycle_listing_again["data"].as_array().ok_or_else(|| {
        format!("expected recycle-bin listing array after re-delete, got: {recycle_listing_again}")
    })?;
    let trashed_entry_again = recycle_entries_again
        .iter()
        .find(|entry| entry["original_path"].as_str() == Some(raw_uploaded_file))
        .ok_or_else(|| {
            format!(
                "trashed file not found in recycle bin after re-delete: {recycle_listing_again}"
            )
        })?;
    let trashed_path_again = trashed_entry_again["path"]
        .as_str()
        .ok_or_else(|| format!("recycle-bin entry missing trash path: {trashed_entry_again}"))?
        .to_string();

    client
        .post_json(
            "/api/v1/file/recycle-bin/delete-permanent",
            json!({ "paths": [trashed_path_again.as_str()] }),
        )
        .await?;

    expect_error(
        client
            .get_raw_with_query("/api/v1/file/stat", &[("path", raw_uploaded_file)])
            .await?,
        StatusCode::NOT_FOUND,
        "FILE_NOT_FOUND",
    )
    .await?;

    let recycle_listing_final = client.get_json("/api/v1/file/recycle-bin/list").await?;
    let recycle_entries_final = recycle_listing_final["data"].as_array().ok_or_else(|| {
        format!("expected recycle-bin listing array, got: {recycle_listing_final}")
    })?;
    if recycle_entries_final
        .iter()
        .any(|entry| entry["original_path"].as_str() == Some(raw_uploaded_file))
    {
        return Err(format!(
            "file still present in recycle bin after permanent delete: {recycle_listing_final}"
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_smoke_covers_recycle_bin_directory_lifecycle() -> Result<(), String> {
    let server = TestServer::start().await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;

    let suite_dir = "/disk/recycle-suite";
    let recycle_dir = "/disk/recycle-suite/folder";
    let nested_file = "/disk/recycle-suite/folder/nested.txt";
    let first_file = "/disk/recycle-suite/first.txt";
    let second_file = "/disk/recycle-suite/second.txt";
    let nested_body = b"nested payload for recycle lifecycle".to_vec();
    let first_body = b"first payload for recycle lifecycle".to_vec();
    let second_body = b"second payload for recycle lifecycle".to_vec();

    client
        .post_json("/api/v1/file/create-dir", json!({ "path": suite_dir }))
        .await?;
    client
        .post_json("/api/v1/file/create-dir", json!({ "path": recycle_dir }))
        .await?;
    client.upload_raw(nested_file, nested_body.clone()).await?;
    client.upload_raw(first_file, first_body.clone()).await?;
    client.upload_raw(second_file, second_body.clone()).await?;

    client
        .delete_json("/api/v1/file/delete", json!({ "path": recycle_dir }))
        .await?;

    expect_error(
        client
            .get_raw_with_query("/api/v1/file/stat", &[("path", recycle_dir)])
            .await?,
        StatusCode::NOT_FOUND,
        "FILE_NOT_FOUND",
    )
    .await?;

    let listing_after_delete = client
        .get_json_with_query("/api/v1/file/list", &[("path", suite_dir)])
        .await?;
    let entries_after_delete = listing_after_delete["data"]
        .as_array()
        .ok_or_else(|| format!("expected suite listing array, got: {listing_after_delete}"))?;
    if entries_after_delete
        .iter()
        .any(|entry| entry["path"].as_str() == Some(recycle_dir))
    {
        return Err(format!(
            "recycled directory still present in normal listing: {listing_after_delete}"
        ));
    }

    let recycle_listing = client.get_json("/api/v1/file/recycle-bin/list").await?;
    let recycle_entries = recycle_listing["data"]
        .as_array()
        .ok_or_else(|| format!("expected recycle-bin listing array, got: {recycle_listing}"))?;
    let trashed_dir = recycle_entries
        .iter()
        .find(|entry| entry["original_path"].as_str() == Some(recycle_dir))
        .ok_or_else(|| format!("trashed directory missing from recycle bin: {recycle_listing}"))?;
    if trashed_dir["is_dir"].as_bool() != Some(true) {
        return Err(format!(
            "expected trashed directory entry, got: {trashed_dir}"
        ));
    }
    let trashed_dir_path = trashed_dir["path"]
        .as_str()
        .ok_or_else(|| format!("trashed directory missing recycle-bin path: {trashed_dir}"))?
        .to_string();

    let restore_payload = client
        .post_json(
            "/api/v1/file/recycle-bin/restore",
            json!({ "paths": [trashed_dir_path.as_str()] }),
        )
        .await?;

    assert_eq!(client.download_file(nested_file).await?, nested_body);

    wait_for_entry_in_listing(&client, suite_dir, recycle_dir)
        .await
        .map_err(|error| {
            format!(
                "{error}\nrestore_payload={restore_payload}\nserver_logs={}",
                server.server_logs()
            )
        })?;

    client
        .delete_json("/api/v1/file/delete", json!({ "path": recycle_dir }))
        .await?;

    let recycle_listing_again = client.get_json("/api/v1/file/recycle-bin/list").await?;
    let recycle_entries_again = recycle_listing_again["data"].as_array().ok_or_else(|| {
        format!("expected recycle-bin listing array after re-delete, got: {recycle_listing_again}")
    })?;
    let trashed_dir_again = recycle_entries_again
        .iter()
        .find(|entry| entry["original_path"].as_str() == Some(recycle_dir))
        .ok_or_else(|| {
            format!(
                "trashed directory missing from recycle bin after re-delete: {recycle_listing_again}"
            )
        })?;
    let trashed_dir_path_again = trashed_dir_again["path"]
        .as_str()
        .ok_or_else(|| format!("trashed directory missing recycle-bin path: {trashed_dir_again}"))?
        .to_string();

    let permanent_delete_response = client
        .post_json_raw(
            "/api/v1/file/recycle-bin/delete-permanent",
            json!({ "paths": [trashed_dir_path_again.as_str()] }),
        )
        .await?;
    let permanent_delete_body = permanent_delete_response
        .text()
        .await
        .map_err(|e| format!("failed to read permanent delete response body: {e}"))?;

    let recycle_listing_after_permanent = client.get_json("/api/v1/file/recycle-bin/list").await?;
    wait_for_recycle_entry_absent(&client, recycle_dir).await.map_err(|error| {
        format!(
            "{error}\npermanent_delete_response={permanent_delete_body}\npermanent_delete_listing={recycle_listing_after_permanent}\nserver_logs={}"
            , server.server_logs()
        )
    })?;
    expect_error(
        client
            .get_raw_with_query("/api/v1/file/stat", &[("path", nested_file)])
            .await?,
        StatusCode::NOT_FOUND,
        "FILE_NOT_FOUND",
    )
    .await?;

    client
        .delete_json("/api/v1/file/delete", json!({ "path": second_file }))
        .await?;
    let clear_task_payload = client
        .post_json("/api/v1/file/recycle-bin/clear-all", json!({}))
        .await?;
    let clear_task_id = clear_task_payload
        .get("task_id")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| {
            format!("clear recycle-bin response missing task_id: {clear_task_payload}")
        })?;
    let clear_task = wait_for_task_terminal_state(&client, clear_task_id).await?;
    if clear_task["status"].as_str() != Some("success") {
        return Err(format!(
            "clear recycle-bin task did not succeed: {clear_task}"
        ));
    }

    let recycle_listing_after_clear = client.get_json("/api/v1/file/recycle-bin/list").await?;
    let recycle_entries_after_clear = recycle_listing_after_clear["data"]
        .as_array()
        .ok_or_else(|| {
            format!(
                "expected recycle-bin listing array after clear-all, got: {recycle_listing_after_clear}"
            )
        })?;
    if !recycle_entries_after_clear.is_empty() {
        return Err(format!(
            "recycle bin not empty after clear-all: {recycle_listing_after_clear}"
        ));
    }
    expect_error(
        client
            .get_raw_with_query("/api/v1/file/stat", &[("path", second_file)])
            .await?,
        StatusCode::NOT_FOUND,
        "FILE_NOT_FOUND",
    )
    .await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_smoke_reports_partial_failure_for_recycle_bin_batches() -> Result<(), String> {
    let server = TestServer::start().await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;

    let suite_dir = "/disk/recycle-batch-suite";
    let file_path = "/disk/recycle-batch-suite/item.txt";
    let file_body = b"batch failure payload".to_vec();

    client
        .post_json("/api/v1/file/create-dir", json!({ "path": suite_dir }))
        .await?;
    client.upload_raw(file_path, file_body.clone()).await?;
    client
        .delete_json("/api/v1/file/delete", json!({ "path": file_path }))
        .await?;

    let recycle_listing = client.get_json("/api/v1/file/recycle-bin/list").await?;
    let recycle_entries = recycle_listing["data"]
        .as_array()
        .ok_or_else(|| format!("expected recycle-bin listing array, got: {recycle_listing}"))?;
    let trashed_path = recycle_entries
        .iter()
        .find(|entry| entry["original_path"].as_str() == Some(file_path))
        .and_then(|entry| entry["path"].as_str())
        .ok_or_else(|| format!("trashed file missing from recycle bin: {recycle_listing}"))?
        .to_string();
    let invalid_path = "/disk/.recycle_bin/does-not-exist";

    let restore_response = client
        .post_json_raw(
            "/api/v1/file/recycle-bin/restore",
            json!({ "paths": [trashed_path.as_str(), invalid_path] }),
        )
        .await?;
    let restore_body = restore_response
        .text()
        .await
        .map_err(|e| format!("failed to read restore response body: {e}"))?;
    let restore_parsed: serde_json::Value = serde_json::from_str(&restore_body)
        .map_err(|e| format!("failed to parse restore response JSON: {e}; body={restore_body}"))?;
    let restore_payload = restore_parsed
        .get("data")
        .cloned()
        .ok_or_else(|| format!("restore response missing data: {restore_parsed}"))?;
    if restore_payload["failed"]
        .as_array()
        .is_none_or(|items| items.len() != 1)
    {
        return Err(format!(
            "expected one failed restore item, got: {restore_payload}; raw={restore_body}"
        ));
    }
    if restore_payload["restored_paths"]
        .as_array()
        .is_none_or(|items| {
            items
                .iter()
                .all(|item| item.as_str() != Some(trashed_path.as_str()))
        })
    {
        return Err(format!(
            "expected restored_paths to contain restored recycle-bin path, got: {restore_payload}"
        ));
    }
    assert_eq!(client.download_file(file_path).await?, file_body);

    client
        .delete_json("/api/v1/file/delete", json!({ "path": file_path }))
        .await?;
    let recycle_listing_again = client.get_json("/api/v1/file/recycle-bin/list").await?;
    let recycle_entries_again = recycle_listing_again["data"].as_array().ok_or_else(|| {
        format!("expected recycle-bin listing array after re-delete, got: {recycle_listing_again}")
    })?;
    let trashed_path_again = recycle_entries_again
        .iter()
        .find(|entry| entry["original_path"].as_str() == Some(file_path))
        .and_then(|entry| entry["path"].as_str())
        .ok_or_else(|| format!("trashed file missing after re-delete: {recycle_listing_again}"))?
        .to_string();

    let delete_response = client
        .post_json_raw(
            "/api/v1/file/recycle-bin/delete-permanent",
            json!({ "paths": [trashed_path_again.as_str(), invalid_path] }),
        )
        .await?;
    let delete_body = delete_response
        .text()
        .await
        .map_err(|e| format!("failed to read permanent-delete response body: {e}"))?;
    let delete_parsed: serde_json::Value = serde_json::from_str(&delete_body).map_err(|e| {
        format!("failed to parse permanent-delete response JSON: {e}; body={delete_body}")
    })?;
    let delete_payload = delete_parsed
        .get("data")
        .cloned()
        .ok_or_else(|| format!("permanent-delete response missing data: {delete_parsed}"))?;
    if delete_payload["failed"]
        .as_array()
        .is_none_or(|items| items.len() != 1)
    {
        return Err(format!(
            "expected one failed permanent-delete item, got: {delete_payload}; raw={delete_body}"
        ));
    }
    if delete_payload["deleted_paths"]
        .as_array()
        .is_none_or(|items| {
            items
                .iter()
                .all(|item| item.as_str() != Some(trashed_path_again.as_str()))
        })
    {
        return Err(format!(
            "expected deleted_paths to contain recycle-bin path, got: {delete_payload}"
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_smoke_marks_clear_all_task_failed_on_partial_failure() -> Result<(), String> {
    let server = TestServer::start().await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;

    let mounts = client.get_json("/api/v1/file/mounts").await?;
    let mount_id = mounts["mounts"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["mount_dir"] == "/disk"))
        .and_then(|item| item["id"].as_str())
        .ok_or_else(|| format!("missing default /disk mount: {mounts}"))?
        .to_string();
    let (db, backend) = connect_test_database(&server).await?;
    db.execute(Statement::from_string(
        backend,
        build_insert_ghost_recycle_entry_sql(backend, client.user_id(), &mount_id),
    ))
    .await
    .map_err(|e| {
        format!("failed to insert ghost recycle-bin row for clear-all failure test: {e}")
    })?;

    let clear_task_payload = client
        .post_json("/api/v1/file/recycle-bin/clear-all", json!({}))
        .await?;
    let clear_task_id = clear_task_payload
        .get("task_id")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| {
            format!("clear recycle-bin response missing task_id: {clear_task_payload}")
        })?;
    let clear_task = wait_for_task_terminal_state(&client, clear_task_id).await?;
    if clear_task["status"].as_str() != Some("failed") {
        return Err(format!(
            "expected clear-all task to fail on partial failure, got: {clear_task}"
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_smoke_can_trigger_expired_trash_cleanup_now() -> Result<(), String> {
    let server = TestServer::start().await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;

    let suite_dir = "/disk/recycle-expire-suite";
    let file_path = "/disk/recycle-expire-suite/item.txt";
    client
        .post_json("/api/v1/file/create-dir", json!({ "path": suite_dir }))
        .await?;
    client
        .upload_raw(file_path, b"expired cleanup payload".to_vec())
        .await?;
    client
        .delete_json("/api/v1/file/delete", json!({ "path": file_path }))
        .await?;

    let (db, backend) = connect_test_database(&server).await?;
    db.execute(Statement::from_string(
        backend,
        build_backdate_trash_sql(backend, file_path),
    ))
    .await
    .map_err(|e| format!("failed to backdate trashed_at for expired cleanup test: {e}"))?;

    let cleanup_payload = client
        .post_json(
            "/api/v1/file/admin/file-manager/trash/cleanup-now",
            json!({}),
        )
        .await?;
    if cleanup_payload["cleaned"]
        .as_u64()
        .is_none_or(|count| count < 1)
    {
        return Err(format!(
            "expected cleanup-now to clean at least one item, got: {cleanup_payload}"
        ));
    }

    expect_error(
        client
            .get_raw_with_query("/api/v1/file/stat", &[("path", file_path)])
            .await?,
        StatusCode::NOT_FOUND,
        "FILE_NOT_FOUND",
    )
    .await?;
    let recycle_listing = client.get_json("/api/v1/file/recycle-bin/list").await?;
    let recycle_entries = recycle_listing["data"]
        .as_array()
        .ok_or_else(|| format!("expected recycle-bin listing array, got: {recycle_listing}"))?;
    if recycle_entries
        .iter()
        .any(|entry| entry["original_path"].as_str() == Some(file_path))
    {
        return Err(format!(
            "expired trash entry still present after cleanup-now: {recycle_listing}"
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_smoke_rejects_quota_exceeded_without_partial_write() -> Result<(), String> {
    let server = TestServer::start().await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;

    client
        .post_json("/api/v1/file/create-dir", json!({ "path": "/disk/quota-suite" }))
        .await?;

    let mounts = client.get_json("/api/v1/file/mounts").await?;
    let mount = mounts["mounts"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["mount_dir"] == "/disk"))
        .ok_or_else(|| format!("expected default /disk mount, got: {mounts}"))?
        .clone();
    let mount_id = mount["id"]
        .as_str()
        .ok_or_else(|| format!("expected mount id, got: {mount}"))?;
    client
        .put_json(
            &format!("/api/v1/file/mounts/{mount_id}"),
            json!({
                "name": mount["name"],
                "kind": mount["kind"],
                "backend_name": mount["backend_name"],
                "local_path": mount["local_path"],
                "mount_dir": mount["mount_dir"],
                "quota_bytes": 1024,
                "enable": true,
            }),
        )
        .await?;
    client
        .upload_raw("/disk/quota-suite/existing.txt", vec![b'a'; 900])
        .await?;

    let overflow_chunk = Bytes::from(vec![b'b'; 256]);
    let overflow_response = client
        .upload_raw_stream_raw(
            "/disk/quota-suite/overflow.bin",
            256,
            stream::iter([Ok::<Bytes, std::io::Error>(overflow_chunk)]).boxed(),
        )
        .await?;
    expect_error(
        overflow_response,
        StatusCode::FORBIDDEN,
        "STORAGE_QUOTA_EXCEEDED",
    )
    .await?;

    assert_eq!(
        client.download_file("/disk/quota-suite/existing.txt").await?,
        vec![b'a'; 900]
    );

    expect_error(
        client
            .get_raw_with_query(
                "/api/v1/file/stat",
                &[("path", "/disk/quota-suite/overflow.bin")],
            )
            .await?,
        StatusCode::NOT_FOUND,
        "FILE_NOT_FOUND",
    )
    .await?;

    Ok(())
}

async fn wait_for_task_terminal_state(
    client: &common::AuthenticatedClient,
    task_id: &str,
) -> Result<serde_json::Value, String> {
    for _ in 0..60 {
        let task = client
            .get_json(&format!("/api/v1/file/task/{task_id}"))
            .await?;
        let status = task
            .get("status")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| format!("task payload missing status: {task}"))?;
        match status {
            "success" | "failed" | "interrupted" => return Ok(task),
            "pending" | "running" | "queued" | "preparing" | "compressing" | "decompressing"
            | "extracting" | "finalizing" => tokio::time::sleep(Duration::from_millis(200)).await,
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

async fn connect_test_database(
    server: &TestServer,
) -> Result<(sea_orm::DatabaseConnection, DbBackend), String> {
    if env::var("FILEUNI_TEST_DB_BACKEND")
        .ok()
        .is_some_and(|value| matches!(value.to_ascii_lowercase().as_str(), "postgres" | "pgsql"))
    {
        let dsn = server.postgres_dsn().ok_or_else(|| {
            "missing effective postgres dsn for postgres test backend".to_string()
        })?;
        let db = Database::connect(dsn)
            .await
            .map_err(|e| format!("failed to connect to postgres test database '{dsn}': {e}"))?;
        return Ok((db, DbBackend::Postgres));
    }

    let db_path = server.runtime_dir().join("integration-test.db");
    let dsn = format!("sqlite://{}", db_path.to_string_lossy());
    let db = Database::connect(&dsn).await.map_err(|e| {
        format!(
            "failed to connect to sqlite database '{}': {e}",
            db_path.display()
        )
    })?;
    Ok((db, DbBackend::Sqlite))
}

fn build_backdate_trash_sql(backend: DbBackend, file_path: &str) -> String {
    let escaped_file_path = file_path.replace('\'', "''");
    let escaped_prefix = format!("{}/", file_path).replace('\'', "''");
    match backend {
        DbBackend::Postgres => format!(
            "UPDATE yh_vfs_file_index SET file_trashed_at = CURRENT_TIMESTAMP - INTERVAL '90 days' WHERE original_path = '{}' OR original_path LIKE '{}%'",
            escaped_file_path, escaped_prefix
        ),
        _ => format!(
            "UPDATE yh_vfs_file_index SET file_trashed_at = datetime('now', '-90 day') WHERE original_path = '{}' OR original_path LIKE '{}%'",
            escaped_file_path, escaped_prefix
        ),
    }
}

fn build_insert_ghost_recycle_entry_sql(backend: DbBackend, user_id: &str, mount_id: &str) -> String {
    let escaped_user_id = user_id.replace('\'', "''");
    let escaped_mount_id = mount_id.replace('\'', "''");
    match backend {
        DbBackend::Postgres => format!(
            "INSERT INTO yh_vfs_file_index (id, user_id, mount_id, parent_path, name, path, is_dir, size, row_created_at, row_updated_at, row_deleted_at, favorite_color, file_trashed_at, original_path) VALUES ('{}', '{}', '{}', '/disk/.recycle_bin', 'ghost.txt', '/disk/.recycle_bin/ghost.txt', FALSE, 0, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP, NULL, 0, CURRENT_TIMESTAMP, '/disk/ghost.txt')",
            uuid::Uuid::now_v7(),
            escaped_user_id,
            escaped_mount_id,
        ),
        _ => format!(
            "INSERT INTO yh_vfs_file_index (id, user_id, mount_id, parent_path, name, path, is_dir, size, row_created_at, row_updated_at, row_deleted_at, favorite_color, file_trashed_at, original_path) VALUES ('{}', '{}', '{}', '/disk/.recycle_bin', 'ghost.txt', '/disk/.recycle_bin/ghost.txt', 0, 0, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP, NULL, 0, CURRENT_TIMESTAMP, '/disk/ghost.txt')",
            uuid::Uuid::now_v7(),
            escaped_user_id,
            escaped_mount_id,
        ),
    }
}

async fn wait_for_entry_in_listing(
    client: &common::AuthenticatedClient,
    listing_path: &str,
    expected_path: &str,
) -> Result<(), String> {
    let mut last_listing = String::new();
    for _ in 0..30 {
        let listing = client
            .get_json_with_query("/api/v1/file/list", &[("path", listing_path)])
            .await?;
        let entries = listing["data"]
            .as_array()
            .ok_or_else(|| format!("expected listing array, got: {listing}"))?;
        if entries
            .iter()
            .any(|entry| entry["path"].as_str() == Some(expected_path))
        {
            return Ok(());
        }
        last_listing = listing.to_string();
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Err(format!(
        "restored entry '{expected_path}' missing from listing '{listing_path}': {last_listing}"
    ))
}

async fn wait_for_recycle_entry_absent(
    client: &common::AuthenticatedClient,
    original_path: &str,
) -> Result<(), String> {
    let mut last_listing = String::new();
    for _ in 0..30 {
        let listing = client.get_json("/api/v1/file/recycle-bin/list").await?;
        let entries = listing["data"]
            .as_array()
            .ok_or_else(|| format!("expected recycle-bin listing array, got: {listing}"))?;
        if entries
            .iter()
            .all(|entry| entry["original_path"].as_str() != Some(original_path))
        {
            return Ok(());
        }
        last_listing = listing.to_string();
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Err(format!(
        "recycle-bin entry for '{original_path}' still present: {last_listing}"
    ))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_smoke_handles_postgres_disconnect_and_recovery() -> Result<(), String> {
    if env::var("FILEUNI_TEST_ENABLE_POSTGRES_DISCONNECT")
        .ok()
        .as_deref()
        != Some("1")
    {
        return Ok(());
    }

    let postgres_container = env::var("FILEUNI_TEST_POSTGRES_CONTAINER_NAME")
        .map_err(|e| format!("missing FILEUNI_TEST_POSTGRES_CONTAINER_NAME: {e}"))?;
    let postgres_port = env::var("FILEUNI_TEST_POSTGRES_PORT")
        .map_err(|e| format!("missing FILEUNI_TEST_POSTGRES_PORT: {e}"))?
        .parse::<u16>()
        .map_err(|e| format!("invalid FILEUNI_TEST_POSTGRES_PORT: {e}"))?;

    let server = TestServer::start().await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;

    client
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/db-disconnect-suite" }),
        )
        .await?;
    client
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/disk/db-disconnect-suite/before-outage.txt",
                "content": "created before postgres outage",
                "is_base64": false,
            }),
        )
        .await?;

    run_docker(["kill", postgres_container.as_str()])?;
    wait_for_tcp_port_state(postgres_port, false).await?;

    let outage_result = tokio::time::timeout(
        Duration::from_secs(45),
        client.post_json_raw(
            "/api/v1/file/create",
            json!({
                "path": "/disk/db-disconnect-suite/during-outage.txt",
                "content": "should not hang forever when postgres is gone",
                "is_base64": false,
            }),
        ),
    )
    .await;

    match outage_result {
        Ok(Ok(response)) => {
            if response.status().is_success() {
                return Err(
                    "request unexpectedly succeeded while postgres container was down".to_string(),
                );
            }
        }
        Ok(Err(_)) => {}
        Err(_) => {
            return Err(
                "request hung longer than 45s during postgres disconnect; possible deadlock"
                    .to_string(),
            );
        }
    }

    run_docker(["start", postgres_container.as_str()])?;
    wait_for_tcp_port_state(postgres_port, true).await?;

    let recovered_client = wait_for_login_recovery(&server).await?;
    recovered_client
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/disk/db-disconnect-suite/after-recovery.txt",
                "content": "created after postgres recovery",
                "is_base64": false,
            }),
        )
        .await?;
    assert_eq!(
        recovered_client
            .download_file("/disk/db-disconnect-suite/after-recovery.txt")
            .await?,
        b"created after postgres recovery".to_vec()
    );

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_smoke_handles_redis_disconnect_and_recovery() -> Result<(), String> {
    if env::var("FILEUNI_TEST_ENABLE_REDIS_DISCONNECT")
        .ok()
        .as_deref()
        != Some("1")
    {
        return Ok(());
    }

    let redis_container = env::var("FILEUNI_TEST_REDIS_CONTAINER_NAME")
        .map_err(|e| format!("missing FILEUNI_TEST_REDIS_CONTAINER_NAME: {e}"))?;
    let redis_port = env::var("FILEUNI_TEST_REDIS_PORT")
        .map_err(|e| format!("missing FILEUNI_TEST_REDIS_PORT: {e}"))?
        .parse::<u16>()
        .map_err(|e| format!("invalid FILEUNI_TEST_REDIS_PORT: {e}"))?;

    let server = TestServer::start().await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;

    let initial_sessions = client.get_json("/api/v1/users/auth/sessions").await?;
    if initial_sessions["sessions"]
        .as_array()
        .is_none_or(|sessions| sessions.is_empty())
    {
        return Err(format!(
            "expected at least one active session before redis outage, got: {initial_sessions}"
        ));
    }

    run_docker(["kill", redis_container.as_str()])?;
    wait_for_tcp_port_state(redis_port, false).await?;

    let outage_result = tokio::time::timeout(
        Duration::from_secs(20),
        client.get_raw_with_query("/api/v1/users/auth/sessions", &[]),
    )
    .await;

    match outage_result {
        Ok(Ok(response)) => {
            if response.status().is_success() {
                return Err(
                    "session list unexpectedly succeeded while redis container was down"
                        .to_string(),
                );
            }
        }
        Ok(Err(_)) => {}
        Err(_) => {
            return Err(
                "session list hung longer than 20s during redis disconnect; possible deadlock"
                    .to_string(),
            );
        }
    }

    run_docker(["start", redis_container.as_str()])?;
    wait_for_tcp_port_state(redis_port, true).await?;

    let recovered_sessions = wait_for_sessions_recovery(&client).await?;
    if recovered_sessions["sessions"].as_array().is_none() {
        return Err(format!(
            "expected session list response after redis restart, got: {recovered_sessions}"
        ));
    }

    Ok(())
}

fn run_docker<const N: usize>(args: [&str; N]) -> Result<(), String> {
    let output = Command::new("docker")
        .args(args)
        .output()
        .map_err(|e| format!("failed to run docker {:?}: {e}", args))?;
    if output.status.success() {
        return Ok(());
    }

    Err(format!(
        "docker {:?} failed with status {}\nstdout:\n{}\nstderr:\n{}",
        args,
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ))
}

async fn wait_for_tcp_port_state(port: u16, should_be_up: bool) -> Result<(), String> {
    for _ in 0..120 {
        let is_up = TcpStream::connect(("127.0.0.1", port)).is_ok();
        if is_up == should_be_up {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    let state = if should_be_up { "up" } else { "down" };
    Err(format!(
        "timed out waiting for tcp port {} to become {}",
        port, state
    ))
}

async fn wait_for_login_recovery(
    server: &TestServer,
) -> Result<common::AuthenticatedClient, String> {
    let mut last_error = String::new();
    for _ in 0..120 {
        match server.login(INITIAL_ADMIN_PASSWORD).await {
            Ok(client) => return Ok(client),
            Err(error) => last_error = error,
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    Err(format!(
        "timed out waiting for FileUni to recover login capability: {last_error}"
    ))
}

async fn wait_for_sessions_recovery(
    client: &common::AuthenticatedClient,
) -> Result<serde_json::Value, String> {
    let mut last_error = String::new();
    for _ in 0..120 {
        match client.get_json("/api/v1/users/auth/sessions").await {
            Ok(payload) => return Ok(payload),
            Err(error) => last_error = error,
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    Err(format!(
        "timed out waiting for FileUni session store to recover after redis restart: {last_error}"
    ))
}
