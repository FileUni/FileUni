mod common;

use std::time::Duration;

use common::{ADMIN_USERNAME, INITIAL_ADMIN_PASSWORD, TestServer};
use reqwest::{Client, Method, Response, StatusCode, header};

const PROPFIND_ALLPROP_BODY: &str =
    r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:allprop/></d:propfind>"#;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nextcloud_chunked_smoke_covers_client_style_chunk_upload_flow() -> Result<(), String> {
    let server = TestServer::start_webdav().await?;
    let admin_password = server
        .resolve_admin_password(INITIAL_ADMIN_PASSWORD)
        .await?;
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("failed to build Nextcloud chunked-upload client: {e}"))?;

    exercise_chunked_upload(
        &server,
        &client,
        &admin_password,
        ChunkedUploadCase {
            upload_id: "chunk-session-001",
            destination_suffix: "/disk/nextcloud-chunked-suite/chunked.txt",
            chunks: &[
                chunk_spec("00002", b"nextcloud chunk upload"),
                chunk_spec("00001", b"hello from "),
            ],
            existing_target_url: None,
            expected: [
                b"hello from ".as_slice(),
                b"nextcloud chunk upload".as_slice(),
            ]
            .concat(),
        },
    )
    .await?;

    let overwrite_target_url = nc_dav_url(&server, "/disk/nextcloud-chunked-suite/existing.txt");
    let seed_response = send_nextcloud_dav_request(
        &client,
        &admin_password,
        Method::PUT,
        overwrite_target_url.clone(),
        Some(b"old file body".to_vec()),
        &[],
    )
    .await?;
    if !matches!(
        seed_response.status(),
        StatusCode::CREATED | StatusCode::NO_CONTENT
    ) {
        return Err(format!(
            "expected initial PUT for overwrite seed to return 201 or 204, got {}",
            seed_response.status()
        ));
    }

    exercise_chunked_upload(
        &server,
        &client,
        &admin_password,
        ChunkedUploadCase {
            upload_id: "chunk-session-002",
            destination_suffix: "/disk/nextcloud-chunked-suite/existing.txt",
            chunks: &[
                chunk_spec("00003", b"upload"),
                chunk_spec("00001", b"replace existing "),
                chunk_spec("00002", b"nextcloud file "),
            ],
            existing_target_url: Some(overwrite_target_url),
            expected: [
                b"replace existing ".as_slice(),
                b"nextcloud file ".as_slice(),
                b"upload".as_slice(),
            ]
            .concat(),
        },
    )
    .await?;

    let large_part_one = build_marked_chunk(2 * 1024 * 1024 + 11, b'A', b'a');
    let large_part_two = build_marked_chunk(2 * 1024 * 1024 + 13, b'B', b'b');
    let large_part_three_stale = build_marked_chunk(2 * 1024 * 1024 + 17, b'X', b'x');
    let large_part_three_retry = build_marked_chunk(2 * 1024 * 1024 + 17, b'C', b'c');
    let large_part_four = build_marked_chunk(2 * 1024 * 1024 + 19, b'D', b'd');
    let large_part_five = build_marked_chunk(2 * 1024 * 1024 + 23, b'E', b'e');
    let large_expected = [
        large_part_one.as_slice(),
        large_part_two.as_slice(),
        large_part_three_retry.as_slice(),
        large_part_four.as_slice(),
        large_part_five.as_slice(),
    ]
    .concat();

    exercise_chunked_upload(
        &server,
        &client,
        &admin_password,
        ChunkedUploadCase {
            upload_id: "chunk-session-003",
            destination_suffix: "/disk/nextcloud-chunked-suite/desktop-large.bin",
            chunks: &[
                chunk_spec("00005", large_part_five.as_slice()),
                chunk_spec("00003", large_part_three_stale.as_slice()),
                chunk_spec("00001", large_part_one.as_slice()),
                chunk_spec("00004", large_part_four.as_slice()),
                chunk_spec("00003", large_part_three_retry.as_slice()),
                chunk_spec("00002", large_part_two.as_slice()),
            ],
            existing_target_url: None,
            expected: large_expected,
        },
    )
    .await?;

    Ok(())
}

