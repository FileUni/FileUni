mod common;

use std::fs::File;
use std::io::Read;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use common::TestServer;
use serde_json::json;
use tempfile::TempDir;

const RCLONE_STARTUP_TIMEOUT: Duration = Duration::from_secs(30);

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remote_mount_rclone_smoke_covers_webdav_and_s3_crud_and_sync_modes() -> Result<(), String>
{
    let server = TestServer::start().await?;
    let admin = server.login(common::INITIAL_ADMIN_PASSWORD).await?;

    let webdav_root =
        tempfile::tempdir().map_err(|e| format!("failed to create webdav temp dir: {e}"))?;
    std::fs::write(
        webdav_root.path().join("bidirectional-remote.txt"),
        b"remote side bidirectional payload",
    )
    .map_err(|e| format!("failed to seed bidirectional webdav file: {e}"))?;
    let webdav_port = reserve_local_port()?;
    let webdav_server =
        RcloneServer::start_webdav(webdav_root.path(), webdav_port, "mount-user", "mount-pass")?;
    let webdav_mount = admin
        .post_json(
            "/api/v1/file/mounts",
            json!({
                "name": "webdav-mount",
                "driver": "webdav",
                "root": "/",
                "mount_dir": "/remote-webdav",
                "sync_peer_dir": null,
                "sync_mode": 5,
                "sync_interval_minutes": 1,
                "sync_timeout_secs": 60,
                "enable": true,
                "options": {
                    "endpoint": format!("http://127.0.0.1:{webdav_port}/"),
                    "username": "mount-user",
                    "password": "mount-pass"
                }
            }),
        )
        .await?;
    exercise_mounted_file_lifecycle(&admin, "/remote-webdav", b"webdav mount payload").await?;
    let webdav_mount_id = webdav_mount["id"]
        .as_str()
        .ok_or_else(|| format!("missing webdav mount id: {webdav_mount}"))?
        .to_string();

    let updated_webdav_mount = admin
        .put_json(
            &format!("/api/v1/file/mounts/{webdav_mount_id}"),
            json!({
                "name": "webdav-mount-updated",
                "driver": "webdav",
                "root": "/",
                "mount_dir": "/remote-webdav-renamed",
                "sync_peer_dir": null,
                "sync_mode": 5,
                "sync_interval_minutes": 1,
                "sync_timeout_secs": 60,
                "enable": true,
                "options": {
                    "endpoint": format!("http://127.0.0.1:{webdav_port}/"),
                    "username": "mount-user",
                    "password": "mount-pass"
                }
            }),
        )
        .await?;
    if updated_webdav_mount["mount_dir"].as_str() != Some("/remote-webdav-renamed") {
        return Err(format!(
            "unexpected updated webdav mount payload: {updated_webdav_mount}"
        ));
    }
    common::expect_error(
        admin
            .get_raw_with_query("/api/v1/file/stat", &[("path", "/remote-webdav")])
            .await?,
        reqwest::StatusCode::NOT_FOUND,
        "FILE_NOT_FOUND",
    )
    .await?;
    exercise_mounted_file_lifecycle(&admin, "/remote-webdav-renamed", b"webdav updated payload")
        .await?;

    admin
        .put_json(
            &format!("/api/v1/file/mounts/{webdav_mount_id}"),
            json!({
                "name": "webdav-mount-disabled",
                "driver": "webdav",
                "root": "/",
                "mount_dir": "/remote-webdav-renamed",
                "sync_peer_dir": null,
                "sync_mode": 5,
                "sync_interval_minutes": 1,
                "sync_timeout_secs": 60,
                "enable": false,
                "options": {
                    "endpoint": format!("http://127.0.0.1:{webdav_port}/"),
                    "username": "mount-user",
                    "password": "mount-pass"
                }
            }),
        )
        .await?;
    common::expect_error(
        admin
            .get_raw_with_query("/api/v1/file/stat", &[("path", "/remote-webdav-renamed")])
            .await?,
        reqwest::StatusCode::NOT_FOUND,
        "FILE_NOT_FOUND",
    )
    .await?;

    admin
        .put_json(
            &format!("/api/v1/file/mounts/{webdav_mount_id}"),
            json!({
                "name": "webdav-mount-reenabled",
                "driver": "webdav",
                "root": "/",
                "mount_dir": "/remote-webdav-renamed",
                "sync_peer_dir": null,
                "sync_mode": 5,
                "sync_interval_minutes": 1,
                "sync_timeout_secs": 60,
                "enable": true,
                "options": {
                    "endpoint": format!("http://127.0.0.1:{webdav_port}/"),
                    "username": "mount-user",
                    "password": "mount-pass"
                }
            }),
        )
        .await?;
    exercise_mounted_file_lifecycle(
        &admin,
        "/remote-webdav-renamed",
        b"webdav reenabled payload",
    )
    .await?;

    admin
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/sync-webdav-peer" }),
        )
        .await?;
    admin
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/sync-webdav-peer/from-peer.txt",
                "content": "peer to mount sync payload",
                "is_base64": false,
            }),
        )
        .await?;

    let webdav_sync_mount = admin
        .post_json(
            "/api/v1/file/mounts",
            json!({
                "name": "webdav-sync-mount",
                "driver": "webdav",
                "root": "/",
                "mount_dir": "/remote-webdav-sync",
                "sync_peer_dir": "/sync-webdav-peer",
                "sync_mode": 1,
                "sync_interval_minutes": 1,
                "sync_timeout_secs": 60,
                "enable": true,
                "options": {
                    "endpoint": format!("http://127.0.0.1:{webdav_port}/"),
                    "username": "mount-user",
                    "password": "mount-pass"
                }
            }),
        )
        .await?;
    admin
        .post_json(
            &format!(
                "/api/v1/file/mounts/{}/sync",
                webdav_sync_mount["id"]
                    .as_str()
                    .ok_or_else(|| format!("missing webdav sync mount id: {webdav_sync_mount}"))?
            ),
            json!({}),
        )
        .await?;
    let synced_webdav_file = webdav_root.path().join("from-peer.txt");
    let synced_webdav_bytes = std::fs::read(&synced_webdav_file).map_err(|e| {
        format!(
            "failed to read synced webdav file '{}': {e}",
            synced_webdav_file.display()
        )
    })?;
    if synced_webdav_bytes != b"peer to mount sync payload" {
        return Err(format!(
            "unexpected synced webdav content: {:?}",
            synced_webdav_bytes
        ));
    }
    admin
        .delete_json(
            &format!(
                "/api/v1/file/mounts/{}",
                webdav_sync_mount["id"].as_str().unwrap_or_default()
            ),
            json!({}),
        )
        .await?;

    let webdav_peer_mirror_root =
        tempfile::tempdir().map_err(|e| format!("failed to create webdav peer mirror dir: {e}"))?;
    std::fs::write(
        webdav_peer_mirror_root.path().join("mirror-extra.txt"),
        b"remote extra should be deleted",
    )
    .map_err(|e| format!("failed to seed peer mirror extra file: {e}"))?;
    let webdav_peer_mirror_port = reserve_local_port()?;
    let webdav_peer_mirror_server = RcloneServer::start_webdav(
        webdav_peer_mirror_root.path(),
        webdav_peer_mirror_port,
        "mount-user",
        "mount-pass",
    )?;
    admin
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/sync-webdav-peer-mirror" }),
        )
        .await?;
    admin
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/sync-webdav-peer-mirror/mirror-source.txt",
                "content": "peer mirror payload",
                "is_base64": false,
            }),
        )
        .await?;
    let webdav_mirror_mount = admin
        .post_json(
            "/api/v1/file/mounts",
            json!({
                "name": "webdav-mirror-mount",
                "driver": "webdav",
                "root": "/",
                "mount_dir": "/remote-webdav-mirror",
                "sync_peer_dir": "/sync-webdav-peer-mirror",
                "sync_mode": 2,
                "sync_interval_minutes": 1,
                "sync_timeout_secs": 60,
                "enable": true,
                "options": {
                    "endpoint": format!("http://127.0.0.1:{webdav_peer_mirror_port}/"),
                    "username": "mount-user",
                    "password": "mount-pass"
                }
            }),
        )
        .await?;
    admin
        .post_json(
            &format!(
                "/api/v1/file/mounts/{}/sync",
                webdav_mirror_mount["id"].as_str().ok_or_else(|| format!(
                    "missing webdav mirror mount id: {webdav_mirror_mount}"
                ))?
            ),
            json!({}),
        )
        .await
        .map_err(|e| format!("webdav peer-to-mount mirror sync failed: {e}"))?;
    let mirror_listing = admin
        .get_json_with_query("/api/v1/file/list", &[("path", "/remote-webdav-mirror")])
        .await?;
    let mirror_entries = mirror_listing["data"]
        .as_array()
        .ok_or_else(|| format!("unexpected webdav mirror listing payload: {mirror_listing}"))?;
    if !mirror_entries
        .iter()
        .any(|entry| entry["path"].as_str() == Some("/remote-webdav-mirror/mirror-source.txt"))
    {
        return Err(format!(
            "mirrored webdav file missing from mount listing: {mirror_listing}"
        ));
    }
    if mirror_entries
        .iter()
        .any(|entry| entry["path"].as_str() == Some("/remote-webdav-mirror/mirror-extra.txt"))
    {
        return Err(format!(
            "mirror extra file still visible after peer mirror sync: {mirror_listing}"
        ));
    }
    admin
        .delete_json(
            &format!(
                "/api/v1/file/mounts/{}",
                webdav_mirror_mount["id"].as_str().unwrap_or_default()
            ),
            json!({}),
        )
        .await?;
    drop(webdav_peer_mirror_server);

    admin
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/sync-bi-peer" }),
        )
        .await?;
    admin
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/sync-bi-peer/local-only.txt",
                "content": "local side bidirectional payload",
                "is_base64": false,
            }),
        )
        .await?;
    let webdav_bidirectional_mount = admin
        .post_json(
            "/api/v1/file/mounts",
            json!({
                "name": "webdav-bidirectional-mount",
                "driver": "webdav",
                "root": "/",
                "mount_dir": "/remote-webdav-bi",
                "sync_peer_dir": "/sync-bi-peer",
                "sync_mode": 5,
                "sync_interval_minutes": 1,
                "sync_timeout_secs": 60,
                "enable": true,
                "options": {
                    "endpoint": format!("http://127.0.0.1:{webdav_port}/"),
                    "username": "mount-user",
                    "password": "mount-pass"
                }
            }),
        )
        .await?;
    admin
        .post_json(
            &format!(
                "/api/v1/file/mounts/{}/sync",
                webdav_bidirectional_mount["id"]
                    .as_str()
                    .ok_or_else(|| format!(
                        "missing webdav bidirectional mount id: {webdav_bidirectional_mount}"
                    ))?
            ),
            json!({}),
        )
        .await?;
    let synced_bidirectional_local = admin
        .download_file("/sync-bi-peer/bidirectional-remote.txt")
        .await?;
    if synced_bidirectional_local != b"remote side bidirectional payload" {
        return Err(format!(
            "unexpected bidirectional synced local content: {:?}",
            synced_bidirectional_local
        ));
    }
    let synced_bidirectional_remote = std::fs::read(webdav_root.path().join("local-only.txt"))
        .map_err(|e| format!("failed to read bidirectional remote file: {e}"))?;
    if synced_bidirectional_remote != b"local side bidirectional payload" {
        return Err(format!(
            "unexpected bidirectional synced remote content: {:?}",
            synced_bidirectional_remote
        ));
    }
    admin
        .delete_json(
            &format!(
                "/api/v1/file/mounts/{}",
                webdav_bidirectional_mount["id"]
                    .as_str()
                    .unwrap_or_default()
            ),
            json!({}),
        )
        .await?;

    admin
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/remote-webdav-renamed/persist-after-delete.txt",
                "content": "webdav content should survive mount deletion",
                "is_base64": false,
            }),
        )
        .await?;

    admin
        .delete_json(&format!("/api/v1/file/mounts/{webdav_mount_id}"), json!({}))
        .await?;
    common::expect_error(
        admin
            .get_raw_with_query("/api/v1/file/stat", &[("path", "/remote-webdav-renamed")])
            .await?,
        reqwest::StatusCode::NOT_FOUND,
        "FILE_NOT_FOUND",
    )
    .await?;
    let mounts_after_delete = admin.get_json("/api/v1/file/mounts").await?;
    let mounts_items = mounts_after_delete["mounts"]
        .as_array()
        .ok_or_else(|| format!("unexpected mounts list payload: {mounts_after_delete}"))?;
    if mounts_items
        .iter()
        .any(|item| item["id"].as_str() == Some(webdav_mount_id.as_str()))
    {
        return Err(format!(
            "deleted webdav mount still present in mount list: {mounts_after_delete}"
        ));
    }
    let persisted_webdav_remote =
        std::fs::read(webdav_root.path().join("persist-after-delete.txt")).map_err(|e| {
            format!("failed to read persisted webdav remote file after delete: {e}")
        })?;
    if persisted_webdav_remote != b"webdav content should survive mount deletion" {
        return Err(format!(
            "unexpected persisted webdav bytes after mount delete: {:?}",
            persisted_webdav_remote
        ));
    }
    drop(webdav_server);

    let s3_root = tempfile::tempdir().map_err(|e| format!("failed to create s3 temp dir: {e}"))?;
    let bucket_dir = s3_root.path().join("test-bucket");
    std::fs::create_dir_all(&bucket_dir).map_err(|e| {
        format!(
            "failed to create rclone s3 bucket dir '{}': {e}",
            bucket_dir.display()
        )
    })?;
    let s3_remote_seed = bucket_dir.join("from-remote.txt");
    std::fs::write(&s3_remote_seed, b"mount to peer sync payload").map_err(|e| {
        format!(
            "failed to write s3 remote seed '{}': {e}",
            s3_remote_seed.display()
        )
    })?;
    let s3_port = reserve_local_port()?;
    let s3_server = RcloneServer::start_s3(s3_root.path(), s3_port, "rclone-ak", "rclone-sk")?;
    let s3_mount = admin
        .post_json(
            "/api/v1/file/mounts",
            json!({
                "name": "s3-mount",
                "driver": "s3",
                "root": "/",
                "mount_dir": "/remote-s3",
                "sync_peer_dir": null,
                "sync_mode": 5,
                "sync_interval_minutes": 1,
                "sync_timeout_secs": 60,
                "enable": true,
                "options": {
                    "endpoint": format!("http://127.0.0.1:{s3_port}"),
                    "region": "us-east-1",
                    "bucket": "test-bucket",
                    "access_key_id": "rclone-ak",
                    "secret_access_key": "rclone-sk"
                }
            }),
        )
        .await?;
    exercise_mounted_file_lifecycle(&admin, "/remote-s3", b"s3 mount payload").await?;

    admin
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/sync-s3-peer" }),
        )
        .await?;
    let s3_sync_mount = admin
        .post_json(
            "/api/v1/file/mounts",
            json!({
                "name": "s3-sync-mount",
                "driver": "s3",
                "root": "/",
                "mount_dir": "/remote-s3-sync",
                "sync_peer_dir": "/sync-s3-peer",
                "sync_mode": 3,
                "sync_interval_minutes": 1,
                "sync_timeout_secs": 60,
                "enable": true,
                "options": {
                    "endpoint": format!("http://127.0.0.1:{s3_port}"),
                    "region": "us-east-1",
                    "bucket": "test-bucket",
                    "access_key_id": "rclone-ak",
                    "secret_access_key": "rclone-sk"
                }
            }),
        )
        .await?;
    admin
        .post_json(
            &format!(
                "/api/v1/file/mounts/{}/sync",
                s3_sync_mount["id"]
                    .as_str()
                    .ok_or_else(|| format!("missing s3 sync mount id: {s3_sync_mount}"))?
            ),
            json!({}),
        )
        .await?;
    let synced_local_bytes = admin.download_file("/sync-s3-peer/from-remote.txt").await?;
    if synced_local_bytes != b"mount to peer sync payload" {
        return Err(format!(
            "unexpected synced s3 peer content: {:?}",
            synced_local_bytes
        ));
    }
    admin
        .delete_json(
            &format!(
                "/api/v1/file/mounts/{}",
                s3_sync_mount["id"].as_str().unwrap_or_default()
            ),
            json!({}),
        )
        .await?;

    admin
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/sync-s3-peer-mirror" }),
        )
        .await?;
    let s3_mirror_server_root =
        tempfile::tempdir().map_err(|e| format!("failed to create s3 mirror temp dir: {e}"))?;
    let s3_mirror_bucket_dir = s3_mirror_server_root.path().join("test-bucket");
    std::fs::create_dir_all(&s3_mirror_bucket_dir)
        .map_err(|e| format!("failed to create s3 mirror bucket dir: {e}"))?;
    std::fs::write(
        s3_mirror_bucket_dir.join("mirror-from-remote.txt"),
        b"remote mirror payload",
    )
    .map_err(|e| format!("failed to seed s3 mirror source file: {e}"))?;
    let s3_mirror_port = reserve_local_port()?;
    let s3_mirror_server = RcloneServer::start_s3(
        s3_mirror_server_root.path(),
        s3_mirror_port,
        "rclone-ak",
        "rclone-sk",
    )?;
    let s3_mirror_mount = admin
        .post_json(
            "/api/v1/file/mounts",
            json!({
                "name": "s3-mirror-mount",
                "driver": "s3",
                "root": "/",
                "mount_dir": "/remote-s3-mirror",
                "sync_peer_dir": "/sync-s3-peer-mirror",
                "sync_mode": 4,
                "sync_interval_minutes": 1,
                "sync_timeout_secs": 60,
                "enable": true,
                "options": {
                    "endpoint": format!("http://127.0.0.1:{s3_mirror_port}"),
                    "region": "us-east-1",
                    "bucket": "test-bucket",
                    "access_key_id": "rclone-ak",
                    "secret_access_key": "rclone-sk"
                }
            }),
        )
        .await?;
    admin
        .post_json(
            &format!(
                "/api/v1/file/mounts/{}/sync",
                s3_mirror_mount["id"]
                    .as_str()
                    .ok_or_else(|| format!("missing s3 mirror mount id: {s3_mirror_mount}"))?
            ),
            json!({}),
        )
        .await
        .map_err(|e| {
            format!(
                "s3 mount-to-peer mirror sync failed: {e}\nserver logs:\n{}",
                server.server_logs()
            )
        })?;
    let mirrored_local_bytes = admin
        .download_file("/sync-s3-peer-mirror/mirror-from-remote.txt")
        .await?;
    if mirrored_local_bytes != b"remote mirror payload" {
        return Err(format!(
            "unexpected mirrored local s3 content: {:?}",
            mirrored_local_bytes
        ));
    }
    admin
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/sync-s3-peer-mirror/local-extra.txt",
                "content": "peer extra should be deleted",
                "is_base64": false,
            }),
        )
        .await?;
    admin
        .post_json(
            &format!(
                "/api/v1/file/mounts/{}/sync",
                s3_mirror_mount["id"]
                    .as_str()
                    .ok_or_else(|| format!("missing s3 mirror mount id: {s3_mirror_mount}"))?
            ),
            json!({}),
        )
        .await
        .map_err(|e| {
            format!(
                "s3 mount-to-peer mirror sync failed: {e}\nserver logs:\n{}",
                server.server_logs()
            )
        })?;
    common::expect_error(
        admin
            .get_raw_with_query(
                "/api/v1/file/stat",
                &[("path", "/sync-s3-peer-mirror/local-extra.txt")],
            )
            .await?,
        reqwest::StatusCode::NOT_FOUND,
        "FILE_NOT_FOUND",
    )
    .await?;
    admin
        .delete_json(
            &format!(
                "/api/v1/file/mounts/{}",
                s3_mirror_mount["id"].as_str().unwrap_or_default()
            ),
            json!({}),
        )
        .await?;
    drop(s3_mirror_server);

    admin
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/remote-s3/persist-after-delete.txt",
                "content": "s3 content should survive mount deletion",
                "is_base64": false,
            }),
        )
        .await?;

    let s3_mount_id = s3_mount["id"]
        .as_str()
        .ok_or_else(|| format!("missing s3 mount id: {s3_mount}"))?
        .to_string();
    admin
        .delete_json(&format!("/api/v1/file/mounts/{s3_mount_id}"), json!({}))
        .await?;
    let persisted_s3_remote = std::fs::read(bucket_dir.join("persist-after-delete.txt"))
        .map_err(|e| format!("failed to read persisted s3 remote file after delete: {e}"))?;
    if persisted_s3_remote != b"s3 content should survive mount deletion" {
        return Err(format!(
            "unexpected persisted s3 bytes after mount delete: {:?}",
            persisted_s3_remote
        ));
    }
    drop(s3_server);

    Ok(())
}

