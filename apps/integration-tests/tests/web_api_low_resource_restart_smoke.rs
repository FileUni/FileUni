mod common;

use common::{ADMIN_USERNAME, INITIAL_ADMIN_PASSWORD, TestServer, TestServerOptions};
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn web_api_low_resource_restart_smoke_recovers_after_restart() -> Result<(), String> {
    let mut server =
        TestServer::start_with_options(TestServerOptions::web_api().with_low_resource_mode())
            .await?;

    let result: Result<(), String> = async {
        let initial_client = server.login(INITIAL_ADMIN_PASSWORD).await?;
        verify_basic_low_resource_web_api_flow(
            &initial_client,
            "/disk/low-resource-restart/pre-restart",
        )
        .await?;

        server.restart_with_runtime_snapshot().await?;

        let recovered_client = server.login(INITIAL_ADMIN_PASSWORD).await?;
        verify_basic_low_resource_web_api_flow(
            &recovered_client,
            "/disk/low-resource-restart/post-restart",
        )
        .await?;

        Ok(())
    }
    .await;

    result.map_err(|error| format!("{error}\nserver logs:\n{}", server.server_logs()))
}

async fn verify_basic_low_resource_web_api_flow(
    client: &common::AuthenticatedClient,
    suite_dir: &str,
) -> Result<(), String> {
    let me = client.get_json("/api/v1/users/auth/me").await?;
    assert_eq!(me["username"].as_str(), Some(ADMIN_USERNAME));

    let file_path = format!("{suite_dir}/hello.txt");

    client
        .post_json("/api/v1/file/create-dir", json!({ "path": suite_dir }))
        .await?;

    client
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": file_path,
                "content": "hello from low resource web api restart smoke",
                "is_base64": false,
            }),
        )
        .await?;

    client
        .post_json(
            "/api/v1/file/delete-permanent",
            json!({ "path": file_path }),
        )
        .await?;

    client
        .post_json(
            "/api/v1/file/delete-permanent",
            json!({ "path": suite_dir }),
        )
        .await?;

    Ok(())
}
