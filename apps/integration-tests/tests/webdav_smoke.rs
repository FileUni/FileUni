mod common;

use std::time::Duration;

use common::{ADMIN_USERNAME, INITIAL_ADMIN_PASSWORD, TestServer, WEBDAV_MOUNT_PATH};
use reqwest::{Client, Method, Response, StatusCode, header};

const PROPFIND_ALLPROP_BODY: &str =
    r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:allprop/></d:propfind>"#;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn webdav_smoke_covers_list_upload_download_delete() -> Result<(), String> {
    let server = TestServer::start_webdav().await?;
    let admin_password = server
        .resolve_admin_password(INITIAL_ADMIN_PASSWORD)
        .await?;
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("failed to build WebDAV client: {e}"))?;

    let suite_dir_url = dav_url(&server, "/disk/webdav-suite/");
    let file_url = dav_url(&server, "/disk/webdav-suite/hello.txt");
    let root_url = dav_url(&server, "/");
    let file_body = b"hello from webdav smoke test".to_vec();

    let options_response = send_webdav_request(
        &client,
        &admin_password,
        Method::OPTIONS,
        dav_url(&server, "/"),
        None,
        &[],
    )
    .await?;
    if options_response.status() != StatusCode::NO_CONTENT {
        return Err(format!(
            "expected OPTIONS root to return 204, got {}",
            options_response.status()
        ));
    }
    let dav_header = options_response
        .headers()
        .get("DAV")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !dav_header.contains('1') {
        return Err(format!(
            "expected DAV header in OPTIONS response, got '{dav_header}'"
        ));
    }

    let mkcol_response = send_webdav_request(
        &client,
        &admin_password,
        dav_method("MKCOL")?,
        suite_dir_url.clone(),
        None,
        &[],
    )
    .await?;
    if mkcol_response.status() != StatusCode::CREATED {
        return Err(format!(
            "expected MKCOL to return 201, got {}",
            mkcol_response.status()
        ));
    }

    let put_response = send_webdav_request(
        &client,
        &admin_password,
        Method::PUT,
        file_url.clone(),
        Some(file_body.clone()),
        &[],
    )
    .await?;
    if !matches!(
        put_response.status(),
        StatusCode::CREATED | StatusCode::NO_CONTENT
    ) {
        return Err(format!(
            "expected PUT to return 201 or 204, got {}",
            put_response.status()
        ));
    }

    let propfind_before_delete =
        propfind_depth_one(&client, &admin_password, &suite_dir_url).await?;
    if propfind_before_delete.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected PROPFIND to return 207, got {}",
            propfind_before_delete.status()
        ));
    }
    let propfind_before_delete_body = read_text_response(propfind_before_delete).await?;
    if !propfind_before_delete_body.contains("hello.txt") {
        return Err(format!(
            "PROPFIND listing missing uploaded file: {propfind_before_delete_body}"
        ));
    }
    if !propfind_before_delete_body.contains("/disk/webdav-suite/") {
        return Err(format!(
            "PROPFIND listing missing collection href: {propfind_before_delete_body}"
        ));
    }
    assert_plain_webdav_multistatus(&propfind_before_delete_body, "collection PROPFIND")?;
    let root_propfind = propfind_depth_one(&client, &admin_password, &root_url).await?;
    let root_propfind_body = read_text_response(root_propfind).await?;
    if !root_propfind_body.contains(&format!("{}/", WEBDAV_MOUNT_PATH)) {
        return Err(format!(
            "root PROPFIND missing prefixed collection href: {root_propfind_body}"
        ));
    }
    if !root_propfind_body.contains(&format!("{}/disk/", WEBDAV_MOUNT_PATH)) {
        return Err(format!(
            "root PROPFIND missing prefixed child href: {root_propfind_body}"
        ));
    }
    assert_plain_webdav_multistatus(&root_propfind_body, "root PROPFIND")?;


    let root_propfind_empty =
        propfind_depth_one_without_body(&client, &admin_password, &root_url).await?;
    if root_propfind_empty.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected empty-body root PROPFIND to return 207, got {}",
            root_propfind_empty.status()
        ));
    }
    let root_propfind_empty_body = read_text_response(root_propfind_empty).await?;
    if !root_propfind_empty_body.contains(&format!("{}/", WEBDAV_MOUNT_PATH)) {
        return Err(format!(
            "empty-body root PROPFIND missing prefixed collection href: {root_propfind_empty_body}"
        ));
    }
    if !root_propfind_empty_body.contains(&format!("{}/disk/", WEBDAV_MOUNT_PATH)) {
        return Err(format!(
            "empty-body root PROPFIND missing prefixed child href: {root_propfind_empty_body}"
        ));
    }
    assert_plain_webdav_multistatus(&root_propfind_empty_body, "empty-body root PROPFIND")?;

    let suite_propfind_empty =
        propfind_depth_one_without_body(&client, &admin_password, &suite_dir_url).await?;
    if suite_propfind_empty.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected empty-body collection PROPFIND to return 207, got {}",
            suite_propfind_empty.status()
        ));
    }
    let suite_propfind_empty_body = read_text_response(suite_propfind_empty).await?;
    if !suite_propfind_empty_body.contains("hello.txt") {
        return Err(format!(
            "empty-body collection PROPFIND missing uploaded file: {suite_propfind_empty_body}"
        ));
    }
    assert_plain_webdav_multistatus(&suite_propfind_empty_body, "empty-body collection PROPFIND")?;

    let get_response = send_webdav_request(
        &client,
        &admin_password,
        Method::GET,
        file_url.clone(),
        None,
        &[],
    )
    .await?;
    if get_response.status() != StatusCode::OK {
        return Err(format!(
            "expected GET to return 200, got {}",
            get_response.status()
        ));
    }
    let downloaded = get_response
        .bytes()
        .await
        .map_err(|e| format!("failed to read WebDAV GET body: {e}"))?
        .to_vec();
    if downloaded != file_body {
        return Err(format!(
            "downloaded WebDAV file content mismatch: expected {:?}, got {:?}",
            file_body, downloaded
        ));
    }

    let delete_file_response = send_webdav_request(
        &client,
        &admin_password,
        Method::DELETE,
        file_url.clone(),
        None,
        &[],
    )
    .await?;
    if !matches!(
        delete_file_response.status(),
        StatusCode::NO_CONTENT | StatusCode::OK
    ) {
        return Err(format!(
            "expected DELETE file to return 204 or 200, got {}",
            delete_file_response.status()
        ));
    }

    let propfind_after_delete =
        propfind_depth_one(&client, &admin_password, &suite_dir_url).await?;
    let propfind_after_delete_body = read_text_response(propfind_after_delete).await?;
    if propfind_after_delete_body.contains("hello.txt") {
        return Err(format!(
            "deleted file still present in WebDAV PROPFIND listing: {propfind_after_delete_body}"
        ));
    }

    let delete_dir_response = send_webdav_request(
        &client,
        &admin_password,
        Method::DELETE,
        suite_dir_url,
        None,
        &[],
    )
    .await?;
    if !matches!(
        delete_dir_response.status(),
        StatusCode::NO_CONTENT | StatusCode::OK
    ) {
        return Err(format!(
            "expected DELETE directory to return 204 or 200, got {}",
            delete_dir_response.status()
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn webdav_move_rename_returns_success_and_is_immediately_visible() -> Result<(), String> {
    let server = TestServer::start_webdav().await?;
    let admin_password = server
        .resolve_admin_password(INITIAL_ADMIN_PASSWORD)
        .await?;
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("failed to build WebDAV move client: {e}"))?;

    let suite_dir_url = dav_url(&server, "/disk/move-suite/");
    let source_url = dav_url(&server, "/disk/move-suite/source.txt");
    let target_url = dav_url(&server, "/disk/move-suite/renamed.txt");
    let file_body = b"rename me".to_vec();

    let mkcol_response = send_webdav_request(
        &client,
        &admin_password,
        dav_method("MKCOL")?,
        suite_dir_url.clone(),
        None,
        &[],
    )
    .await?;
    if mkcol_response.status() != StatusCode::CREATED {
        return Err(format!(
            "expected MOVE suite MKCOL to return 201, got {}",
            mkcol_response.status()
        ));
    }

    let put_response = send_webdav_request(
        &client,
        &admin_password,
        Method::PUT,
        source_url.clone(),
        Some(file_body.clone()),
        &[],
    )
    .await?;
    if !matches!(
        put_response.status(),
        StatusCode::CREATED | StatusCode::NO_CONTENT
    ) {
        return Err(format!(
            "expected MOVE suite PUT to return 201 or 204, got {}",
            put_response.status()
        ));
    }

    let move_response = send_webdav_request(
        &client,
        &admin_password,
        dav_method("MOVE")?,
        source_url.clone(),
        None,
        &[("Destination", target_url.as_str())],
    )
    .await?;
    if !matches!(
        move_response.status(),
        StatusCode::CREATED | StatusCode::NO_CONTENT
    ) {
        return Err(format!(
            "expected MOVE to return 201 or 204, got {}",
            move_response.status()
        ));
    }

    let duplicate_move_response = send_webdav_request(
        &client,
        &admin_password,
        dav_method("MOVE")?,
        source_url.clone(),
        None,
        &[("Destination", target_url.as_str())],
    )
    .await?;
    if duplicate_move_response.status() != StatusCode::NOT_FOUND {
        return Err(format!(
            "expected duplicate MOVE to return 404 after the source is already moved, got {}\nruntime_dir={}\n{}",
            duplicate_move_response.status(),
            server.runtime_dir().display(),
            server.server_logs()
        ));
    }
    let old_get_response = send_webdav_request(
        &client,
        &admin_password,
        Method::GET,
        source_url.clone(),
        None,
        &[],
    )
    .await?;
    if old_get_response.status() != StatusCode::NOT_FOUND {
        return Err(format!(
            "expected old path GET to return 404 after MOVE, got {}\n{}",
            old_get_response.status(),
            server.server_logs()
        ));
    }

    let old_head_response = send_webdav_request(
        &client,
        &admin_password,
        Method::HEAD,
        source_url.clone(),
        None,
        &[],
    )
    .await?;
    if old_head_response.status().is_server_error() {
        return Err(format!(
            "expected old path HEAD to avoid 5xx after MOVE, got {}",
            old_head_response.status()
        ));
    }

    let old_propfind_response =
        propfind_depth_one_without_body(&client, &admin_password, &source_url).await?;
    if old_propfind_response.status() != StatusCode::NOT_FOUND {
        return Err(format!(
            "expected old path PROPFIND to return 404 after MOVE, got {}",
            old_propfind_response.status()
        ));
    }

    let old_propfind_depth_zero_response =
        propfind_depth_zero_without_body(&client, &admin_password, &source_url).await?;
    if old_propfind_depth_zero_response.status() != StatusCode::NOT_FOUND {
        return Err(format!(
            "expected old path Depth:0 PROPFIND to return 404 after MOVE, got {}",
            old_propfind_depth_zero_response.status()
        ));
    }

    let new_head_response = send_webdav_request(
        &client,
        &admin_password,
        Method::HEAD,
        target_url.clone(),
        None,
        &[],
    )
    .await?;
    if new_head_response.status() != StatusCode::OK {
        return Err(format!(
            "expected renamed path HEAD to return 200, got {}",
            new_head_response.status()
        ));
    }

    let new_propfind_depth_zero_response =
        propfind_depth_zero_without_body(&client, &admin_password, &target_url).await?;
    if new_propfind_depth_zero_response.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected renamed path Depth:0 PROPFIND to return 207, got {}",
            new_propfind_depth_zero_response.status()
        ));
    }
    let new_propfind_depth_zero_body = read_text_response(new_propfind_depth_zero_response).await?;
    if !new_propfind_depth_zero_body.contains("renamed.txt") {
        return Err(format!(
            "renamed path missing in Depth:0 PROPFIND after MOVE: {new_propfind_depth_zero_body}"
        ));
    }
    assert_plain_webdav_multistatus(&new_propfind_depth_zero_body, "MOVE suite Depth:0 PROPFIND")?;

    let new_get_response = send_webdav_request(
        &client,
        &admin_password,
        Method::GET,
        target_url.clone(),
        None,
        &[],
    )
    .await?;
    if new_get_response.status() != StatusCode::OK {
        return Err(format!(
            "expected renamed path GET to return 200, got {}",
            new_get_response.status()
        ));
    }
    let downloaded = new_get_response
        .bytes()
        .await
        .map_err(|e| format!("failed to read renamed WebDAV file body: {e}"))?
        .to_vec();
    if downloaded != file_body {
        return Err(format!(
            "renamed WebDAV file content mismatch: expected {:?}, got {:?}",
            file_body, downloaded
        ));
    }

    let empty_propfind_response =
        propfind_depth_one_without_body(&client, &admin_password, &suite_dir_url).await?;
    if empty_propfind_response.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected MOVE suite empty-body PROPFIND to return 207, got {}",
            empty_propfind_response.status()
        ));
    }
    let empty_propfind_body = read_text_response(empty_propfind_response).await?;
    if empty_propfind_body.contains("source.txt") {
        return Err(format!(
            "old file name still present after MOVE in empty-body PROPFIND: {empty_propfind_body}"
        ));
    }
    if !empty_propfind_body.contains("renamed.txt") {
        return Err(format!(
            "renamed file missing after MOVE in empty-body PROPFIND: {empty_propfind_body}"
        ));
    }
    assert_plain_webdav_multistatus(&empty_propfind_body, "MOVE suite empty-body PROPFIND")?;

    let propfind_response = propfind_depth_one(&client, &admin_password, &suite_dir_url).await?;
    if propfind_response.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected MOVE suite PROPFIND to return 207, got {}",
            propfind_response.status()
        ));
    }
    let propfind_body = read_text_response(propfind_response).await?;
    if propfind_body.contains("source.txt") {
        return Err(format!(
            "old file name still present after MOVE: {propfind_body}"
        ));
    }
    if !propfind_body.contains("renamed.txt") {
        return Err(format!("renamed file missing after MOVE: {propfind_body}"));
    }
    assert_plain_webdav_multistatus(&propfind_body, "MOVE suite PROPFIND")?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn webdav_move_directory_with_trailing_slash_stays_immediately_visible() -> Result<(), String>
{
    let server = TestServer::start_webdav().await?;
    let admin_password = server
        .resolve_admin_password(INITIAL_ADMIN_PASSWORD)
        .await?;
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("failed to build WebDAV directory move client: {e}"))?;

    let parent_url = dav_url(&server, "/disk/dir-move-suite/");
    let source_dir_url = dav_url(&server, "/disk/dir-move-suite/source-dir/");
    let target_dir_url = dav_url(&server, "/disk/dir-move-suite/renamed-dir/");
    let nested_file_url = dav_url(&server, "/disk/dir-move-suite/source-dir/nested.txt");
    let moved_nested_file_url = dav_url(&server, "/disk/dir-move-suite/renamed-dir/nested.txt");
    let file_body = b"nested rename payload".to_vec();

    for dir_url in [parent_url.clone(), source_dir_url.clone()] {
        let response = send_webdav_request(
            &client,
            &admin_password,
            dav_method("MKCOL")?,
            dir_url,
            None,
            &[],
        )
        .await?;
        if response.status() != StatusCode::CREATED {
            return Err(format!(
                "expected directory MOVE fixture MKCOL to return 201, got {}",
                response.status()
            ));
        }
    }

    let put_response = send_webdav_request(
        &client,
        &admin_password,
        Method::PUT,
        nested_file_url.clone(),
        Some(file_body.clone()),
        &[],
    )
    .await?;
    if !matches!(
        put_response.status(),
        StatusCode::CREATED | StatusCode::NO_CONTENT
    ) {
        return Err(format!(
            "expected directory MOVE fixture PUT to return 201 or 204, got {}",
            put_response.status()
        ));
    }

    let move_response = send_webdav_request(
        &client,
        &admin_password,
        dav_method("MOVE")?,
        source_dir_url.clone(),
        None,
        &[("Destination", target_dir_url.as_str())],
    )
    .await?;
    if !matches!(
        move_response.status(),
        StatusCode::CREATED | StatusCode::NO_CONTENT
    ) {
        return Err(format!(
            "expected directory MOVE to return 201 or 204, got {}\nruntime_dir={}\n{}",
            move_response.status(),
            server.runtime_dir().display(),
            server.server_logs()
        ));
    }

    let duplicate_move_response = send_webdav_request(
        &client,
        &admin_password,
        dav_method("MOVE")?,
        source_dir_url.clone(),
        None,
        &[("Destination", target_dir_url.as_str())],
    )
    .await?;
    if duplicate_move_response.status() != StatusCode::NOT_FOUND {
        return Err(format!(
            "expected duplicate directory MOVE to return 404 after the source is already moved, got {}\nruntime_dir={}\n{}",
            duplicate_move_response.status(),
            server.runtime_dir().display(),
            server.server_logs()
        ));
    }

    let old_dir_propfind =
        propfind_depth_one_without_body(&client, &admin_password, &source_dir_url).await?;
    if old_dir_propfind.status() != StatusCode::NOT_FOUND {
        return Err(format!(
            "expected old directory PROPFIND to return 404 after MOVE, got {}",
            old_dir_propfind.status()
        ));
    }

    let new_dir_propfind =
        propfind_depth_one_without_body(&client, &admin_password, &target_dir_url).await?;
    if new_dir_propfind.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected renamed directory PROPFIND to return 207, got {}",
            new_dir_propfind.status()
        ));
    }
    let new_dir_propfind_body = read_text_response(new_dir_propfind).await?;
    if !new_dir_propfind_body.contains("renamed-dir/")
        || !new_dir_propfind_body.contains("nested.txt")
    {
        return Err(format!(
            "renamed directory listing missing moved entries: {new_dir_propfind_body}"
        ));
    }
    if new_dir_propfind_body.contains("source-dir/") {
        return Err(format!(
            "old directory name still present after directory MOVE: {new_dir_propfind_body}"
        ));
    }
    assert_plain_webdav_multistatus(&new_dir_propfind_body, "directory MOVE PROPFIND")?;

    let moved_nested_get = send_webdav_request(
        &client,
        &admin_password,
        Method::GET,
        moved_nested_file_url,
        None,
        &[],
    )
    .await?;
    if moved_nested_get.status() != StatusCode::OK {
        return Err(format!(
            "expected moved nested file GET to return 200, got {}",
            moved_nested_get.status()
        ));
    }
    let moved_nested_bytes = moved_nested_get
        .bytes()
        .await
        .map_err(|e| format!("failed to read moved nested file body: {e}"))?
        .to_vec();
    if moved_nested_bytes != file_body {
        return Err(format!(
            "moved nested file content mismatch: expected {:?}, got {:?}",
            file_body, moved_nested_bytes
        ));
    }

    let parent_propfind =
        propfind_depth_one_without_body(&client, &admin_password, &parent_url).await?;
    if parent_propfind.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected parent PROPFIND after directory MOVE to return 207, got {}",
            parent_propfind.status()
        ));
    }
    let parent_propfind_body = read_text_response(parent_propfind).await?;
    if parent_propfind_body.contains("source-dir/")
        || !parent_propfind_body.contains("renamed-dir/")
    {
        let logs = server.server_logs();
        let grep: Vec<&str> = logs
            .lines()
            .filter(|l| {
                l.contains("list_impl INDEX")
                    || l.contains("WebDAV rename")
                    || l.contains("VFS move")
            })
            .collect();
        return Err(format!(
            "parent listing did not refresh after MOVE:\n{}\nserver_diag:\n{}",
            parent_propfind_body,
            grep.join("\n")
        ));
    }
    assert_plain_webdav_multistatus(&parent_propfind_body, "directory MOVE parent PROPFIND")?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn webdav_move_percent_encoded_path_stays_immediately_visible() -> Result<(), String> {
    let server = TestServer::start_webdav().await?;
    let admin_password = server
        .resolve_admin_password(INITIAL_ADMIN_PASSWORD)
        .await?;
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("failed to build WebDAV percent-encoded move client: {e}"))?;

    let suite_dir_url = dav_url(&server, "/disk/encoded-move-suite/");
    let source_url = dav_url(
        &server,
        "/disk/encoded-move-suite/report%202026%20%E4%BD%A0%E5%A5%BD.txt",
    );
    let target_url = dav_url(
        &server,
        "/disk/encoded-move-suite/renamed%20report%20%E4%B8%96%E7%95%8C.txt",
    );
    let file_body = b"encoded rename payload".to_vec();

    let mkcol_response = send_webdav_request(
        &client,
        &admin_password,
        dav_method("MKCOL")?,
        suite_dir_url.clone(),
        None,
        &[],
    )
    .await?;
    if mkcol_response.status() != StatusCode::CREATED {
        return Err(format!(
            "expected encoded MOVE suite MKCOL to return 201, got {}",
            mkcol_response.status()
        ));
    }

    let put_response = send_webdav_request(
        &client,
        &admin_password,
        Method::PUT,
        source_url.clone(),
        Some(file_body.clone()),
        &[],
    )
    .await?;
    if !matches!(
        put_response.status(),
        StatusCode::CREATED | StatusCode::NO_CONTENT
    ) {
        return Err(format!(
            "expected encoded MOVE suite PUT to return 201 or 204, got {}",
            put_response.status()
        ));
    }

    let move_response = send_webdav_request(
        &client,
        &admin_password,
        dav_method("MOVE")?,
        source_url.clone(),
        None,
        &[("Destination", target_url.as_str())],
    )
    .await?;
    if !matches!(
        move_response.status(),
        StatusCode::CREATED | StatusCode::NO_CONTENT
    ) {
        return Err(format!(
            "expected percent-encoded MOVE to return 201 or 204, got {}\nruntime_dir={}\n{}",
            move_response.status(),
            server.runtime_dir().display(),
            server.server_logs()
        ));
    }

    let duplicate_move_response = send_webdav_request(
        &client,
        &admin_password,
        dav_method("MOVE")?,
        source_url.clone(),
        None,
        &[("Destination", target_url.as_str())],
    )
    .await?;
    if duplicate_move_response.status() != StatusCode::NOT_FOUND {
        return Err(format!(
            "expected duplicate percent-encoded MOVE to return 404 after the source is already moved, got {}\nruntime_dir={}\n{}",
            duplicate_move_response.status(),
            server.runtime_dir().display(),
            server.server_logs()
        ));
    }

    let old_get_response = send_webdav_request(
        &client,
        &admin_password,
        Method::GET,
        source_url.clone(),
        None,
        &[],
    )
    .await?;
    if old_get_response.status() != StatusCode::NOT_FOUND {
        return Err(format!(
            "expected old percent-encoded path GET to return 404 after MOVE, got {}",
            old_get_response.status()
        ));
    }

    let new_get_response = send_webdav_request(
        &client,
        &admin_password,
        Method::GET,
        target_url.clone(),
        None,
        &[],
    )
    .await?;
    if new_get_response.status() != StatusCode::OK {
        return Err(format!(
            "expected renamed percent-encoded path GET to return 200, got {}",
            new_get_response.status()
        ));
    }
    let downloaded = new_get_response
        .bytes()
        .await
        .map_err(|e| format!("failed to read percent-encoded renamed body: {e}"))?
        .to_vec();
    if downloaded != file_body {
        return Err(format!(
            "percent-encoded renamed content mismatch: expected {:?}, got {:?}",
            file_body, downloaded
        ));
    }

    let suite_propfind =
        propfind_depth_one_without_body(&client, &admin_password, &suite_dir_url).await?;
    if suite_propfind.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected encoded MOVE suite PROPFIND to return 207, got {}",
            suite_propfind.status()
        ));
    }
    let suite_propfind_body = read_text_response(suite_propfind).await?;
    if suite_propfind_body.contains("report%202026%20")
        || suite_propfind_body.contains("report 2026 你好")
    {
        return Err(format!(
            "old percent-encoded file name still present after MOVE: {suite_propfind_body}"
        ));
    }
    if !suite_propfind_body.contains("renamed%20report%20%E4%B8%96%E7%95%8C.txt")
        && !suite_propfind_body.contains("renamed report 世界.txt")
    {
        return Err(format!(
            "renamed percent-encoded file missing after MOVE: {suite_propfind_body}"
        ));
    }
    assert_plain_webdav_multistatus(&suite_propfind_body, "percent-encoded MOVE PROPFIND")?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn webdav_root_compatibility_supports_head_options_and_propfind() -> Result<(), String> {
    let server = TestServer::start_webdav().await?;
    let admin_password = server
        .resolve_admin_password(INITIAL_ADMIN_PASSWORD)
        .await?;
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("failed to build WebDAV root compatibility client: {e}"))?;

    let root_url = dav_url(&server, "/");
    let suite_dir_url = dav_url(&server, "/disk/compat-suite/");
    let file_url = dav_url(&server, "/disk/compat-suite/probe.txt");

    let mkcol_response = send_webdav_request(
        &client,
        &admin_password,
        dav_method("MKCOL")?,
        suite_dir_url,
        None,
        &[],
    )
    .await?;
    if mkcol_response.status() != StatusCode::CREATED {
        return Err(format!(
            "expected compatibility MKCOL to return 201, got {}",
            mkcol_response.status()
        ));
    }

    let put_response = send_webdav_request(
        &client,
        &admin_password,
        Method::PUT,
        file_url,
        Some(b"root compatibility probe".to_vec()),
        &[],
    )
    .await?;
    if !matches!(
        put_response.status(),
        StatusCode::CREATED | StatusCode::NO_CONTENT
    ) {
        return Err(format!(
            "expected compatibility PUT to return 201 or 204, got {}",
            put_response.status()
        ));
    }

    let options_response = send_webdav_request(
        &client,
        &admin_password,
        Method::OPTIONS,
        root_url.clone(),
        None,
        &[],
    )
    .await?;
    if options_response.status() != StatusCode::NO_CONTENT {
        return Err(format!(
            "expected root OPTIONS to return 204, got {}",
            options_response.status()
        ));
    }
    assert_dav_headers(options_response.headers(), "root OPTIONS")?;

    let head_response = send_webdav_request(
        &client,
        &admin_password,
        Method::HEAD,
        root_url.clone(),
        None,
        &[],
    )
    .await?;
    if !matches!(
        head_response.status(),
        StatusCode::OK | StatusCode::METHOD_NOT_ALLOWED
    ) {
        return Err(format!(
            "expected root HEAD to return 200 or 405, got {}",
            head_response.status()
        ));
    }
    if head_response.status() == StatusCode::OK {
        assert_dav_headers(head_response.headers(), "root HEAD")?;
    }

    let propfind_response =
        propfind_depth_one_without_body(&client, &admin_password, &root_url).await?;
    if propfind_response.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected root empty-body PROPFIND to return 207, got {}",
            propfind_response.status()
        ));
    }
    let propfind_body = read_text_response(propfind_response).await?;
    if !propfind_body.contains(&format!("{}/", WEBDAV_MOUNT_PATH)) {
        return Err(format!(
            "root compatibility PROPFIND missing prefixed collection href: {propfind_body}"
        ));
    }
    if !propfind_body.contains(&format!("{}/disk/", WEBDAV_MOUNT_PATH)) {
        return Err(format!(
            "root compatibility PROPFIND missing prefixed child href: {propfind_body}"
        ));
    }
    assert_plain_webdav_multistatus(&propfind_body, "root compatibility PROPFIND")?;

    Ok(())
}