async fn exercise_mounted_file_lifecycle(
    client: &common::AuthenticatedClient,
    mount_dir: &str,
    payload: &[u8],
) -> Result<(), String> {
    let file_path = if mount_dir == "/" {
        "/hello.txt".to_string()
    } else {
        format!("{mount_dir}/hello.txt")
    };

    client
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": file_path,
                "content": String::from_utf8_lossy(payload),
                "is_base64": false,
            }),
        )
        .await?;

    let listing = client
        .get_json_with_query("/api/v1/file/list", &[("path", mount_dir)])
        .await?;
    let entries = listing["data"]
        .as_array()
        .ok_or_else(|| format!("unexpected mount listing payload: {listing}"))?;
    if !entries
        .iter()
        .any(|entry| entry["path"].as_str() == Some(file_path.as_str()))
    {
        return Err(format!("mounted file missing from list: {listing}"));
    }

    let downloaded = client.download_file(&file_path).await?;
    if downloaded != payload {
        return Err(format!(
            "mounted file bytes mismatch: expected {:?}, got {:?}",
            payload, downloaded
        ));
    }

    client
        .delete_json("/api/v1/file/delete", json!({ "path": file_path }))
        .await?;

    let listing_after_delete = client
        .get_json_with_query("/api/v1/file/list", &[("path", mount_dir)])
        .await?;
    let entries_after_delete = listing_after_delete["data"]
        .as_array()
        .ok_or_else(|| format!("unexpected mount listing payload: {listing_after_delete}"))?;
    if entries_after_delete
        .iter()
        .any(|entry| entry["path"].as_str() == Some(file_path.as_str()))
    {
        return Err(format!(
            "mounted file still present after delete: {listing_after_delete}"
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remote_mount_root_target_webdav_smoke_supports_overlaying_user_root() -> Result<(), String>
{
    let server = TestServer::start().await?;
    let admin = server.login(common::INITIAL_ADMIN_PASSWORD).await?;

    admin
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/local-before-root-mount.txt",
                "content": "local root payload",
                "is_base64": false,
            }),
        )
        .await?;

    let remote_root =
        tempfile::tempdir().map_err(|e| format!("failed to create root temp dir: {e}"))?;
    std::fs::write(
        remote_root.path().join("remote-root-only.txt"),
        b"remote root payload",
    )
    .map_err(|e| format!("failed to seed remote root file: {e}"))?;
    let webdav_port = reserve_local_port()?;
    let webdav_server =
        RcloneServer::start_webdav(remote_root.path(), webdav_port, "mount-user", "mount-pass")?;

    let root_mount = admin
        .post_json(
            "/api/v1/file/mounts",
            json!({
                "name": "root-webdav-mount",
                "driver": "webdav",
                "root": "/",
                "mount_dir": "/",
                "sync_peer_dir": null,
                "sync_mode": 5,
                "sync_interval_minutes": 1,
                "sync_timeout_secs": 60,
                "enable": true,
                "options": {
                    "endpoint": format!("http://127.0.0.1:{webdav_port}/"),
                    "username": "mount-user",
                    "password": "mount-pass"
                }
            }),
        )
        .await?;
    let root_mount_id = root_mount["id"]
        .as_str()
        .ok_or_else(|| format!("missing root mount id: {root_mount}"))?
        .to_string();

    let mounted_root_listing = admin
        .get_json_with_query("/api/v1/file/list", &[("path", "/")])
        .await?;
    let mounted_root_entries = mounted_root_listing["data"]
        .as_array()
        .ok_or_else(|| format!("unexpected root listing payload: {mounted_root_listing}"))?;
    if !mounted_root_entries
        .iter()
        .any(|entry| entry["path"].as_str() == Some("/remote-root-only.txt"))
    {
        return Err(format!(
            "remote root file missing after root mount: {mounted_root_listing}"
        ));
    }
    if mounted_root_entries
        .iter()
        .any(|entry| entry["path"].as_str() == Some("/local-before-root-mount.txt"))
    {
        return Err(format!(
            "local root file should be hidden while root mount is active: {mounted_root_listing}"
        ));
    }

    admin
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/root-created.txt",
                "content": "root mount payload",
                "is_base64": false,
            }),
        )
        .await?;
    let downloaded_root_bytes = admin.download_file("/root-created.txt").await?;
    if downloaded_root_bytes != b"root mount payload" {
        return Err(format!(
            "unexpected downloaded bytes from root mount: {:?}",
            downloaded_root_bytes
        ));
    }
    let root_remote_bytes = std::fs::read(remote_root.path().join("root-created.txt"))
        .map_err(|e| format!("failed to read root-mounted remote file: {e}"))?;
    if root_remote_bytes != b"root mount payload" {
        return Err(format!(
            "unexpected root-mounted remote bytes: {:?}",
            root_remote_bytes
        ));
    }
    admin
        .delete_json(
            "/api/v1/file/delete",
            json!({ "path": "/root-created.txt" }),
        )
        .await?;

    admin
        .delete_json(&format!("/api/v1/file/mounts/{root_mount_id}"), json!({}))
        .await?;
    drop(webdav_server);

    let local_root_listing = admin
        .get_json_with_query("/api/v1/file/list", &[("path", "/")])
        .await?;
    let local_root_entries = local_root_listing["data"]
        .as_array()
        .ok_or_else(|| format!("unexpected local root listing payload: {local_root_listing}"))?;
    if !local_root_entries
        .iter()
        .any(|entry| entry["path"].as_str() == Some("/local-before-root-mount.txt"))
    {
        return Err(format!(
            "local root file missing after deleting root mount: {local_root_listing}"
        ));
    }

    Ok(())
}

