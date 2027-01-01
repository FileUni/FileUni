mod common;

use std::env;

use bytes::Bytes;
use common::{INITIAL_ADMIN_PASSWORD, TestServer, TestServerOptions};
use futures::{StreamExt, stream};

const LARGE_FILE_SIZE: u64 = 128 * 1024 * 1024;
const CHUNK_SIZE: usize = 1024 * 1024;
const HEAVY_CHUNK_SIZE: usize = 4 * 1024 * 1024;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_boundary_smoke_covers_large_streaming_upload_and_special_paths()
-> Result<(), String> {
    run_large_upload_boundary_case(
        LARGE_FILE_SIZE,
        CHUNK_SIZE,
        "/disk/boundary-suite",
        "special file [#%25] 中文 boundary.txt",
        true,
    )
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_api_boundary_smoke_covers_heavy_large_file_streaming_upload() -> Result<(), String> {
    let heavy_size_gib = match env::var("FILEUNI_TEST_HEAVY_LARGE_FILE_GIB") {
        Ok(value) => value
            .parse::<u64>()
            .map_err(|e| format!("invalid FILEUNI_TEST_HEAVY_LARGE_FILE_GIB '{value}': {e}"))?,
        Err(_) => return Ok(()),
    };
    let heavy_size = heavy_size_gib * 1024 * 1024 * 1024;

    run_large_upload_boundary_case(
        heavy_size,
        HEAVY_CHUNK_SIZE,
        "/disk/boundary-heavy-suite",
        "heavy-large-file-boundary.bin",
        false,
    )
    .await
}

async fn run_large_upload_boundary_case(
    file_size: u64,
    chunk_size: usize,
    parent_dir: &str,
    file_name: &str,
    verify_listing: bool,
) -> Result<(), String> {
    let quota_bytes = i64::try_from(file_size.saturating_add(512 * 1024 * 1024))
        .map_err(|e| format!("failed to convert heavy quota to i64: {e}"))?;
    let upload_max_file_size = file_size.saturating_add(chunk_size as u64);
    let server = TestServer::start_with_options(
        TestServerOptions::web_api()
            .with_default_quota_bytes(quota_bytes)
            .with_upload_max_file_size(upload_max_file_size)
            .with_client_timeout_secs(600),
    )
    .await?;
    let client = server.login(INITIAL_ADMIN_PASSWORD).await?;

    let nested_parent = [
        parent_dir,
        "segment-0123456789abcdef",
        "nested-abcdefghijklmnopqrstuvwxyz",
        "mix-[]-()-%25-space",
        "long-name-for-fileuni-boundary-tests",
    ]
    .join("/");
    let file_path = format!("{nested_parent}/{file_name}");
    let chunk_count = file_size / chunk_size as u64;

    let upload_stream = stream::iter((0..chunk_count).map(move |index| {
        let mut chunk = vec![0_u8; chunk_size];
        chunk[0] = b'A' + (index % 20) as u8;
        chunk[chunk_size - 1] = b'Z' - (index % 20) as u8;
        Ok::<Bytes, std::io::Error>(Bytes::from(chunk))
    }))
    .boxed();

    client
        .upload_raw_stream(&file_path, file_size, upload_stream)
        .await?;

    let stat = client
        .get_json_with_query("/api/v1/file/stat", &[("path", file_path.as_str())])
        .await?;
    assert_eq!(stat["path"].as_str(), Some(file_path.as_str()));
    assert_eq!(stat["size"].as_u64(), Some(file_size));

    if verify_listing {
        let listing = client
            .get_json_with_query("/api/v1/file/list", &[("path", nested_parent.as_str())])
            .await?;
        let entries = listing["data"]
            .as_array()
            .ok_or_else(|| format!("expected file listing array, got: {listing}"))?;
        if !entries
            .iter()
            .any(|entry| entry["path"].as_str() == Some(file_path.as_str()))
        {
            return Err(format!(
                "large uploaded file missing from listing: {listing}"
            ));
        }
    }

    let first_bytes = client.download_file_range(&file_path, 0, 15).await?;
    if first_bytes.first().copied() != Some(b'A') {
        return Err(format!(
            "unexpected first byte for ranged download: {:?}",
            first_bytes
        ));
    }

    let last_marker = b'Z' - ((chunk_count - 1) % 20) as u8;
    let tail_bytes = client
        .download_file_range(&file_path, file_size - 16, file_size - 1)
        .await?;
    if tail_bytes.last().copied() != Some(last_marker) {
        return Err(format!(
            "unexpected tail marker for ranged download: {:?}, expected {}",
            tail_bytes, last_marker
        ));
    }

    Ok(())
}