struct ChunkedUploadCase<'a> {
    upload_id: &'a str,
    destination_suffix: &'a str,
    chunks: &'a [ChunkSpec<'a>],
    existing_target_url: Option<String>,
    expected: Vec<u8>,
}

async fn exercise_chunked_upload(
    server: &TestServer,
    client: &Client,
    admin_password: &str,
    case: ChunkedUploadCase<'_>,
) -> Result<(), String> {
    let destination_url = nc_dav_url(server, case.destination_suffix);
    let total_length = case.expected.len().to_string();
    let session_url = format!(
        "{}/remote.php/dav/uploads/{}/{}",
        server.base_url(),
        ADMIN_USERNAME,
        case.upload_id
    );

    let create_response = send_nextcloud_dav_request(
        client,
        admin_password,
        dav_method("MKCOL")?,
        session_url.clone(),
        None,
        &[
            ("Destination", destination_url.as_str()),
            ("OC-Total-Length", total_length.as_str()),
        ],
    )
    .await?;
    if create_response.status() != StatusCode::CREATED {
        return Err(format!(
            "expected Nextcloud upload session MKCOL to return 201, got {}",
            create_response.status()
        ));
    }

    for chunk in case.chunks {
        let put_response = send_nextcloud_dav_request(
            client,
            admin_password,
            Method::PUT,
            format!("{session_url}/{}", chunk.part_name),
            Some(chunk.bytes.to_vec()),
            &[],
        )
        .await?;
        if put_response.status() != StatusCode::CREATED {
            return Err(format!(
                "expected Nextcloud chunk PUT for part {} to return 201, got {}",
                chunk.part_name,
                put_response.status()
            ));
        }
    }

    let propfind_response = send_nextcloud_dav_request(
        client,
        admin_password,
        dav_method("PROPFIND")?,
        session_url.clone(),
        Some(PROPFIND_ALLPROP_BODY.as_bytes().to_vec()),
        &[
            ("Depth", "1"),
            (
                header::CONTENT_TYPE.as_str(),
                "application/xml; charset=utf-8",
            ),
        ],
    )
    .await?;
    if propfind_response.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected Nextcloud upload session PROPFIND to return 207, got {}",
            propfind_response.status()
        ));
    }
    let propfind_body = read_text_response(propfind_response).await?;
    for chunk in case.chunks {
        if !propfind_body.contains(chunk.part_name) {
            return Err(format!(
                "expected chunk PROPFIND listing to contain part {}: {propfind_body}",
                chunk.part_name
            ));
        }
    }

    let move_response = send_nextcloud_dav_request(
        client,
        admin_password,
        dav_method("MOVE")?,
        format!("{session_url}/.file"),
        None,
        &[
            ("Destination", destination_url.as_str()),
            ("X-OC-Mtime", "1735689600"),
        ],
    )
    .await?;
    if move_response.status() != StatusCode::CREATED {
        return Err(format!(
            "expected Nextcloud chunk MOVE finalization to return 201, got {}",
            move_response.status()
        ));
    }
    let move_headers = move_response.headers();
    if move_headers.get("OC-FileId").is_none() {
        return Err("expected Nextcloud chunk completion to include OC-FileId".to_string());
    }
    if move_headers
        .get("X-NC-OwnerId")
        .and_then(|value| value.to_str().ok())
        != Some(ADMIN_USERNAME)
    {
        return Err(format!(
            "expected X-NC-OwnerId=admin, got {:?}",
            move_headers.get("X-NC-OwnerId")
        ));
    }
    if move_headers
        .get("X-OC-MTime")
        .and_then(|value| value.to_str().ok())
        != Some("accepted")
    {
        return Err(format!(
            "expected X-OC-MTime=accepted, got {:?}",
            move_headers.get("X-OC-MTime")
        ));
    }

    let get_response = send_nextcloud_dav_request(
        client,
        admin_password,
        Method::GET,
        destination_url.clone(),
        None,
        &[],
    )
    .await?;
    if get_response.status() != StatusCode::OK {
        return Err(format!(
            "expected completed Nextcloud chunked file GET to return 200, got {}",
            get_response.status()
        ));
    }
    let downloaded = get_response
        .bytes()
        .await
        .map_err(|e| format!("failed to read completed Nextcloud chunked file: {e}"))?
        .to_vec();
    if downloaded != case.expected {
        return Err(format!(
            "Nextcloud chunked upload bytes mismatch: expected {}, got {}",
            describe_payload(&case.expected),
            describe_payload(&downloaded)
        ));
    }

    if let Some(existing_target_url) = case.existing_target_url
        && downloaded == b"old file body"
    {
        return Err(format!(
            "expected chunked upload to replace existing target file, but content remained old: {existing_target_url}"
        ));
    }

    let post_complete_propfind = send_nextcloud_dav_request(
        client,
        admin_password,
        dav_method("PROPFIND")?,
        session_url.clone(),
        Some(PROPFIND_ALLPROP_BODY.as_bytes().to_vec()),
        &[("Depth", "0")],
    )
    .await?;
    if post_complete_propfind.status() != StatusCode::NOT_FOUND {
        return Err(format!(
            "expected upload session to be removed after completion, got {}",
            post_complete_propfind.status()
        ));
    }

    let delete_response = send_nextcloud_dav_request(
        client,
        admin_password,
        Method::DELETE,
        destination_url,
        None,
        &[],
    )
    .await?;
    if !matches!(
        delete_response.status(),
        StatusCode::NO_CONTENT | StatusCode::NOT_FOUND
    ) {
        return Err(format!(
            "expected cleanup DELETE to return 204 or 404, got {}",
            delete_response.status()
        ));
    }

    Ok(())
}