struct RcloneServer {
    _workspace: TempDir,
    child: Child,
}

impl RcloneServer {
    fn start_webdav(root: &Path, port: u16, user: &str, pass: &str) -> Result<Self, String> {
        Self::start(
            "webdav",
            root,
            port,
            ["--user", user, "--pass", pass].as_slice(),
        )
    }

    fn start_s3(
        root: &Path,
        port: u16,
        access_key: &str,
        secret_key: &str,
    ) -> Result<Self, String> {
        let auth_key = format!("{access_key},{secret_key}");
        Self::start(
            "s3",
            root,
            port,
            ["--auth-key", auth_key.as_str()].as_slice(),
        )
    }

    fn start(mode: &str, root: &Path, port: u16, extra_args: &[&str]) -> Result<Self, String> {
        let workspace =
            tempfile::tempdir().map_err(|e| format!("failed to create rclone temp dir: {e}"))?;
        let stdout_log_path = workspace.path().join(format!("rclone-{mode}.stdout.log"));
        let stderr_log_path = workspace.path().join(format!("rclone-{mode}.stderr.log"));
        let stdout_file = File::create(&stdout_log_path).map_err(|e| {
            format!(
                "failed to create rclone stdout log '{}': {e}",
                stdout_log_path.display()
            )
        })?;
        let stderr_file = File::create(&stderr_log_path).map_err(|e| {
            format!(
                "failed to create rclone stderr log '{}': {e}",
                stderr_log_path.display()
            )
        })?;

        let addr = format!("127.0.0.1:{port}");
        let mut command = Command::new("rclone");
        command.arg("serve").arg(mode).arg("--addr").arg(&addr);
        for arg in extra_args {
            command.arg(arg);
        }
        command
            .arg(root)
            .stdout(Stdio::from(stdout_file))
            .stderr(Stdio::from(stderr_file));

        let mut child = command
            .spawn()
            .map_err(|e| format!("failed to spawn rclone serve {mode}: {e}"))?;

        wait_until_port_ready(port, &mut child, &stdout_log_path, &stderr_log_path)?;

        Ok(Self {
            _workspace: workspace,
            child,
        })
    }
}

