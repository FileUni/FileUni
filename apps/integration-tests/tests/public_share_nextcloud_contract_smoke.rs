mod common;

use std::time::Duration;

use common::{ADMIN_USERNAME, INITIAL_ADMIN_PASSWORD, TestServer, expect_success_data};
use reqwest::{Client, Method, Response, StatusCode, header};
use serde_json::{Value, json};

const PROPFIND_ALLPROP_BODY: &str =
    r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:allprop/></d:propfind>"#;
const NEXTCLOUD_DAV_BASE: &str = "/remote.php/dav/files/admin";
const TINY_PNG_1X1: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x04, 0x00, 0x00, 0x00, 0xb5, 0x1c, 0x0c,
    0x02, 0x00, 0x00, 0x00, 0x0b, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0xfc, 0xff, 0x1f, 0x00,
    0x03, 0x03, 0x02, 0x00, 0xef, 0x6f, 0x4f, 0xd7, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44,
    0xae, 0x42, 0x60, 0x82,
];

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn public_share_contract_smoke_covers_frontend_payloads_and_public_dav() -> Result<(), String>
{
    let server = TestServer::start_web_api_and_webdav().await?;
    let authed = server.login(INITIAL_ADMIN_PASSWORD).await?;
    let client = build_contract_client()?;

    let suite_dir = "/disk/public-share-contract";
    let docs_dir = "/disk/public-share-contract/Docs";
    let root_file = "/disk/public-share-contract/readme.txt";
    let docs_file = "/disk/public-share-contract/Docs/manual.md";
    let root_bytes = b"public share root file".to_vec();
    let docs_bytes = b"# public share manual\n".to_vec();

    authed
        .post_json("/api/v1/file/create-dir", json!({ "path": suite_dir }))
        .await?;
    authed
        .post_json("/api/v1/file/create-dir", json!({ "path": docs_dir }))
        .await?;
    authed.upload_raw(root_file, root_bytes).await?;
    authed.upload_raw(docs_file, docs_bytes.clone()).await?;

    let created_share = authed
        .post_json(
            "/api/v1/file/shares/create",
            json!({
                "path": suite_dir,
                "password": "PublicShare123",
                "enable_direct": true,
            }),
        )
        .await?;
    let share_id = created_share
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("share create response missing id: {created_share}"))?
        .to_string();

    let missing_password_response = client
        .get(format!(
            "{}/api/v1/file/public/share/{}",
            server.base_url(),
            share_id
        ))
        .send()
        .await
        .map_err(|e| format!("failed to GET password-protected public share: {e}"))?;
    if missing_password_response.status().is_success() {
        return Err(format!(
            "expected missing-password public share access to fail, got {}",
            missing_password_response.status()
        ));
    }
    let missing_password_body = missing_password_response
        .text()
        .await
        .map_err(|e| format!("failed to read missing-password public share body: {e}"))?;
    if !missing_password_body.contains("PASSWORD_REQUIRED") {
        return Err(format!(
            "expected missing-password public share body to mention PASSWORD_REQUIRED, got: {missing_password_body}"
        ));
    }

    let share_info = expect_success_data(
        client
            .get(format!(
                "{}/api/v1/file/public/share/{}",
                server.base_url(),
                share_id
            ))
            .query(&[("password", "PublicShare123")])
            .send()
            .await
            .map_err(|e| format!("failed to GET public share info: {e}"))?,
    )
    .await?;
    assert_string_field(&share_info, "file_name")?;
    assert_string_field(&share_info, "created_at")?;
    assert_bool_field(&share_info, "is_dir", true)?;
    assert_bool_field(&share_info, "is_public", false)?;
    assert_number_field_exists(&share_info, "view_count")?;
    if share_info["file_name"].as_str() != Some("public-share-contract") {
        return Err(format!(
            "unexpected public share file_name payload: {share_info}"
        ));
    }

    let root_listing = expect_success_data(
        client
            .get(format!(
                "{}/api/v1/file/public/share/{}/list",
                server.base_url(),
                share_id
            ))
            .query(&[("password", "PublicShare123"), ("path", "/")])
            .send()
            .await
            .map_err(|e| format!("failed to list public share root: {e}"))?,
    )
    .await?;
    let root_items = root_listing
        .as_array()
        .ok_or_else(|| format!("expected public share root listing array, got: {root_listing}"))?;
    let readme = find_item_by_name(root_items, "readme.txt")?;
    let docs = find_item_by_name(root_items, "Docs")?;
    assert_public_share_entry(readme, false, "/readme.txt")?;
    assert_public_share_entry(docs, true, "/Docs")?;

    let docs_listing = expect_success_data(
        client
            .get(format!(
                "{}/api/v1/file/public/share/{}/list",
                server.base_url(),
                share_id
            ))
            .query(&[("password", "PublicShare123"), ("path", "/Docs")])
            .send()
            .await
            .map_err(|e| format!("failed to list public share /Docs: {e}"))?,
    )
    .await?;
    let docs_items = docs_listing
        .as_array()
        .ok_or_else(|| format!("expected public share docs listing array, got: {docs_listing}"))?;
    let manual = find_item_by_name(docs_items, "manual.md")?;
    assert_public_share_entry(manual, false, "/Docs/manual.md")?;

    let redirect_response = client
        .get(format!("{}/index.php/s/{}", server.base_url(), share_id))
        .send()
        .await
        .map_err(|e| format!("failed to GET public share redirect: {e}"))?;
    if redirect_response.status() != StatusCode::TEMPORARY_REDIRECT {
        return Err(format!(
            "expected /index.php/s/{{token}} to return 307, got {}",
            redirect_response.status()
        ));
    }
    let expected_redirect = format!("/#mod=file-manager&page=share&token={share_id}");
    let redirect_location = redirect_response
        .headers()
        .get(header::LOCATION)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| "public share redirect missing Location header".to_string())?;
    if redirect_location != expected_redirect {
        return Err(format!(
            "expected public share redirect to '{}', got '{}'",
            expected_redirect, redirect_location
        ));
    }

    let public_dav_root = public_dav_url(&server, &share_id, "");

    let unauthenticated_propfind = send_public_share_dav_request(
        &client,
        dav_method("PROPFIND")?,
        public_dav_root.clone(),
        Some(PROPFIND_ALLPROP_BODY.as_bytes().to_vec()),
        None,
        &[
            ("Depth", "1"),
            (
                header::CONTENT_TYPE.as_str(),
                "application/xml; charset=utf-8",
            ),
        ],
    )
    .await?;
    if unauthenticated_propfind.status() != StatusCode::UNAUTHORIZED {
        return Err(format!(
            "expected password-protected public DAV PROPFIND to return 401, got {}",
            unauthenticated_propfind.status()
        ));
    }

    let authenticated_propfind = send_public_share_dav_request(
        &client,
        dav_method("PROPFIND")?,
        public_dav_root,
        Some(PROPFIND_ALLPROP_BODY.as_bytes().to_vec()),
        Some("PublicShare123"),
        &[
            ("Depth", "1"),
            (
                header::CONTENT_TYPE.as_str(),
                "application/xml; charset=utf-8",
            ),
        ],
    )
    .await?;
    if authenticated_propfind.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected public DAV PROPFIND to return 207, got {}",
            authenticated_propfind.status()
        ));
    }
    let authenticated_propfind_body = read_text_response(authenticated_propfind).await?;
    if !authenticated_propfind_body.contains("/public.php/dav/files/")
        || !authenticated_propfind_body.contains("readme.txt")
        || !authenticated_propfind_body.contains("/public.php/dav/files/")
    {
        return Err(format!(
            "unexpected public DAV PROPFIND body: {authenticated_propfind_body}"
        ));
    }

    let docs_propfind = send_public_share_dav_request(
        &client,
        dav_method("PROPFIND")?,
        public_dav_url(&server, &share_id, "/Docs"),
        Some(PROPFIND_ALLPROP_BODY.as_bytes().to_vec()),
        Some("PublicShare123"),
        &[
            ("Depth", "1"),
            (
                header::CONTENT_TYPE.as_str(),
                "application/xml; charset=utf-8",
            ),
        ],
    )
    .await?;
    if docs_propfind.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected public DAV /Docs PROPFIND to return 207, got {}",
            docs_propfind.status()
        ));
    }
    let docs_propfind_body = read_text_response(docs_propfind).await?;
    if !docs_propfind_body.contains("manual.md") {
        return Err(format!(
            "expected public DAV /Docs PROPFIND to contain manual.md, got: {docs_propfind_body}"
        ));
    }

    let public_get = send_public_share_dav_request(
        &client,
        Method::GET,
        public_dav_url(&server, &share_id, "/Docs/manual.md"),
        None,
        Some("PublicShare123"),
        &[],
    )
    .await?;
    if public_get.status() != StatusCode::OK {
        return Err(format!(
            "expected public DAV GET to return 200, got {}",
            public_get.status()
        ));
    }
    let downloaded = public_get
        .bytes()
        .await
        .map_err(|e| format!("failed to read public DAV GET body: {e}"))?
        .to_vec();
    if downloaded != docs_bytes {
        return Err(format!(
            "public DAV GET bytes mismatch: expected {:?}, got {:?}",
            docs_bytes, downloaded
        ));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nextcloud_contract_smoke_covers_capabilities_preview_and_204() -> Result<(), String> {
    let server = TestServer::start_web_api_and_webdav().await?;
    let authed = server.login(INITIAL_ADMIN_PASSWORD).await?;
    let admin_password = authed.password().to_string();
    let client = build_contract_client()?;

    let preview_dir = "/disk/nextcloud-contract";
    let preview_path = "/disk/nextcloud-contract/preview.png";

    authed
        .post_json("/api/v1/file/create-dir", json!({ "path": preview_dir }))
        .await?;
    authed
        .upload_raw(preview_path, TINY_PNG_1X1.to_vec())
        .await?;

    let capabilities_response = client
        .get(format!(
            "{}/ocs/v2.php/cloud/capabilities",
            server.base_url()
        ))
        .header("OCS-APIRequest", "true")
        .query(&[("format", "json")])
        .send()
        .await
        .map_err(|e| format!("failed to GET Nextcloud capabilities: {e}"))?;
    if capabilities_response.status() != StatusCode::OK {
        return Err(format!(
            "expected Nextcloud capabilities to return 200, got {}",
            capabilities_response.status()
        ));
    }
    let capabilities_json: Value = capabilities_response
        .json()
        .await
        .map_err(|e| format!("failed to parse Nextcloud capabilities JSON: {e}"))?;
    let ocs = capabilities_json
        .get("ocs")
        .ok_or_else(|| format!("capabilities payload missing ocs wrapper: {capabilities_json}"))?;
    let meta = ocs
        .get("meta")
        .ok_or_else(|| format!("capabilities payload missing meta object: {capabilities_json}"))?;
    let data = ocs
        .get("data")
        .ok_or_else(|| format!("capabilities payload missing data object: {capabilities_json}"))?;
    if meta["status"].as_str() != Some("ok") || meta["statuscode"].as_i64() != Some(100) {
        return Err(format!(
            "unexpected Nextcloud capabilities meta payload: {capabilities_json}"
        ));
    }
    if data["capabilities"]["core"]["status"]["productname"].as_str() != Some("FileUni") {
        return Err(format!(
            "expected Nextcloud capabilities productname=FileUni, got: {capabilities_json}"
        ));
    }
    if data["capabilities"]["files"]["bigfilechunking"].as_bool() != Some(true) {
        return Err(format!(
            "expected bigfilechunking=true in Nextcloud capabilities, got: {capabilities_json}"
        ));
    }
    if data["capabilities"]["files"]["directEditing"]["supportsFileId"].as_bool() != Some(false) {
        return Err(format!(
            "expected directEditing.supportsFileId=false, got: {capabilities_json}"
        ));
    }
    if data["capabilities"]["files_sharing"]["public"]["upload"].as_bool() != Some(true) {
        return Err(format!(
            "expected files_sharing.public.upload=true, got: {capabilities_json}"
        ));
    }

    let no_content = client
        .get(format!("{}/index.php/204", server.base_url()))
        .send()
        .await
        .map_err(|e| format!("failed to GET /index.php/204: {e}"))?;
    if no_content.status() != StatusCode::NO_CONTENT {
        return Err(format!(
            "expected /index.php/204 to return 204, got {}",
            no_content.status()
        ));
    }
    let no_content_body = no_content
        .bytes()
        .await
        .map_err(|e| format!("failed to read /index.php/204 body: {e}"))?;
    if !no_content_body.is_empty() {
        return Err(format!(
            "expected /index.php/204 to have empty body, got {} bytes",
            no_content_body.len()
        ));
    }

    let preview_propfind = send_nextcloud_dav_request(
        &client,
        &admin_password,
        dav_method("PROPFIND")?,
        nc_dav_url(&server, "/disk/nextcloud-contract/preview.png"),
        Some(PROPFIND_ALLPROP_BODY.as_bytes().to_vec()),
        &[
            ("Depth", "0"),
            (
                header::CONTENT_TYPE.as_str(),
                "application/xml; charset=utf-8",
            ),
        ],
    )
    .await?;
    if preview_propfind.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected preview file PROPFIND to return 207, got {}",
            preview_propfind.status()
        ));
    }
    let preview_propfind_body = read_text_response(preview_propfind).await?;
    let file_id = extract_xml_tag(&preview_propfind_body, "oc:fileid").ok_or_else(|| {
        format!("failed to extract oc:fileid from preview PROPFIND: {preview_propfind_body}")
    })?;

    let preview_response = client
        .get(format!("{}/index.php/core/preview", server.base_url()))
        .basic_auth(ADMIN_USERNAME, Some(admin_password))
        .query(&[
            ("fileId", file_id.as_str()),
            ("x", "64"),
            ("y", "64"),
            ("a", "0"),
            ("mode", "cover"),
        ])
        .send()
        .await
        .map_err(|e| format!("failed to GET Nextcloud preview: {e}"))?;
    if preview_response.status() != StatusCode::OK {
        return Err(format!(
            "expected Nextcloud preview to return 200, got {}",
            preview_response.status()
        ));
    }
    let preview_headers = preview_response.headers().clone();
    let preview_content_type = preview_headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if !preview_content_type.starts_with("image/") {
        return Err(format!(
            "expected Nextcloud preview content-type to start with image/, got '{preview_content_type}'"
        ));
    }
    let cache_control = preview_headers
        .get(header::CACHE_CONTROL)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if !cache_control.contains("private") {
        return Err(format!(
            "expected Nextcloud preview cache-control to contain private, got '{cache_control}'"
        ));
    }
    let preview_bytes = preview_response
        .bytes()
        .await
        .map_err(|e| format!("failed to read Nextcloud preview body: {e}"))?;
    if preview_bytes.is_empty() {
        return Err("expected Nextcloud preview body to be non-empty".to_string());
    }

    Ok(())
}