fn dav_url(server: &TestServer, suffix: &str) -> String {
    format!("{}{}{}", server.base_url(), WEBDAV_MOUNT_PATH, suffix)
}

fn dav_method(name: &str) -> Result<Method, String> {
    Method::from_bytes(name.as_bytes()).map_err(|e| format!("invalid WebDAV method {name}: {e}"))
}

async fn propfind_depth_one(
    client: &Client,
    admin_password: &str,
    url: &str,
) -> Result<Response, String> {
    send_webdav_request(
        client,
        admin_password,
        dav_method("PROPFIND")?,
        url.to_string(),
        Some(PROPFIND_ALLPROP_BODY.as_bytes().to_vec()),
        &[
            ("Depth", "1"),
            (
                header::CONTENT_TYPE.as_str(),
                "application/xml; charset=utf-8",
            ),
        ],
    )
    .await
}

async fn propfind_depth_one_without_body(
    client: &Client,
    admin_password: &str,
    url: &str,
) -> Result<Response, String> {
    send_webdav_request(
        client,
        admin_password,
        dav_method("PROPFIND")?,
        url.to_string(),
        None,
        &[("Depth", "1")],
    )
    .await
}

async fn propfind_depth_zero_without_body(
    client: &Client,
    admin_password: &str,
    url: &str,
) -> Result<Response, String> {
    send_webdav_request(
        client,
        admin_password,
        dav_method("PROPFIND")?,
        url.to_string(),
        None,
        &[("Depth", "0")],
    )
    .await
}