impl Drop for RcloneServer {
    fn drop(&mut self) {
        if let Ok(None) = self.child.try_wait() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn reserve_local_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("failed to reserve local port: {e}"))?;
    listener
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|e| format!("failed to read reserved local port: {e}"))
}

fn wait_until_port_ready(
    port: u16,
    child: &mut Child,
    stdout_log_path: &Path,
    stderr_log_path: &Path,
) -> Result<(), String> {
    let deadline = Instant::now() + RCLONE_STARTUP_TIMEOUT;
    let addr = SocketAddr::from(([127, 0, 0, 1], port));

    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| format!("failed to poll rclone process status: {e}"))?
        {
            return Err(format!(
                "rclone exited before port {port} became ready with status {status}\nstdout:\n{}\nstderr:\n{}",
                read_text_file(stdout_log_path),
                read_text_file(stderr_log_path)
            ));
        }

        if TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok() {
            return Ok(());
        }

        if Instant::now() >= deadline {
            return Err(format!(
                "timed out waiting for rclone port {port} to become ready\nstdout:\n{}\nstderr:\n{}",
                read_text_file(stdout_log_path),
                read_text_file(stderr_log_path)
            ));
        }

        std::thread::sleep(Duration::from_millis(200));
    }
}

fn read_text_file(path: &Path) -> String {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(e) => return format!("<failed to open '{}': {e}>", path.display()),
    };
    let mut buffer = String::new();
    if let Err(e) = file.read_to_string(&mut buffer) {
        return format!("<failed to read '{}': {e}>", path.display());
    }
    if buffer.is_empty() {
        "<empty>".to_string()
    } else {
        buffer
    }
}