fn build_contract_client() -> Result<Client, String> {
    Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("failed to build contract client: {e}"))
}

fn find_item_by_name<'a>(items: &'a [Value], name: &str) -> Result<&'a Value, String> {
    items
        .iter()
        .find(|item| item["name"].as_str() == Some(name))
        .ok_or_else(|| {
            format!(
                "expected item '{name}' in payload: {}",
                Value::Array(items.to_vec())
            )
        })
}

fn assert_public_share_entry(
    value: &Value,
    expected_is_dir: bool,
    expected_path: &str,
) -> Result<(), String> {
    assert_string_field(value, "name")?;
    assert_string_field(value, "path")?;
    assert_string_field(value, "modified")?;
    assert_number_field_exists(value, "size")?;
    assert_bool_field(value, "is_dir", expected_is_dir)?;
    if value["path"].as_str() != Some(expected_path) {
        return Err(format!(
            "expected public share entry path '{expected_path}', got: {value}"
        ));
    }
    Ok(())
}

fn public_dav_url(server: &TestServer, token: &str, suffix: &str) -> String {
    format!(
        "{}{}{}{}",
        server.base_url(),
        "/public.php/dav/files/",
        token,
        suffix
    )
}

fn nc_dav_url(server: &TestServer, suffix: &str) -> String {
    format!("{}{}{}", server.base_url(), NEXTCLOUD_DAV_BASE, suffix)
}

