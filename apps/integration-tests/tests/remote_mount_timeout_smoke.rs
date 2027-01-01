mod common;

use std::fs::File;
use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use common::{INITIAL_ADMIN_PASSWORD, TestServer, TestServerOptions, expect_error};
use reqwest::StatusCode;
use serde_json::json;
use tempfile::TempDir;

const RCLONE_STARTUP_TIMEOUT: Duration = Duration::from_secs(30);

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remote_mount_timeout_smoke_fails_fast_without_blocking_other_operations()
-> Result<(), String> {
    let remote_root = tempfile::tempdir()
        .map_err(|e| format!("failed to create timeout remote temp dir: {e}"))?;
    let bucket_dir = remote_root.path().join("timeout-bucket");
    std::fs::create_dir_all(&bucket_dir)
        .map_err(|e| format!("failed to create timeout remote bucket: {e}"))?;
    let remote_s3_port = reserve_local_port()?;
    let rclone_server = RcloneServer::start_s3(
        remote_root.path(),
        remote_s3_port,
        "timeout-ak",
        "timeout-sk",
    )?;

    let server = TestServer::start_with_options(
        TestServerOptions::web_api().with_extra_storage_backends(vec![json!({
            "name": "timeout-s3-backend",
            "driver": "s3",
            "root": "/",
            "enable": true,
            "enable_recycle_bin": true,
            "options": {
                "endpoint": format!("http://127.0.0.1:{remote_s3_port}"),
                "region": "us-east-1",
                "bucket": "timeout-bucket",
                "access_key_id": "timeout-ak",
                "secret_access_key": "timeout-sk"
            }
        })]),
    )
    .await?;
    let admin = server.login(INITIAL_ADMIN_PASSWORD).await?;

    admin
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/disk/local-seed.txt",
                "content": "local seed for timeout sync",
                "is_base64": false,
            }),
        )
        .await?;

    let mount = admin
        .post_json(
            "/api/v1/file/mounts",
            json!({
                "name": "timeout-s3-mount",
                "kind": "backend",
                "backend_name": "timeout-s3-backend",
                "local_path": null,
                "mount_dir": "/timeout-s3",
                "quota_bytes": 0,
                "enable": true
            }),
        )
        .await?;
    let mount_id = mount["id"]
        .as_str()
        .ok_or_else(|| format!("missing timeout mount id: {mount}"))?
        .to_string();

    let mounts = admin.get_json("/api/v1/file/mounts").await?;
    let disk_mount_id = mounts["mounts"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["mount_dir"] == "/disk"))
        .and_then(|item| item["id"].as_str())
        .ok_or_else(|| format!("missing default /disk mount: {mounts}"))?
        .to_string();

    drop(rclone_server);
    tokio::time::sleep(Duration::from_millis(200)).await;

    let sync_response = admin
        .post_json_raw(
            "/api/v1/file/mounts/sync",
            json!({
                "source_mount_id": disk_mount_id,
                "target_mount_id": mount_id,
                "mode": "source_to_target"
            }),
        )
        .await?;
    expect_error(
        sync_response,
        StatusCode::INTERNAL_SERVER_ERROR,
        "FILE_OPERATION_FAILED",
    )
    .await?;

    let mounts_payload = admin.get_json("/api/v1/file/mounts").await?;
    let timeout_mount = mounts_payload["mounts"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["id"].as_str() == Some(mount_id.as_str())))
        .ok_or_else(|| format!("timeout mount missing from list: {mounts_payload}"))?;
    if timeout_mount["last_sync_status"].as_str() != Some("failed") {
        return Err(format!(
            "expected failed sync status after backend became unreachable, got: {timeout_mount}"
        ));
    }
    if timeout_mount["last_error"].as_str().is_none_or(|msg| msg.is_empty()) {
        return Err(format!(
            "expected persisted sync error on mount, got: {timeout_mount}"
        ));
    }

    admin
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/disk/after-timeout.txt",
                "content": "server still responsive after mount failure",
                "is_base64": false,
            }),
        )
        .await?;
    let bytes = admin.download_file("/disk/after-timeout.txt").await?;
    if bytes != b"server still responsive after mount failure" {
        return Err(format!(
            "unexpected bytes after failure recovery check: {:?}",
            bytes
        ));
    }

    admin
        .delete_json(&format!("/api/v1/file/mounts/{mount_id}"), json!({}))
        .await?;
    Ok(())
}

fn reserve_local_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("failed to reserve local port: {e}"))?;
    listener
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|e| format!("failed to read reserved local port: {e}"))
}

struct RcloneServer {
    _workspace: TempDir,
    child: Child,
}

impl RcloneServer {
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

        let mut command = Command::new("rclone");
        command
            .arg("serve")
            .arg(mode)
            .arg(root)
            .arg("--addr")
            .arg(format!("127.0.0.1:{port}"))
            .stdout(Stdio::from(stdout_file))
            .stderr(Stdio::from(stderr_file));
        for arg in extra_args {
            command.arg(arg);
        }

        let mut child = command
            .spawn()
            .map_err(|e| format!("failed to start rclone {mode} server: {e}"))?;
        wait_until_tcp_port(port, &mut child, &stdout_log_path, &stderr_log_path)?;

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

fn wait_until_tcp_port(
    port: u16,
    child: &mut Child,
    stdout_log_path: &Path,
    stderr_log_path: &Path,
) -> Result<(), String> {
    let deadline = Instant::now() + RCLONE_STARTUP_TIMEOUT;
    while Instant::now() < deadline {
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

        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return Ok(());
        }

        thread::sleep(Duration::from_millis(100));
    }

    Err(format!(
        "timed out waiting for rclone port {port}\nstdout:\n{}\nstderr:\n{}",
        read_text_file(stdout_log_path),
        read_text_file(stderr_log_path)
    ))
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