async fn send_webdav_request(
    client: &Client,
    admin_password: &str,
    method: Method,
    url: String,
    body: Option<Vec<u8>>,
    headers: &[(&str, &str)],
) -> Result<Response, String> {
    let mut builder = client
        .request(method, url)
        .basic_auth(ADMIN_USERNAME, Some(admin_password));
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    if let Some(body) = body {
        builder = builder.body(body);
    }
    builder
        .send()
        .await
        .map_err(|e| format!("WebDAV request failed: {e}"))
}

async fn read_text_response(response: Response) -> Result<String, String> {
    response
        .text()
        .await
        .map_err(|e| format!("failed to read WebDAV response text: {e}"))
}

fn assert_dav_headers(headers: &header::HeaderMap, context: &str) -> Result<(), String> {
    let dav_header = headers
        .get("DAV")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !dav_header.contains('1') {
        return Err(format!("{context} missing DAV header: {dav_header}"));
    }
    let author_via = headers
        .get("MS-Author-Via")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if author_via != "DAV" {
        return Err(format!(
            "{context} missing MS-Author-Via DAV header: {author_via}"
        ));
    }
    Ok(())
}

fn assert_plain_webdav_multistatus(body: &str, context: &str) -> Result<(), String> {
    for marker in [
        "<oc:fileid",
        "<oc:id",
        "<oc:favorite",
        "<oc:permissions",
        "<oc:size",
        "<nc:has-preview",
        "<nc:share-attributes",
        "<nc:note",
    ] {
        if body.contains(marker) {
            return Err(format!(
                "{context} unexpectedly exposed Nextcloud extension property {marker}: {body}"
            ));
        }
    }
    let mut hrefs = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find("<D:href>") {
        let after_start = &rest[start + "<D:href>".len()..];
        let Some(end) = after_start.find("</D:href>") else {
            break;
        };
        hrefs.push(after_start[..end].to_string());
        rest = &after_start[end + "</D:href>".len()..];
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut duplicates = Vec::new();
    for href in hrefs {
        if !seen.insert(href.clone()) {
            duplicates.push(href);
        }
    }
    if !duplicates.is_empty() {
        return Err(format!(
            "{context} returned duplicate href entries {duplicates:?}: {body}"
        ));
    }
    Ok(())
}