fn dav_method(name: &str) -> Result<Method, String> {
    Method::from_bytes(name.as_bytes()).map_err(|e| format!("invalid DAV method {name}: {e}"))
}

async fn send_public_share_dav_request(
    client: &Client,
    method: Method,
    url: String,
    body: Option<Vec<u8>>,
    password: Option<&str>,
    headers: &[(&str, &str)],
) -> Result<Response, String> {
    let mut builder = client.request(method, url);
    if let Some(password) = password {
        builder = builder.basic_auth("anonymous", Some(password));
    }
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    if let Some(body) = body {
        builder = builder.body(body);
    }
    builder
        .send()
        .await
        .map_err(|e| format!("public DAV request failed: {e}"))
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
        .map_err(|e| format!("failed to read response text: {e}"))
}

fn extract_xml_tag(body: &str, tag: &str) -> Option<String> {
    let start_tag = format!("<{tag}");
    let end_tag = format!("</{tag}>");
    let start = body.find(start_tag.as_str())?;
    let content_start = body[start..].find('>')? + start + 1;
    let end = body[content_start..].find(end_tag.as_str())?;
    Some(body[content_start..content_start + end].to_string())
}

fn assert_string_field(value: &Value, field: &str) -> Result<(), String> {
    if value.get(field).and_then(Value::as_str).is_none() {
        return Err(format!("expected string field '{field}', got: {value}"));
    }
    Ok(())
}

fn assert_bool_field(value: &Value, field: &str, expected: bool) -> Result<(), String> {
    if value.get(field).and_then(Value::as_bool) != Some(expected) {
        return Err(format!(
            "expected bool field '{field}' to be {expected}, got: {value}"
        ));
    }
    Ok(())
}

fn assert_number_field_exists(value: &Value, field: &str) -> Result<(), String> {
    if value.get(field).and_then(Value::as_i64).is_none() {
        return Err(format!("expected number field '{field}', got: {value}"));
    }
    Ok(())
}
