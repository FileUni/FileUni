mod common;

use aws_config::BehaviorVersion;
use aws_sdk_s3::{Client as S3Client, config::Credentials, primitives::ByteStream};
use common::{S3_BUCKET_NAME, TestServer};
use serde_json::{Value, json};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn s3_smoke_covers_bucket_and_object_lifecycle() -> Result<(), String> {
    let server = TestServer::start_s3().await?;
    let s3_port = server
        .s3_port()
        .ok_or_else(|| "missing S3 port in test server".to_string())?;

    let authed = server.login(common::INITIAL_ADMIN_PASSWORD).await?;
    let keys = authed
        .post_json("/api/v1/file/s3-keys/regenerate", json!({}))
        .await?;
    let access_key = keys
        .get("access_key")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing access_key in regenerate response: {keys}"))?
        .to_string();
    let secret_key = keys
        .get("secret_key")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing secret_key in regenerate response: {keys}"))?
        .to_string();

    let s3 = build_s3_client(s3_port, &access_key, &secret_key).await;
    let source_key = "disk/s3-suite/hello.txt";
    let copied_key = "disk/s3-suite/copied.txt";
    let payload = b"hello from s3 smoke test".to_vec();

    let buckets = s3
        .list_buckets()
        .send()
        .await
        .map_err(|e| format!("S3 list_buckets failed: {e}"))?;
    let has_bucket = buckets
        .buckets()
        .iter()
        .any(|bucket| bucket.name().is_some_and(|name| name == S3_BUCKET_NAME));
    if !has_bucket {
        return Err(format!(
            "expected S3 bucket '{S3_BUCKET_NAME}' in list_buckets response: {:?}",
            buckets
                .buckets()
                .iter()
                .map(|bucket| bucket.name().unwrap_or_default().to_string())
                .collect::<Vec<_>>()
        ));
    }

    s3.put_object()
        .bucket(S3_BUCKET_NAME)
        .key(source_key)
        .body(ByteStream::from(payload.clone()))
        .send()
        .await
        .map_err(|e| format!("S3 put_object failed: {e}"))?;

    let got_source = s3
        .get_object()
        .bucket(S3_BUCKET_NAME)
        .key(source_key)
        .send()
        .await
        .map_err(|e| format!("S3 get_object failed: {e}"))?;
    let got_source_bytes = got_source
        .body
        .collect()
        .await
        .map_err(|e| format!("failed to collect S3 get_object body: {e}"))?
        .into_bytes()
        .to_vec();
    if got_source_bytes != payload {
        return Err(format!(
            "S3 get_object bytes mismatch: expected {:?}, got {:?}",
            payload, got_source_bytes
        ));
    }

    s3.copy_object()
        .bucket(S3_BUCKET_NAME)
        .key(copied_key)
        .copy_source(format!("{S3_BUCKET_NAME}/{source_key}"))
        .send()
        .await
        .map_err(|e| format!("S3 copy_object failed: {e}"))?;

    let got_copied = s3
        .get_object()
        .bucket(S3_BUCKET_NAME)
        .key(copied_key)
        .send()
        .await
        .map_err(|e| format!("S3 get copied object failed: {e}"))?;
    let got_copied_bytes = got_copied
        .body
        .collect()
        .await
        .map_err(|e| format!("failed to collect copied object body: {e}"))?
        .into_bytes()
        .to_vec();
    if got_copied_bytes != payload {
        return Err(format!(
            "S3 copied object bytes mismatch: expected {:?}, got {:?}",
            payload, got_copied_bytes
        ));
    }

    s3.delete_object()
        .bucket(S3_BUCKET_NAME)
        .key(copied_key)
        .send()
        .await
        .map_err(|e| format!("S3 delete copied object failed: {e}"))?;
    if s3
        .get_object()
        .bucket(S3_BUCKET_NAME)
        .key(copied_key)
        .send()
        .await
        .is_ok()
    {
        return Err("copied S3 object still exists after delete".to_string());
    }

    s3.delete_object()
        .bucket(S3_BUCKET_NAME)
        .key(source_key)
        .send()
        .await
        .map_err(|e| format!("S3 delete source object failed: {e}"))?;
    if s3
        .get_object()
        .bucket(S3_BUCKET_NAME)
        .key(source_key)
        .send()
        .await
        .is_ok()
    {
        return Err("source S3 object still exists after delete".to_string());
    }

    Ok(())
}

async fn build_s3_client(port: u16, access_key: &str, secret_key: &str) -> S3Client {
    let shared_config = aws_config::defaults(BehaviorVersion::latest())
        .region(aws_sdk_s3::config::Region::new("us-east-1"))
        .credentials_provider(Credentials::new(
            access_key,
            secret_key,
            None,
            None,
            "fileuni-integration-test",
        ))
        .load()
        .await;

    let s3_config = aws_sdk_s3::config::Builder::from(&shared_config)
        .endpoint_url(format!("http://127.0.0.1:{port}"))
        .force_path_style(true)
        .build();

    S3Client::from_conf(s3_config)
}
