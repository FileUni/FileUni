mod common;

use aws_config::BehaviorVersion;
use aws_sdk_s3::{
    Client as S3Client,
    config::Credentials,
    primitives::ByteStream,
    types::{CompletedMultipartUpload, CompletedPart},
};
use common::{S3_BUCKET_NAME, TestServer};
use serde_json::{Value, json};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn s3_multipart_smoke_covers_multipart_upload_and_abort_flow() -> Result<(), String> {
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
    let multipart_key = "disk/s3-suite/multipart-large.bin";
    let abort_key = "disk/s3-suite/abort.txt";
    let part_one = build_marked_part(5 * 1024 * 1024 + 11, b'A', b'a');
    let part_two = build_marked_part(5 * 1024 * 1024 + 17, b'B', b'b');
    let part_three = build_marked_part(1024 * 1024 + 23, b'C', b'c');
    let retried_part_two = build_marked_part(5 * 1024 * 1024 + 17, b'D', b'd');

    let create_output = s3
        .create_multipart_upload()
        .bucket(S3_BUCKET_NAME)
        .key(multipart_key)
        .send()
        .await
        .map_err(|e| format!("S3 create_multipart_upload failed: {e}"))?;
    let upload_id = create_output
        .upload_id()
        .ok_or_else(|| {
            format!("missing upload_id in multipart create response: {create_output:?}")
        })?
        .to_string();

    let multipart_uploads = s3
        .list_multipart_uploads()
        .bucket(S3_BUCKET_NAME)
        .send()
        .await
        .map_err(|e| format!("S3 list_multipart_uploads failed: {e}"))?;
    if !multipart_uploads.uploads().iter().any(|upload| {
        upload.upload_id().is_some_and(|id| id == upload_id)
            && upload.key().is_some_and(|key| key == multipart_key)
    }) {
        return Err(format!(
            "multipart upload not visible in list_multipart_uploads: {:?}",
            multipart_uploads.uploads()
        ));
    }

    s3.upload_part()
        .bucket(S3_BUCKET_NAME)
        .key(multipart_key)
        .upload_id(upload_id.as_str())
        .part_number(3)
        .body(ByteStream::from(part_three.clone()))
        .send()
        .await
        .map_err(|e| format!("S3 upload_part part 3 failed: {e}"))?;
    s3.upload_part()
        .bucket(S3_BUCKET_NAME)
        .key(multipart_key)
        .upload_id(upload_id.as_str())
        .part_number(1)
        .body(ByteStream::from(part_one.clone()))
        .send()
        .await
        .map_err(|e| format!("S3 upload_part part 1 failed: {e}"))?;
    s3.upload_part()
        .bucket(S3_BUCKET_NAME)
        .key(multipart_key)
        .upload_id(upload_id.as_str())
        .part_number(2)
        .body(ByteStream::from(part_two.clone()))
        .send()
        .await
        .map_err(|e| format!("S3 upload_part part 2 failed: {e}"))?;
    s3.upload_part()
        .bucket(S3_BUCKET_NAME)
        .key(multipart_key)
        .upload_id(upload_id.as_str())
        .part_number(2)
        .body(ByteStream::from(retried_part_two.clone()))
        .send()
        .await
        .map_err(|e| format!("S3 upload_part retry for part 2 failed: {e}"))?;

    let listed_parts = s3
        .list_parts()
        .bucket(S3_BUCKET_NAME)
        .key(multipart_key)
        .upload_id(upload_id.as_str())
        .send()
        .await
        .map_err(|e| format!("S3 list_parts failed: {e}"))?;
    if listed_parts.parts().len() != 3 {
        return Err(format!(
            "expected 3 multipart parts before completion, got {:?}",
            listed_parts.parts()
        ));
    }
    let mut completed_parts = listed_parts
        .parts()
        .iter()
        .map(|part| {
            CompletedPart::builder()
                .set_part_number(part.part_number())
                .set_e_tag(part.e_tag().map(ToOwned::to_owned))
                .build()
        })
        .collect::<Vec<_>>();
    completed_parts.sort_by_key(|part| part.part_number().unwrap_or_default());

    let completed_upload = CompletedMultipartUpload::builder()
        .set_parts(Some(completed_parts))
        .build();

    let complete_output = s3
        .complete_multipart_upload()
        .bucket(S3_BUCKET_NAME)
        .key(multipart_key)
        .upload_id(upload_id.as_str())
        .multipart_upload(completed_upload)
        .send()
        .await
        .map_err(|e| format!("S3 complete_multipart_upload failed: {e:?}"))?;
    let final_etag = complete_output
        .e_tag()
        .ok_or_else(|| format!("missing final multipart ETag: {complete_output:?}"))?;
    if !final_etag.ends_with("-3") {
        return Err(format!(
            "expected multipart complete ETag to contain part count suffix, got {final_etag}"
        ));
    }

    let completed_object = s3
        .get_object()
        .bucket(S3_BUCKET_NAME)
        .key(multipart_key)
        .send()
        .await
        .map_err(|e| format!("S3 get_object for completed multipart upload failed: {e}"))?;
    let completed_bytes = completed_object
        .body
        .collect()
        .await
        .map_err(|e| format!("failed to collect completed multipart body: {e}"))?
        .into_bytes()
        .to_vec();
    let expected = [
        part_one.clone(),
        retried_part_two.clone(),
        part_three.clone(),
    ]
    .concat();
    if completed_bytes != expected {
        return Err(format!(
            "completed multipart object bytes mismatch: expected {:?}, got {:?}",
            expected, completed_bytes
        ));
    }

    let post_complete_uploads = s3
        .list_multipart_uploads()
        .bucket(S3_BUCKET_NAME)
        .send()
        .await
        .map_err(|e| format!("S3 list_multipart_uploads after complete failed: {e}"))?;
    if post_complete_uploads
        .uploads()
        .iter()
        .any(|upload| upload.upload_id().is_some_and(|id| id == upload_id))
    {
        return Err(format!(
            "multipart upload still visible after completion: {:?}",
            post_complete_uploads.uploads()
        ));
    }

    let abort_create = s3
        .create_multipart_upload()
        .bucket(S3_BUCKET_NAME)
        .key(abort_key)
        .send()
        .await
        .map_err(|e| format!("S3 create_multipart_upload for abort flow failed: {e}"))?;
    let abort_upload_id = abort_create
        .upload_id()
        .ok_or_else(|| format!("missing abort upload_id in response: {abort_create:?}"))?
        .to_string();

    s3.upload_part()
        .bucket(S3_BUCKET_NAME)
        .key(abort_key)
        .upload_id(abort_upload_id.as_str())
        .part_number(1)
        .body(ByteStream::from(b"temporary multipart part".to_vec()))
        .send()
        .await
        .map_err(|e| format!("S3 upload_part for abort flow failed: {e}"))?;

    s3.abort_multipart_upload()
        .bucket(S3_BUCKET_NAME)
        .key(abort_key)
        .upload_id(abort_upload_id.as_str())
        .send()
        .await
        .map_err(|e| format!("S3 abort_multipart_upload failed: {e}"))?;

    let post_abort_uploads = s3
        .list_multipart_uploads()
        .bucket(S3_BUCKET_NAME)
        .send()
        .await
        .map_err(|e| format!("S3 list_multipart_uploads after abort failed: {e}"))?;
    if post_abort_uploads
        .uploads()
        .iter()
        .any(|upload| upload.upload_id().is_some_and(|id| id == abort_upload_id))
    {
        return Err(format!(
            "aborted multipart upload still visible afterwards: {:?}",
            post_abort_uploads.uploads()
        ));
    }

    if s3
        .get_object()
        .bucket(S3_BUCKET_NAME)
        .key(abort_key)
        .send()
        .await
        .is_ok()
    {
        return Err("aborted multipart upload unexpectedly materialized an object".to_string());
    }

    s3.delete_object()
        .bucket(S3_BUCKET_NAME)
        .key(multipart_key)
        .send()
        .await
        .map_err(|e| format!("S3 delete multipart object failed: {e}"))?;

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

fn build_marked_part(size: usize, start_marker: u8, end_marker: u8) -> Vec<u8> {
    let mut bytes = vec![start_marker; size];
    if let Some(last) = bytes.last_mut() {
        *last = end_marker;
    }
    bytes
}
