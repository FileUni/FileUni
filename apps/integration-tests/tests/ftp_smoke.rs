mod common;

use std::io::{Cursor, Read};

use common::{ADMIN_USERNAME, INITIAL_ADMIN_PASSWORD, TestServer};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ftp_smoke_covers_list_upload_download_delete() -> Result<(), String> {
    let server = TestServer::start_ftp().await?;
    let port = server
        .ftp_port()
        .ok_or_else(|| "missing FTP port in test server".to_string())?;

    tokio::task::spawn_blocking(move || run_ftp_smoke_step(port))
        .await
        .map_err(|e| format!("FTP smoke task join failed: {e}"))?
}

fn run_ftp_smoke_step(port: u16) -> Result<(), String> {
    let addr = format!("127.0.0.1:{port}");
    let mut ftp = suppaftp::FtpStream::connect(addr).map_err(to_string_err)?;
    ftp.login(ADMIN_USERNAME, INITIAL_ADMIN_PASSWORD)
        .map_err(to_string_err)?;
    ftp.transfer_type(suppaftp::types::FileType::Binary)
        .map_err(to_string_err)?;
    run_ftp_active_list_step(&mut ftp)?;
    ftp.set_mode(suppaftp::types::Mode::Passive);

    let suite_dir = "disk/ftp-suite";
    let file_name = "hello.txt";
    let renamed_file_name = "renamed.txt";
    let payload = b"hello from ftp smoke test".to_vec();

    let _root_list = ftp.list(None).map_err(to_string_err)?;
    ftp.mkdir(suite_dir).map_err(to_string_err)?;
    ftp.cwd(suite_dir).map_err(to_string_err)?;

    let mut reader = Cursor::new(payload.clone());
    let _uploaded = ftp
        .put_file(file_name, &mut reader)
        .map_err(to_string_err)?;

    let list_after_upload = ftp.list(None).map_err(to_string_err)?;
    if !list_after_upload
        .iter()
        .any(|line| line.contains(file_name))
    {
        return Err(format!(
            "FTP LIST missing uploaded file: {:?}",
            list_after_upload
        ));
    }

    let mlsd_after_upload = ftp.mlsd(None).map_err(to_string_err)?;
    if !mlsd_after_upload
        .iter()
        .any(|line| line.contains(file_name))
    {
        return Err(format!(
            "FTP MLSD missing uploaded file: {:?}",
            mlsd_after_upload
        ));
    }

    ftp.rename(file_name, renamed_file_name)
        .map_err(to_string_err)?;

    let names_after_rename = ftp.nlst(None).map_err(to_string_err)?;
    if names_after_rename
        .iter()
        .any(|name| name.trim() == file_name)
        || !names_after_rename
            .iter()
            .any(|name| name.trim() == renamed_file_name)
    {
        return Err(format!(
            "FTP rename verification failed: {:?}",
            names_after_rename
        ));
    }

    let resume_offset = 5usize.min(payload.len());
    ftp.resume_transfer(resume_offset).map_err(to_string_err)?;
    let mut resumed_reader = ftp
        .retr_as_buffer(renamed_file_name)
        .map_err(to_string_err)?;
    let mut resumed_download = Vec::new();
    resumed_reader
        .read_to_end(&mut resumed_download)
        .map_err(to_string_err)?;
    if resumed_download != payload[resume_offset..] {
        return Err(format!(
            "FTP REST+RETR mismatch: expected {:?}, got {:?}",
            &payload[resume_offset..],
            resumed_download
        ));
    }

    let mut retr = ftp
        .retr_as_buffer(renamed_file_name)
        .map_err(to_string_err)?;
    let mut downloaded = Vec::new();
    retr.read_to_end(&mut downloaded).map_err(to_string_err)?;
    if downloaded != payload {
        return Err(format!(
            "FTP downloaded bytes mismatch: expected {:?}, got {:?}",
            payload, downloaded
        ));
    }

    ftp.rm(renamed_file_name).map_err(to_string_err)?;

    let list_after_delete = ftp.list(None).map_err(to_string_err)?;
    if list_after_delete
        .iter()
        .any(|line| line.contains(renamed_file_name))
    {
        return Err(format!(
            "FTP LIST still contains deleted file: {:?}",
            list_after_delete
        ));
    }

    let mlsd_after_delete = ftp.mlsd(None).map_err(to_string_err)?;
    if mlsd_after_delete
        .iter()
        .any(|line| line.contains(renamed_file_name))
    {
        return Err(format!(
            "FTP MLSD still contains deleted file: {:?}",
            mlsd_after_delete
        ));
    }

    ftp.cdup().map_err(to_string_err)?;
    ftp.rmdir("ftp-suite").map_err(to_string_err)?;
    let _ = ftp.quit();

    Ok(())
}

fn run_ftp_active_list_step(ftp: &mut suppaftp::FtpStream) -> Result<(), String> {
    ftp.set_mode(suppaftp::types::Mode::Active);

    let suite_dir = "ftp-active-suite";
    let _ = ftp.list(None).map_err(|e| format!("active list root: {e}"))?;
    ftp.mkdir("disk/ftp-active-suite").map_err(|e| format!("active mkdir: {e}"))?;

    let root_names = ftp.list(Some("disk")).map_err(|e| format!("active list disk: {e}"))?;
    if !root_names.iter().any(|name| name.contains(suite_dir)) {
        return Err(format!(
            "FTP active mode NLST missing created directory: {:?}",
            root_names
        ));
    }

    ftp.rmdir("disk/ftp-active-suite").map_err(|e| format!("active rmdir: {e}"))?;
    Ok(())
}

fn to_string_err<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}
