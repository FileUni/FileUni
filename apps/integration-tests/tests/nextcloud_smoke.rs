mod common;

use std::time::Duration;

use common::{ADMIN_USERNAME, INITIAL_ADMIN_PASSWORD, TestServer};
use reqwest::{Client, Method, Response, StatusCode, header};
use serde_json::Value;

const PROPFIND_ALLPROP_BODY: &str =
    r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:allprop/></d:propfind>"#;
const SEARCH_BY_DISPLAYNAME_BODY: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:searchrequest xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns">
  <d:basicsearch>
    <d:select>
      <d:prop>
        <d:displayname/>
        <oc:fileid/>
      </d:prop>
    </d:select>
    <d:from>
      <d:scope>
        <d:href>/remote.php/dav/files/admin/</d:href>
        <d:depth>infinity</d:depth>
      </d:scope>
    </d:from>
    <d:where>
      <d:like>
        <d:prop><d:displayname/></d:prop>
        <d:literal>%report%</d:literal>
      </d:like>
    </d:where>
    <d:orderby>
      <d:order>
        <d:prop><d:displayname/></d:prop>
        <d:ascending/>
      </d:order>
    </d:orderby>
  </d:basicsearch>
</d:searchrequest>"#;
const NEXTCLOUD_DAV_BASE: &str = "/remote.php/dav/files/admin";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nextcloud_smoke_covers_status_and_dav_alias() -> Result<(), String> {
    let server = TestServer::start_webdav().await?;
    let admin_password = server
        .resolve_admin_password(INITIAL_ADMIN_PASSWORD)
        .await?;
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("failed to build Nextcloud client: {e}"))?;

    let status_response = client
        .get(format!("{}/status.php", server.base_url()))
        .send()
        .await
        .map_err(|e| format!("failed to GET /status.php: {e}"))?;
    if status_response.status() != StatusCode::OK {
        return Err(format!(
            "expected /status.php to return 200, got {}",
            status_response.status()
        ));
    }
    let status_json: Value = status_response
        .json()
        .await
        .map_err(|e| format!("failed to parse /status.php JSON: {e}"))?;
    if status_json["installed"].as_bool() != Some(true)
        || status_json["productname"].as_str() != Some("FileUni")
    {
        return Err(format!("unexpected /status.php payload: {status_json}"));
    }

    let suite_dir_url = nc_dav_url(&server, "/disk/nextcloud-suite/");
    let file_url = nc_dav_url(&server, "/disk/nextcloud-suite/hello.txt");
    let file_body = b"hello from nextcloud smoke test".to_vec();

    let options_response = send_nextcloud_dav_request(
        &client,
        &admin_password,
        Method::OPTIONS,
        nc_dav_url(&server, "/"),
        None,
        &[],
    )
    .await
    .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if !matches!(
        options_response.status(),
        StatusCode::OK | StatusCode::NO_CONTENT
    ) {
        return Err(format!(
            "expected Nextcloud DAV OPTIONS to return 200 or 204, got {}",
            options_response.status()
        ));
    }

    let mkcol_response = send_nextcloud_dav_request(
        &client,
        &admin_password,
        dav_method("MKCOL")?,
        suite_dir_url.clone(),
        None,
        &[],
    )
    .await
    .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if mkcol_response.status() != StatusCode::CREATED {
        return Err(format!(
            "expected Nextcloud DAV MKCOL to return 201, got {}",
            mkcol_response.status()
        ));
    }

    let put_response = send_nextcloud_dav_request(
        &client,
        &admin_password,
        Method::PUT,
        file_url.clone(),
        Some(file_body.clone()),
        &[],
    )
    .await
    .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if !matches!(
        put_response.status(),
        StatusCode::CREATED | StatusCode::NO_CONTENT
    ) {
        return Err(format!(
            "expected Nextcloud DAV PUT to return 201 or 204, got {}",
            put_response.status()
        ));
    }

    let propfind_response = propfind_depth_one(&client, &admin_password, &suite_dir_url)
        .await
        .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if propfind_response.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected Nextcloud DAV PROPFIND to return 207, got {}",
            propfind_response.status()
        ));
    }
    let propfind_body = read_text_response(propfind_response).await?;
    if !propfind_body.contains("hello.txt")
        || !propfind_body.contains("/remote.php/dav/files/admin/disk/nextcloud-suite/")
    {
        return Err(format!(
            "unexpected Nextcloud DAV PROPFIND body: {propfind_body}"
        ));
    }
    for marker in ["<oc:fileid", "<oc:id", "<oc:favorite", "<nc:has-preview"] {
        if !propfind_body.contains(marker) {
            return Err(format!(
                "Nextcloud DAV PROPFIND missing extension property {marker}: {propfind_body}"
            ));
        }
    }

    let get_response = send_nextcloud_dav_request(
        &client,
        &admin_password,
        Method::GET,
        file_url.clone(),
        None,
        &[],
    )
    .await
    .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if get_response.status() != StatusCode::OK {
        return Err(format!(
            "expected Nextcloud DAV GET to return 200, got {}",
            get_response.status()
        ));
    }
    let downloaded = get_response
        .bytes()
        .await
        .map_err(|e| format!("failed to read Nextcloud DAV GET body: {e}"))?
        .to_vec();
    if downloaded != file_body {
        return Err(format!(
            "Nextcloud DAV downloaded bytes mismatch: expected {:?}, got {:?}",
            file_body, downloaded
        ));
    }

    let delete_file_response = send_nextcloud_dav_request(
        &client,
        &admin_password,
        Method::DELETE,
        file_url,
        None,
        &[],
    )
    .await
    .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if !matches!(
        delete_file_response.status(),
        StatusCode::NO_CONTENT | StatusCode::OK
    ) {
        return Err(format!(
            "expected Nextcloud DAV DELETE file to return 204 or 200, got {}",
            delete_file_response.status()
        ));
    }

    let delete_dir_response = send_nextcloud_dav_request(
        &client,
        &admin_password,
        Method::DELETE,
        suite_dir_url,
        None,
        &[],
    )
    .await
    .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if !matches!(
        delete_dir_response.status(),
        StatusCode::NO_CONTENT | StatusCode::OK
    ) {
        return Err(format!(
            "expected Nextcloud DAV DELETE directory to return 204 or 200, got {}",
            delete_dir_response.status()
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nextcloud_move_rename_returns_success_and_is_immediately_visible() -> Result<(), String> {
    let server = TestServer::start_webdav().await?;
    let admin_password = server
        .resolve_admin_password(INITIAL_ADMIN_PASSWORD)
        .await?;
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("failed to build Nextcloud MOVE client: {e}"))?;

    let suite_dir_url = nc_dav_url(&server, "/disk/nextcloud-move-suite/");
    let source_url = nc_dav_url(&server, "/disk/nextcloud-move-suite/source.txt");
    let target_url = nc_dav_url(&server, "/disk/nextcloud-move-suite/renamed.txt");
    let file_body = b"nextcloud rename payload".to_vec();

    let mkcol_response = send_nextcloud_dav_request(
        &client,
        &admin_password,
        dav_method("MKCOL")?,
        suite_dir_url.clone(),
        None,
        &[],
    )
    .await
    .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if mkcol_response.status() != StatusCode::CREATED {
        return Err(format!(
            "expected Nextcloud MOVE suite MKCOL to return 201, got {}",
            mkcol_response.status()
        ));
    }

    let put_response = send_nextcloud_dav_request(
        &client,
        &admin_password,
        Method::PUT,
        source_url.clone(),
        Some(file_body.clone()),
        &[],
    )
    .await
    .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if !matches!(
        put_response.status(),
        StatusCode::CREATED | StatusCode::NO_CONTENT
    ) {
        return Err(format!(
            "expected Nextcloud MOVE suite PUT to return 201 or 204, got {}",
            put_response.status()
        ));
    }

    let move_response = send_nextcloud_dav_request(
        &client,
        &admin_password,
        dav_method("MOVE")?,
        source_url.clone(),
        None,
        &[("Destination", target_url.as_str())],
    )
    .await
    .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if !matches!(
        move_response.status(),
        StatusCode::CREATED | StatusCode::NO_CONTENT
    ) {
        return Err(format!(
            "expected Nextcloud MOVE to return 201 or 204, got {}\nserver logs:\n{}",
            move_response.status(),
            server.server_logs()
        ));
    }

    let duplicate_move_response = send_nextcloud_dav_request(
        &client,
        &admin_password,
        dav_method("MOVE")?,
        source_url.clone(),
        None,
        &[("Destination", target_url.as_str())],
    )
    .await
    .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if duplicate_move_response.status() != StatusCode::NOT_FOUND {
        return Err(format!(
            "expected duplicate Nextcloud MOVE to return 404 after source disappeared, got {}\nserver logs:\n{}",
            duplicate_move_response.status(),
            server.server_logs()
        ));
    }

    let old_get_response = send_nextcloud_dav_request(
        &client,
        &admin_password,
        Method::GET,
        source_url.clone(),
        None,
        &[],
    )
    .await
    .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if old_get_response.status() != StatusCode::NOT_FOUND {
        return Err(format!(
            "expected old Nextcloud path GET to return 404 after MOVE, got {}",
            old_get_response.status()
        ));
    }

    let old_head_response = send_nextcloud_dav_request(
        &client,
        &admin_password,
        Method::HEAD,
        source_url.clone(),
        None,
        &[],
    )
    .await
    .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if old_head_response.status().is_server_error() {
        return Err(format!(
            "expected old Nextcloud path HEAD to avoid 5xx after MOVE, got {}",
            old_head_response.status()
        ));
    }

    let old_propfind_response =
        propfind_depth_one_without_body(&client, &admin_password, &source_url)
            .await
            .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if old_propfind_response.status() != StatusCode::NOT_FOUND {
        return Err(format!(
            "expected old Nextcloud path PROPFIND to return 404 after MOVE, got {}",
            old_propfind_response.status()
        ));
    }

    let parent_propfind_empty_response =
        propfind_depth_one_without_body(&client, &admin_password, &suite_dir_url)
            .await
            .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if parent_propfind_empty_response.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected Nextcloud empty-body parent PROPFIND after MOVE to return 207, got {}",
            parent_propfind_empty_response.status()
        ));
    }
    let parent_propfind_empty_body = read_text_response(parent_propfind_empty_response).await?;

    let parent_propfind_response = propfind_depth_one(&client, &admin_password, &suite_dir_url)
        .await
        .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if parent_propfind_response.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected Nextcloud parent PROPFIND after MOVE to return 207, got {}",
            parent_propfind_response.status()
        ));
    }
    let parent_propfind_body = read_text_response(parent_propfind_response).await?;
    if parent_propfind_body.contains("source.txt") || !parent_propfind_body.contains("renamed.txt")
    {
        return Err(format!(
            "Nextcloud body PROPFIND did not refresh after MOVE: {parent_propfind_body}"
        ));
    }
    if !parent_propfind_body.contains("/remote.php/dav/files/admin/disk/nextcloud-move-suite/") {
        return Err(format!(
            "Nextcloud body PROPFIND missing alias href after MOVE: {parent_propfind_body}"
        ));
    }
    if parent_propfind_empty_body.contains("source.txt") {
        return Err(format!(
            "Nextcloud empty-body PROPFIND still shows old name after MOVE: {parent_propfind_empty_body}"
        ));
    }

    let new_get_response =
        send_nextcloud_dav_request(&client, &admin_password, Method::GET, target_url, None, &[])
            .await
            .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if new_get_response.status() != StatusCode::OK {
        return Err(format!(
            "expected renamed Nextcloud path GET to return 200, got {}",
            new_get_response.status()
        ));
    }
    let downloaded = new_get_response
        .bytes()
        .await
        .map_err(|e| format!("failed to read renamed Nextcloud body: {e}"))?
        .to_vec();
    if downloaded != file_body {
        return Err(format!(
            "renamed Nextcloud file content mismatch: expected {:?}, got {:?}",
            file_body, downloaded
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nextcloud_smoke_searches_via_dav_search_case_insensitively() -> Result<(), String> {
    let server = TestServer::start_with_options(
        common::TestServerOptions::web_api_and_webdav().with_enable_file_compress(true),
    )
    .await?;
    let admin_password = server
        .resolve_admin_password(INITIAL_ADMIN_PASSWORD)
        .await?;
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("failed to build Nextcloud client: {e}"))?;

    let suite_dir_url = nc_dav_url(&server, "/disk/nextcloud-search-suite/");
    let alpha_url = nc_dav_url(&server, "/disk/nextcloud-search-suite/Alpha-Report.txt");
    let beta_url = nc_dav_url(&server, "/disk/nextcloud-search-suite/beta-report.txt");
    let other_url = nc_dav_url(&server, "/disk/nextcloud-search-suite/notes.txt");

    let mkcol_response = send_nextcloud_dav_request(
        &client,
        &admin_password,
        dav_method("MKCOL")?,
        suite_dir_url.clone(),
        None,
        &[],
    )
    .await
    .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if mkcol_response.status() != StatusCode::CREATED {
        return Err(format!(
            "expected Nextcloud DAV MKCOL to return 201, got {}",
            mkcol_response.status()
        ));
    }

    for (url, body) in [
        (alpha_url.clone(), b"alpha report payload".to_vec()),
        (beta_url.clone(), b"beta report payload".to_vec()),
        (other_url.clone(), b"notes payload".to_vec()),
    ] {
        let response =
            send_nextcloud_dav_request(&client, &admin_password, Method::PUT, url, Some(body), &[])
                .await
                .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
        if !matches!(
            response.status(),
            StatusCode::CREATED | StatusCode::NO_CONTENT
        ) {
            return Err(format!(
                "expected Nextcloud DAV PUT to return 201 or 204, got {}",
                response.status()
            ));
        }
    }

    let propfind_response = propfind_depth_one(&client, &admin_password, &suite_dir_url)
        .await
        .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if propfind_response.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected Nextcloud DAV PROPFIND before SEARCH to return 207, got {}",
            propfind_response.status()
        ));
    }
    let propfind_body = read_text_response(propfind_response).await?;
    if !propfind_body.contains("Alpha-Report.txt") || !propfind_body.contains("beta-report.txt") {
        return Err(format!(
            "expected PROPFIND body to show uploaded search fixtures, got: {propfind_body}"
        ));
    }

    let search_response = send_nextcloud_dav_request(
        &client,
        &admin_password,
        dav_method("SEARCH")?,
        format!("{}/remote.php/dav", server.base_url()),
        Some(SEARCH_BY_DISPLAYNAME_BODY.as_bytes().to_vec()),
        &[(
            header::CONTENT_TYPE.as_str(),
            "application/xml; charset=utf-8",
        )],
    )
    .await
    .map_err(|e| format!("{e}\nserver logs:\n{}", server.server_logs()))?;
    if search_response.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected Nextcloud DAV SEARCH to return 207, got {}",
            search_response.status()
        ));
    }
    let search_body = read_text_response(search_response).await?;
    if !search_body.contains("Alpha-Report.txt") || !search_body.contains("beta-report.txt") {
        return Err(format!(
            "expected DAV SEARCH body to contain both case-insensitive report matches, got: {search_body}"
        ));
    }
    if search_body.contains("notes.txt") {
        return Err(format!(
            "expected DAV SEARCH body to exclude non-matching entries, got: {search_body}"
        ));
    }
    let alpha_pos = search_body
        .find("Alpha-Report.txt")
        .ok_or_else(|| format!("missing Alpha-Report.txt in search body: {search_body}"))?;
    let beta_pos = search_body
        .find("beta-report.txt")
        .ok_or_else(|| format!("missing beta-report.txt in search body: {search_body}"))?;
    if alpha_pos >= beta_pos {
        return Err(format!(
            "expected DAV SEARCH results to stay displayname-sorted, got: {search_body}"
        ));
    }

    Ok(())
}

fn nc_dav_url(server: &TestServer, suffix: &str) -> String {
    format!("{}{}{}", server.base_url(), NEXTCLOUD_DAV_BASE, suffix)
}

fn dav_method(name: &str) -> Result<Method, String> {
    Method::from_bytes(name.as_bytes()).map_err(|e| format!("invalid DAV method {name}: {e}"))
}

async fn propfind_depth_one(
    client: &Client,
    admin_password: &str,
    url: &str,
) -> Result<Response, String> {
    send_nextcloud_dav_request(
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
    send_nextcloud_dav_request(
        client,
        admin_password,
        dav_method("PROPFIND")?,
        url.to_string(),
        None,
        &[("Depth", "1")],
    )
    .await
}

async fn send_nextcloud_dav_request(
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
        .map_err(|e| format!("Nextcloud DAV request failed: {e}"))
}

async fn read_text_response(response: Response) -> Result<String, String> {
    response
        .text()
        .await
        .map_err(|e| format!("failed to read Nextcloud response text: {e}"))
}