#[derive(Clone, Copy)]
struct ChunkSpec<'a> {
    part_name: &'a str,
    bytes: &'a [u8],
}

fn chunk_spec<'a>(part_name: &'a str, bytes: &'a [u8]) -> ChunkSpec<'a> {
    ChunkSpec { part_name, bytes }
}

fn build_marked_chunk(size: usize, first: u8, fill: u8) -> Vec<u8> {
    let mut chunk = vec![fill; size.max(1)];
    chunk[0] = first;
    chunk[size.saturating_sub(1)] = first;
    chunk
}

fn describe_payload(bytes: &[u8]) -> String {
    let preview = bytes
        .iter()
        .take(32)
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join("");
    format!("len={}, preview={preview}", bytes.len())
}

fn nc_dav_url(server: &TestServer, suffix: &str) -> String {
    format!(
        "{}/remote.php/dav/files/{}{}",
        server.base_url(),
        ADMIN_USERNAME,
        suffix
    )
}

fn dav_method(method: &str) -> Result<Method, String> {
    Method::from_bytes(method.as_bytes())
        .map_err(|e| format!("failed to build DAV method {method}: {e}"))
}

async fn read_text_response(response: Response) -> Result<String, String> {
    response
        .text()
        .await
        .map_err(|e| format!("failed to read response body as text: {e}"))
}

async fn send_nextcloud_dav_request(
    client: &Client,
    admin_password: &str,
    method: Method,
    url: String,
    body: Option<Vec<u8>>,
    headers: &[(&str, &str)],
) -> Result<Response, String> {
    let mut request = client
        .request(method, &url)
        .basic_auth(ADMIN_USERNAME, Some(admin_password));
    for (key, value) in headers {
        request = request.header(*key, *value);
    }
    if let Some(body) = body {
        request = request.body(body);
    }
    request
        .send()
        .await
        .map_err(|e| format!("failed to send DAV request to {url}: {e}"))
}
