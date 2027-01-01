mod common;

use std::time::Duration;

use common::{
    ADMIN_USERNAME, INITIAL_ADMIN_PASSWORD, TestServer, TestServerOptions, WEBDAV_MOUNT_PATH,
};
use reqwest::{Client, Method, Response, StatusCode, header};

const PROPFIND_ALLPROP_BODY: &str =
    r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:allprop/></d:propfind>"#;

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn webdav_low_resource_smoke_keeps_basic_crud_available() -> Result<(), String> {
    let server =
        TestServer::start_with_options(TestServerOptions::webdav().with_low_resource_mode())
            .await?;
    let admin_password = server
        .resolve_admin_password(INITIAL_ADMIN_PASSWORD)
        .await?;
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("failed to build low-resource WebDAV client: {e}"))?;

    let root_url = dav_url(&server, "/");
    let suite_dir_url = dav_url(&server, "/disk/low-resource-webdav/");
    let file_url = dav_url(&server, "/disk/low-resource-webdav/hello.txt");
    let file_body = b"hello from low resource webdav smoke".to_vec();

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
            "expected low-resource WebDAV OPTIONS to return 204, got {}",
            options_response.status()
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
            "expected low-resource WebDAV MKCOL to return 201, got {}",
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
            "expected low-resource WebDAV PUT to return 201 or 204, got {}",
            put_response.status()
        ));
    }

    let propfind_response = propfind_depth_one(&client, &admin_password, &suite_dir_url).await?;
    if propfind_response.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected low-resource WebDAV PROPFIND to return 207, got {}",
            propfind_response.status()
        ));
    }
    let propfind_body = read_text_response(propfind_response).await?;
    if !propfind_body.contains("hello.txt") {
        return Err(format!(
            "low-resource WebDAV PROPFIND missing hello.txt: {propfind_body}"
        ));
    }
    assert_plain_webdav_multistatus(&propfind_body, "low-resource collection PROPFIND")?;
    let root_propfind = propfind_depth_one(&client, &admin_password, &root_url).await?;
    let root_propfind_body = read_text_response(root_propfind).await?;
    if !root_propfind_body.contains(&format!("{}/", WEBDAV_MOUNT_PATH)) {
        return Err(format!(
            "low-resource root PROPFIND missing prefixed collection href: {root_propfind_body}"
        ));
    }
    if !root_propfind_body.contains(&format!("{}/low-resource-webdav/", WEBDAV_MOUNT_PATH)) {
        return Err(format!(
            "low-resource root PROPFIND missing prefixed child href: {root_propfind_body}"
        ));
    }
    assert_plain_webdav_multistatus(&root_propfind_body, "low-resource root PROPFIND")?;

    let root_propfind_empty =
        propfind_depth_one_without_body(&client, &admin_password, &root_url).await?;
    if root_propfind_empty.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected low-resource empty-body root PROPFIND to return 207, got {}",
            root_propfind_empty.status()
        ));
    }
    let root_propfind_empty_body = read_text_response(root_propfind_empty).await?;
    if !root_propfind_empty_body.contains(&format!("{}/", WEBDAV_MOUNT_PATH)) {
        return Err(format!(
            "low-resource empty-body root PROPFIND missing prefixed collection href: {root_propfind_empty_body}"
        ));
    }
    if !root_propfind_empty_body.contains(&format!("{}/low-resource-webdav/", WEBDAV_MOUNT_PATH)) {
        return Err(format!(
            "low-resource empty-body root PROPFIND missing prefixed child href: {root_propfind_empty_body}"
        ));
    }
    assert_plain_webdav_multistatus(
        &root_propfind_empty_body,
        "low-resource empty-body root PROPFIND",
    )?;

    let suite_propfind_empty =
        propfind_depth_one_without_body(&client, &admin_password, &suite_dir_url).await?;
    if suite_propfind_empty.status() != StatusCode::MULTI_STATUS {
        return Err(format!(
            "expected low-resource empty-body collection PROPFIND to return 207, got {}",
            suite_propfind_empty.status()
        ));
    }
    let suite_propfind_empty_body = read_text_response(suite_propfind_empty).await?;
    if !suite_propfind_empty_body.contains("hello.txt") {
        return Err(format!(
            "low-resource empty-body collection PROPFIND missing uploaded file: {suite_propfind_empty_body}"
        ));
    }
    assert_plain_webdav_multistatus(
        &suite_propfind_empty_body,
        "low-resource empty-body collection PROPFIND",
    )?;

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
            "expected low-resource WebDAV GET to return 200, got {}",
            get_response.status()
        ));
    }
    let downloaded = get_response
        .bytes()
        .await
        .map_err(|e| format!("failed to read low-resource WebDAV GET body: {e}"))?
        .to_vec();
    if downloaded != file_body {
        return Err(format!(
            "low-resource WebDAV GET body mismatch: expected {:?}, got {:?}",
            file_body, downloaded
        ));
    }

    let delete_file_response = send_webdav_request(
        &client,
        &admin_password,
        Method::DELETE,
        file_url,
        None,
        &[],
    )
    .await?;
    if !matches!(
        delete_file_response.status(),
        StatusCode::NO_CONTENT | StatusCode::OK
    ) {
        return Err(format!(
            "expected low-resource WebDAV DELETE file to return 204 or 200, got {}",
            delete_file_response.status()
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
            "expected low-resource WebDAV DELETE directory to return 204 or 200, got {}",
            delete_dir_response.status()
        ));
    }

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
        .map_err(|e| format!("low-resource WebDAV request failed: {e}"))
}

async fn read_text_response(response: Response) -> Result<String, String> {
    response
        .text()
        .await
        .map_err(|e| format!("failed to read low-resource WebDAV response text: {e}"))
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
    Ok(())
}
