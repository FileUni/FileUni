mod common;

use std::fs::File;
use std::io::Read;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use common::{TestServer, TestServerOptions};
use reqwest::StatusCode;
use serde_json::json;
use tempfile::TempDir;

const RCLONE_STARTUP_TIMEOUT: Duration = Duration::from_secs(30);

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remote_mount_rclone_smoke_covers_backend_mounts_and_manual_sync() -> Result<(), String> {
    let webdav_root =
        tempfile::tempdir().map_err(|e| format!("failed to create webdav temp dir: {e}"))?;
    let webdav_port = reserve_local_port()?;
    let _webdav_server =
        RcloneServer::start_webdav(webdav_root.path(), webdav_port, "mount-user", "mount-pass")?;
    let s3_root = tempfile::tempdir().map_err(|e| format!("failed to create s3 temp dir: {e}"))?;
    let bucket_dir = s3_root.path().join("mount-bucket");
    std::fs::create_dir_all(&bucket_dir)
        .map_err(|e| format!("failed to create s3 bucket dir: {e}"))?;
    let s3_port = reserve_local_port()?;
    let _s3_server = RcloneServer::start_s3(s3_root.path(), s3_port, "mount-ak", "mount-sk")?;

    let server = TestServer::start_with_options(
        TestServerOptions::web_api().with_extra_storage_backends(vec![
            json!({
                "name": "remote-webdav-backend",
                "driver": "webdav",
                "root": "/",
                "enable": true,
                "enable_recycle_bin": true,
                "options": {
                    "endpoint": format!("http://127.0.0.1:{webdav_port}/"),
                    "username": "mount-user",
                    "password": "mount-pass"
                }
            }),
            json!({
                "name": "remote-s3-backend",
                "driver": "s3",
                "root": "/",
                "enable": true,
                "enable_recycle_bin": false,
                "options": {
                    "endpoint": format!("http://127.0.0.1:{s3_port}"),
                    "region": "us-east-1",
                    "bucket": "mount-bucket",
                    "access_key_id": "mount-ak",
                    "secret_access_key": "mount-sk"
                }
            }),
        ]),
    )
    .await?;
    let admin = server.login(common::INITIAL_ADMIN_PASSWORD).await?;

    let root_create = admin
        .post_json_raw(
            "/api/v1/file/create-dir",
            json!({ "path": "/Notes" }),
        )
        .await?;
    common::expect_error(root_create, StatusCode::FORBIDDEN, "FORBIDDEN")
        .await?;

    let webdav_mount = admin
        .post_json(
            "/api/v1/file/mounts",
            json!({
                "name": "webdav-mount",
                "kind": "backend",
                "backend_name": "remote-webdav-backend",
                "local_path": null,
                "mount_dir": "/remote-webdav",
                "quota_bytes": 0,
                "enable": true
            }),
        )
        .await?;
    let webdav_mount_id = webdav_mount["id"]
        .as_str()
        .ok_or_else(|| format!("missing webdav mount id: {webdav_mount}"))?
        .to_string();
    let s3_mount = admin
        .post_json(
            "/api/v1/file/mounts",
            json!({
                "name": "s3-mount",
                "kind": "backend",
                "backend_name": "remote-s3-backend",
                "local_path": null,
                "mount_dir": "/remote-s3",
                "quota_bytes": 0,
                "enable": true
            }),
        )
        .await?;

    exercise_mounted_file_lifecycle(&admin, "/remote-webdav", b"hello webdav mount").await?;
    exercise_mounted_file_lifecycle(&admin, "/remote-s3", b"hello s3 mount").await?;

    let mounts = admin.get_json("/api/v1/file/mounts").await?;
    let disk_mount_id = mounts["mounts"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["mount_dir"] == "/disk"))
        .and_then(|item| item["id"].as_str())
        .ok_or_else(|| format!("missing default /disk mount: {mounts}"))?
        .to_string();

    admin
        .post_json(
            "/api/v1/file/create",
            json!({ "path": "/disk/sync-from-disk.txt", "content": "from disk", "is_base64": false }),
        )
        .await?;
    admin
        .post_json(
            "/api/v1/file/mounts/sync",
            json!({ "source_mount_id": disk_mount_id, "target_mount_id": webdav_mount_id, "mode": "source_to_target" }),
        )
        .await?;
    let synced = admin.download_file("/remote-webdav/sync-from-disk.txt").await?;
    if synced != b"from disk" {
        return Err(format!("source_to_target sync mismatch: {synced:?}"));
    }

    admin
        .post_json(
            "/api/v1/file/create",
            json!({ "path": "/remote-webdav/sync-to-disk.txt", "content": "to disk", "is_base64": false }),
        )
        .await?;
    admin
        .post_json(
            "/api/v1/file/mounts/sync",
            json!({ "source_mount_id": disk_mount_id, "target_mount_id": webdav_mount_id, "mode": "target_to_source" }),
        )
        .await?;
    let synced_back = admin.download_file("/disk/sync-to-disk.txt").await?;
    if synced_back != b"to disk" {
        return Err(format!("target_to_source sync mismatch: {synced_back:?}"));
    }

    admin
        .post_json(
            "/api/v1/file/create",
            json!({ "path": "/disk/merge-disk.txt", "content": "merge disk", "is_base64": false }),
        )
        .await?;
    admin
        .post_json(
            "/api/v1/file/create",
            json!({ "path": "/remote-webdav/merge-webdav.txt", "content": "merge webdav", "is_base64": false }),
        )
        .await?;
    admin
        .post_json(
            "/api/v1/file/mounts/sync",
            json!({ "source_mount_id": disk_mount_id, "target_mount_id": webdav_mount_id, "mode": "merge_latest" }),
        )
        .await?;
    if admin.download_file("/remote-webdav/merge-disk.txt").await? != b"merge disk" {
        return Err("merge_latest did not copy disk file to webdav mount".to_string());
    }
    if admin.download_file("/disk/merge-webdav.txt").await? != b"merge webdav" {
        return Err("merge_latest did not copy webdav file to disk mount".to_string());
    }

    let renamed = admin
        .put_json(
            &format!("/api/v1/file/mounts/{webdav_mount_id}"),
            json!({
                "name": "webdav-renamed",
                "kind": "backend",
                "backend_name": "remote-webdav-backend",
                "local_path": null,
                "mount_dir": "/remote-webdav-renamed",
                "quota_bytes": 0,
                "enable": true
            }),
        )
        .await?;
    if renamed["mount_dir"] != "/remote-webdav-renamed" {
        return Err(format!("mount rename failed: {renamed}"));
    }
    if admin
        .download_file("/remote-webdav-renamed/sync-from-disk.txt")
        .await?
        != b"from disk"
    {
        return Err("renamed mount lost synced file".to_string());
    }

    let s3_mount_id = s3_mount["id"]
        .as_str()
        .ok_or_else(|| format!("missing s3 mount id: {s3_mount}"))?
        .to_string();
    admin
        .delete_json(&format!("/api/v1/file/mounts/{s3_mount_id}"), json!({}))
        .await?;
    admin
        .delete_json(&format!("/api/v1/file/mounts/{webdav_mount_id}"), json!({}))
        .await?;
    Ok(())
}

async fn exercise_mounted_file_lifecycle(
    client: &common::AuthenticatedClient,
    mount_dir: &str,
    payload: &[u8],
) -> Result<(), String> {
    let file_path = format!("{mount_dir}/hello.txt");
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
