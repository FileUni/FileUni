mod common;

use std::fs::File;
use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use common::{INITIAL_ADMIN_PASSWORD, TestServer, expect_error};
use reqwest::StatusCode;
use serde_json::json;
use tempfile::TempDir;

const RCLONE_STARTUP_TIMEOUT: Duration = Duration::from_secs(30);

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remote_mount_timeout_smoke_fails_fast_without_blocking_other_operations()
-> Result<(), String> {
    let server = TestServer::start().await?;
    let admin = server.login(INITIAL_ADMIN_PASSWORD).await?;
    let remote_root = tempfile::tempdir()
        .map_err(|e| format!("failed to create timeout remote temp dir: {e}"))?;
    let bucket_name = "timeout-bucket";
    let bucket_dir = remote_root.path().join(bucket_name);
    std::fs::create_dir_all(&bucket_dir).map_err(|e| {
        format!(
            "failed to create timeout remote bucket '{}': {e}",
            bucket_dir.display()
        )
    })?;
    let remote_s3_port = reserve_local_port()?;
    let access_key_id = "timeout-ak".to_string();
    let secret_access_key = "timeout-sk".to_string();
    let rclone_server = RcloneServer::start_s3(
        remote_root.path(),
        remote_s3_port,
        &access_key_id,
        &secret_access_key,
    )?;

    admin
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/timeout-sync-peer" }),
        )
        .await?;
    admin
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/timeout-sync-peer/local-seed.txt",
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
                "driver": "s3",
                "root": "/",
                "mount_dir": "/timeout-s3",
                "sync_peer_dir": "/timeout-sync-peer",
                "sync_mode": 1,
                "sync_interval_minutes": 1,
                "sync_timeout_secs": 2,
                "enable": true,
                "options": {
                    "endpoint": format!("http://127.0.0.1:{remote_s3_port}"),
                    "region": "us-east-1",
                    "bucket": bucket_name,
                    "access_key_id": access_key_id.clone(),
                    "secret_access_key": secret_access_key.clone()
                }
            }),
        )
        .await?;
    let mount_id = mount["id"]
        .as_str()
        .ok_or_else(|| format!("missing timeout mount id: {mount}"))?
        .to_string();

    drop(rclone_server);
    tokio::time::sleep(Duration::from_millis(200)).await;
    let blackhole = TcpBlackholeServer::start(remote_s3_port)?;

    let sync_response = admin
        .post_json_raw(&format!("/api/v1/file/mounts/{mount_id}/sync"), json!({}))
        .await?;
    let sync_error = expect_error(
        sync_response,
        StatusCode::INTERNAL_SERVER_ERROR,
        "FILE_OPERATION_FAILED",
    )
    .await?;
    let sync_message = sync_error["msg"]
        .as_str()
        .ok_or_else(|| format!("missing timeout sync error message: {sync_error}"))?;
    if !sync_message.to_ascii_lowercase().contains("timed out") {
        return Err(format!(
            "expected timeout-oriented mount sync failure, got: {sync_error}"
        ));
    }

    let mounts_payload = admin.get_json("/api/v1/file/mounts").await?;
    let mounts = mounts_payload["mounts"]
        .as_array()
        .ok_or_else(|| format!("unexpected mounts payload: {mounts_payload}"))?;
    let timeout_mount = mounts
        .iter()
        .find(|item| item["id"].as_str() == Some(mount_id.as_str()))
        .ok_or_else(|| format!("timeout mount missing from list: {mounts_payload}"))?;
    if timeout_mount["last_sync_status"].as_str() != Some("failed") {
        return Err(format!(
            "expected failed sync status after timeout, got: {timeout_mount}"
        ));
    }
    if !timeout_mount["last_error"]
        .as_str()
        .is_some_and(|msg| msg.to_ascii_lowercase().contains("timed out"))
    {
        return Err(format!(
            "expected persisted timeout error on mount, got: {timeout_mount}"
        ));
    }

    admin
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/after-timeout.txt",
                "content": "server still responsive after mount timeout",
                "is_base64": false,
            }),
        )
        .await?;
    let bytes = admin.download_file("/after-timeout.txt").await?;
    if bytes != b"server still responsive after mount timeout" {
        return Err(format!(
            "unexpected bytes after timeout recovery check: {:?}",
            bytes
        ));
    }

    admin
        .delete_json(&format!("/api/v1/file/mounts/{mount_id}"), json!({}))
        .await?;

    drop(blackhole);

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

struct TcpBlackholeServer {
    stop: Arc<AtomicBool>,
    join_handle: Option<JoinHandle<()>>,
}

impl TcpBlackholeServer {
    fn start(port: u16) -> Result<Self, String> {
        let listener = TcpListener::bind(("127.0.0.1", port))
            .map_err(|e| format!("failed to bind blackhole tcp listener on {port}: {e}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("failed to make blackhole listener nonblocking: {e}"))?;

        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let join_handle = thread::spawn(move || {
            let mut held_connections: Vec<TcpStream> = Vec::new();
            while !stop_flag.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => held_connections.push(stream),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(25));
                    }
                    Err(_) => break,
                }
            }
        });

        Ok(Self {
            stop,
            join_handle: Some(join_handle),
        })
    }
}

impl Drop for TcpBlackholeServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
    }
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
