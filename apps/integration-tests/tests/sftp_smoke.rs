mod common;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;

use common::{ADMIN_USERNAME, INITIAL_ADMIN_PASSWORD, TestServer};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sftp_smoke_covers_list_upload_download_delete() -> Result<(), String> {
    let server = TestServer::start_sftp().await?;
    let port = server
        .sftp_port()
        .ok_or_else(|| "missing SFTP port in test server".to_string())?;

    tokio::task::spawn_blocking(move || run_sftp_smoke_step(port))
        .await
        .map_err(|e| format!("SFTP smoke task join failed: {e}"))?
}

fn run_sftp_smoke_step(port: u16) -> Result<(), String> {
    let addr = format!("127.0.0.1:{port}");
    let tcp = TcpStream::connect(addr).map_err(to_string_err)?;
    tcp.set_read_timeout(Some(Duration::from_secs(20)))
        .map_err(to_string_err)?;
    tcp.set_write_timeout(Some(Duration::from_secs(20)))
        .map_err(to_string_err)?;

    let mut session = ssh2::Session::new().map_err(to_string_err)?;
    session.set_tcp_stream(tcp);
    session.handshake().map_err(to_string_err)?;
    session.set_timeout(15_000);
    session
        .userauth_password(ADMIN_USERNAME, INITIAL_ADMIN_PASSWORD)
        .map_err(to_string_err)?;
    if !session.authenticated() {
        return Err("SFTP authentication failed".to_string());
    }

    let sftp = session.sftp().map_err(to_string_err)?;
    let suite_dir = "disk/sftp-suite";
    let nested_dir = "disk/sftp-suite/nested";
    let remote_file = "disk/sftp-suite/hello.txt";
    let renamed_file = "disk/sftp-suite/renamed.txt";
    let nested_file = "disk/sftp-suite/nested/deep.txt";
    let payload = b"hello from sftp smoke test".to_vec();
    let nested_payload = b"hello from nested sftp smoke test".to_vec();

    let _root_entries = sftp.readdir(Path::new(".")).map_err(to_string_err)?;

    sftp.mkdir(Path::new(suite_dir), 0o755)
        .map_err(to_string_err)?;
    sftp.mkdir(Path::new(nested_dir), 0o755)
        .map_err(to_string_err)?;

    {
        let mut file = sftp.create(Path::new(remote_file)).map_err(to_string_err)?;
        file.write_all(&payload).map_err(to_string_err)?;
    }

    sftp.rename(Path::new(remote_file), Path::new(renamed_file), None)
        .map_err(to_string_err)?;

    {
        let mut file = sftp.create(Path::new(nested_file)).map_err(to_string_err)?;
        file.write_all(&nested_payload).map_err(to_string_err)?;
    }

    let dir_entries = sftp.readdir(Path::new(suite_dir)).map_err(to_string_err)?;
    if !contains_entry(&dir_entries, "renamed.txt") {
        return Err(format!(
            "SFTP directory listing missing renamed file: {:?}",
            dir_entries
                .iter()
                .map(|(path, _)| path.to_string_lossy().to_string())
                .collect::<Vec<_>>()
        ));
    }
    if !contains_entry(&dir_entries, "nested") {
        return Err(format!(
            "SFTP directory listing missing nested directory: {:?}",
            dir_entries
                .iter()
                .map(|(path, _)| path.to_string_lossy().to_string())
                .collect::<Vec<_>>()
        ));
    }

    let nested_entries = sftp.readdir(Path::new(nested_dir)).map_err(to_string_err)?;
    if !contains_entry(&nested_entries, "deep.txt") {
        return Err(format!(
            "SFTP nested directory listing missing deep file: {:?}",
            nested_entries
                .iter()
                .map(|(path, _)| path.to_string_lossy().to_string())
                .collect::<Vec<_>>()
        ));
    }

    let mut downloaded = Vec::new();
    sftp.open(Path::new(renamed_file))
        .map_err(to_string_err)?
        .read_to_end(&mut downloaded)
        .map_err(to_string_err)?;
    if downloaded != payload {
        return Err(format!(
            "SFTP downloaded bytes mismatch: expected {:?}, got {:?}",
            payload, downloaded
        ));
    }

    sftp.unlink(Path::new(renamed_file))
        .map_err(to_string_err)?;
    sftp.unlink(Path::new(nested_file)).map_err(to_string_err)?;

    let dir_entries_after_delete = sftp.readdir(Path::new(suite_dir)).map_err(to_string_err)?;
    if contains_entry(&dir_entries_after_delete, "renamed.txt") {
        return Err(format!(
            "SFTP directory listing still contains deleted file: {:?}",
            dir_entries_after_delete
                .iter()
                .map(|(path, _)| path.to_string_lossy().to_string())
                .collect::<Vec<_>>()
        ));
    }

    let nested_entries_after_delete = sftp.readdir(Path::new(nested_dir)).map_err(to_string_err)?;
    if contains_entry(&nested_entries_after_delete, "deep.txt") {
        return Err(format!(
            "SFTP nested directory listing still contains deleted file: {:?}",
            nested_entries_after_delete
                .iter()
                .map(|(path, _)| path.to_string_lossy().to_string())
                .collect::<Vec<_>>()
        ));
    }

    sftp.rmdir(Path::new(nested_dir)).map_err(to_string_err)?;
    sftp.rmdir(Path::new(suite_dir)).map_err(to_string_err)?;

    Ok(())
}

fn contains_entry(entries: &[(std::path::PathBuf, ssh2::FileStat)], expected_name: &str) -> bool {
    entries
        .iter()
        .any(|(path, _)| path.file_name().and_then(|name| name.to_str()) == Some(expected_name))
}

fn to_string_err<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}
