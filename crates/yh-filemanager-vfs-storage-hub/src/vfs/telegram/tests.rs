use super::bridge::{
    Socks5Target, build_web_proxy_hello, connect_via_socks5, parse_socks5_request,
    parse_web_proxy_reply, start_bridge,
};
use super::caption::{PartCaption, build_caption, parse_caption};
use super::config::{TelegramConnectorConfig, TelegramProxyMode};
use super::login::{TelegramLoginFlow, TelegramLoginStep};
use super::storage::TelegramStorage;
use super::transport::{FakeTelegramTransport, TelegramTransport};
use crate::business::services::init_vfs_tables;
use crate::vfs::VfsStorage;
use bytes::Bytes;
use futures::StreamExt;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn init_test_logger() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| yh_console_log::init("error"));
}

async fn test_storage(
    part_size: u64,
) -> (
    TelegramStorage,
    Arc<FakeTelegramTransport>,
    Arc<sea_orm::DatabaseConnection>,
    tempfile::TempDir,
) {
    init_test_logger();
    let db = Arc::new(
        sea_orm::Database::connect("sqlite::memory:")
            .await
            .expect("connect memory db"),
    );
    init_vfs_tables(&db).await.expect("init vfs tables");
    let temp = tempfile::tempdir().expect("tempdir");
    let fake = Arc::new(FakeTelegramTransport::authorized());
    let config = Arc::new(TelegramConnectorConfig::for_test(
        "telegram-test",
        temp.path().to_path_buf(),
        part_size,
    ));
    let storage = TelegramStorage::new(
        Arc::clone(&db),
        fake.clone() as Arc<dyn TelegramTransport>,
        config,
        "user-1".to_string(),
    );
    (storage, fake, db, temp)
}

#[tokio::test]
async fn login_three_steps_with_password() {
    let fake = Arc::new(FakeTelegramTransport::new("12345", Some("secret2fa")));
    let flow = TelegramLoginFlow::new(fake as Arc<dyn TelegramTransport>);
    let status = flow.status().await.expect("status");
    assert!(!status.authorized);
    assert_eq!(status.step, TelegramLoginStep::Phone);
    assert!(flow.submit_code("12345").await.is_err());
    let status = flow.request_code("+8613800000000").await.expect("request");
    assert_eq!(status.step, TelegramLoginStep::Code);
    assert!(flow.submit_code("00000").await.is_err());
    let status = flow.submit_code("12345").await.expect("code");
    assert_eq!(status.step, TelegramLoginStep::Password);
    assert_eq!(status.password_hint.as_deref(), Some("fake hint"));
    assert!(flow.submit_password("wrong").await.is_err());
    let status = flow.submit_password("secret2fa").await.expect("password");
    assert!(status.authorized);
    assert_eq!(status.step, TelegramLoginStep::Done);
}

#[tokio::test]
async fn login_without_password() {
    let fake = Arc::new(FakeTelegramTransport::new("12345", None));
    let flow = TelegramLoginFlow::new(fake as Arc<dyn TelegramTransport>);
    flow.request_code("+10000000000").await.expect("request");
    let status = flow.submit_code("12345").await.expect("code");
    assert!(status.authorized);
    assert_eq!(status.step, TelegramLoginStep::Done);
}

#[test]
fn caption_round_trip_and_readable() {
    let caption = PartCaption {
        file_id: "file-1".to_string(),
        user_id: "user-1".to_string(),
        path: "/dir/report final.pdf".to_string(),
        file_size: 250,
        file_sha256: "a".repeat(64),
        part_index: 1,
        part_count: 3,
        part_size: 100,
        part_sha256: "b".repeat(64),
    };
    let text = build_caption(&caption);
    assert!(text.contains("File: report final.pdf"));
    assert!(text.contains("Part: 2/3"));
    assert!(text.contains(&"b".repeat(64)));
    assert_eq!(parse_caption(&text), Some(caption));
    assert_eq!(parse_caption("ordinary message"), None);
}

#[tokio::test]
async fn split_upload_and_cross_part_range_read() {
    let (storage, fake, _db, _temp) = test_storage(100).await;
    storage.create_dir("/docs").await.expect("mkdir");
    let data: Vec<u8> = (0..250u32).map(|value| (value % 251) as u8).collect();
    let info = storage
        .write("/docs/big.bin", Bytes::from(data.clone()))
        .await
        .expect("write");
    assert_eq!(info.size, 250);
    assert_eq!(fake.message_count(), 3);
    assert_eq!(fake.upload_calls(), 3);
    let captions = fake.captions();
    assert!(captions.iter().any(|caption| caption.contains("Part: 1/3")));
    assert!(captions.iter().any(|caption| caption.contains("Part: 3/3")));
    let listed = storage.list("/docs").await.expect("list");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name.as_ref(), "big.bin");
    let (range, _) = storage
        .read_range("/docs/big.bin", 90, 215)
        .await
        .expect("range");
    assert_eq!(range.as_ref(), &data[90..215]);
    let (whole, _) = storage.read("/docs/big.bin").await.expect("read");
    assert_eq!(whole.as_ref(), data.as_slice());
    let (mut stream, _) = storage
        .read_stream_range("/docs/big.bin", 95..205)
        .await
        .expect("stream range");
    let mut streamed = Vec::new();
    while let Some(chunk) = stream.next().await {
        streamed.extend_from_slice(&chunk.expect("chunk"));
    }
    assert_eq!(streamed.as_slice(), &data[95..205]);
    assert!(storage.write_at("/docs/big.bin", 0, Bytes::from_static(b"x")).await.is_err());
}

#[tokio::test]
async fn resume_upload_skips_finished_parts() {
    let (storage, fake, _db, _temp) = test_storage(100).await;
    let data = vec![7u8; 250];
    fake.fail_uploads_after(1);
    let first = storage.write("/movie.bin", Bytes::from(data.clone())).await;
    assert!(first.is_err());
    assert_eq!(fake.message_count(), 1);
    assert!(!storage.exists("/movie.bin").await.expect("exists"));
    fake.clear_upload_failure();
    let calls_before = fake.upload_calls();
    storage
        .write("/movie.bin", Bytes::from(data.clone()))
        .await
        .expect("resume write");
    assert_eq!(fake.upload_calls() - calls_before, 2);
    assert_eq!(fake.message_count(), 3);
    let (whole, _) = storage.read("/movie.bin").await.expect("read");
    assert_eq!(whole.as_ref(), data.as_slice());
}

#[tokio::test]
async fn rename_move_mkdir_only_change_index() {
    let (storage, fake, _db, _temp) = test_storage(100).await;
    storage
        .write("/a/old.txt", Bytes::from_static(b"hello telegram"))
        .await
        .expect("write");
    let calls = fake.upload_calls();
    storage.create_dir_all("/b/c").await.expect("mkdir all");
    storage
        .move_file("/a/old.txt", "/b/c/new.txt")
        .await
        .expect("move");
    assert_eq!(fake.upload_calls(), calls);
    assert!(!storage.exists("/a/old.txt").await.expect("old exists"));
    let (data, info) = storage.read("/b/c/new.txt").await.expect("read moved");
    assert_eq!(data.as_ref(), b"hello telegram");
    assert_eq!(info.name.as_ref(), "new.txt");
    storage.move_file("/b", "/moved").await.expect("move dir");
    assert!(storage.exists("/moved/c/new.txt").await.expect("dir moved"));
    let recursive = storage.list_recursive("/moved").await.expect("recursive");
    assert_eq!(recursive.len(), 3);
}

#[tokio::test]
async fn trash_restore_and_permanent_delete() {
    let (storage, fake, _db, _temp) = test_storage(100).await;
    storage
        .write("/keep.txt", Bytes::from(vec![1u8; 150]))
        .await
        .expect("write");
    assert_eq!(fake.message_count(), 2);
    storage.move_to_trash("/keep.txt").await.expect("trash");
    assert!(!storage.exists("/keep.txt").await.expect("exists"));
    assert_eq!(fake.message_count(), 2);
    let trash = storage.list_trash().await.expect("list trash");
    assert_eq!(trash.len(), 1);
    assert_eq!(trash[0].original_path.as_deref(), Some("/keep.txt"));
    storage
        .restore_from_trash("/keep.txt")
        .await
        .expect("restore");
    assert!(storage.exists("/keep.txt").await.expect("restored"));
    storage.move_to_trash("/keep.txt").await.expect("trash again");
    storage.delete("/keep.txt").await.expect("permanent delete");
    assert_eq!(fake.message_count(), 0);
    assert!(storage.list_trash().await.expect("trash empty").is_empty());
}

#[tokio::test]
async fn copy_uses_reference_count() {
    let (storage, fake, db, _temp) = test_storage(100).await;
    storage
        .write("/orig.bin", Bytes::from(vec![9u8; 150]))
        .await
        .expect("write");
    storage.copy_file("/orig.bin", "/copy.bin").await.expect("copy");
    assert_eq!(fake.message_count(), 2);
    assert_eq!(fake.upload_calls(), 2);
    use sea_orm::EntityTrait;
    let parts = crate::business::entities::telegram_part::Entity::find()
        .all(db.as_ref())
        .await
        .expect("parts");
    assert_eq!(parts.len(), 2);
    assert!(parts.iter().all(|part| part.ref_count == 2));
    storage.delete("/orig.bin").await.expect("delete orig");
    assert_eq!(fake.message_count(), 2);
    let (data, _) = storage.read("/copy.bin").await.expect("read copy");
    assert_eq!(data.len(), 150);
    storage.delete("/copy.bin").await.expect("delete copy");
    assert_eq!(fake.message_count(), 0);
}

#[tokio::test]
async fn rebuild_index_from_saved_messages() {
    let (storage, fake, db, temp) = test_storage(100).await;
    let data: Vec<u8> = (0..220u32).map(|value| value as u8).collect();
    storage
        .write("/saved/data.bin", Bytes::from(data.clone()))
        .await
        .expect("write");
    use sea_orm::EntityTrait;
    crate::business::entities::telegram_file_part::Entity::delete_many()
        .exec(db.as_ref())
        .await
        .expect("clear links");
    crate::business::entities::telegram_part::Entity::delete_many()
        .exec(db.as_ref())
        .await
        .expect("clear parts");
    crate::business::entities::telegram_file::Entity::delete_many()
        .exec(db.as_ref())
        .await
        .expect("clear files");
    assert!(!storage.exists("/saved/data.bin").await.expect("gone"));
    let rebuilt = storage.rebuild_index().await.expect("rebuild");
    assert_eq!(rebuilt, 1);
    let (whole, _) = storage.read("/saved/data.bin").await.expect("read rebuilt");
    assert_eq!(whole.as_ref(), data.as_slice());
    assert_eq!(fake.message_count(), 3);
    let _ = temp;
}

#[tokio::test]
async fn index_tables_live_in_host_database() {
    let (storage, _fake, db, _temp) = test_storage(100).await;
    storage
        .write("/x.txt", Bytes::from_static(b"same database"))
        .await
        .expect("write");
    use sea_orm::{ConnectionTrait, Statement};
    let rows = db
        .query_all(Statement::from_string(
            sea_orm::DatabaseBackend::Sqlite,
            "SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name".to_string(),
        ))
        .await
        .expect("tables");
    let names: Vec<String> = rows
        .iter()
        .filter_map(|row| row.try_get::<String>("", "name").ok())
        .collect();
    for expected in [
        "yh_vfs_file_index",
        "yh_vfs_user_settings",
        "yh_telegram_files",
        "yh_telegram_parts",
        "yh_telegram_file_parts",
    ] {
        assert!(names.iter().any(|name| name == expected), "missing {expected}");
    }
    let count = db
        .query_one(Statement::from_string(
            sea_orm::DatabaseBackend::Sqlite,
            "SELECT COUNT(*) AS c FROM yh_telegram_files".to_string(),
        ))
        .await
        .expect("count query")
        .expect("count row");
    assert_eq!(count.try_get::<i64>("", "c").expect("count"), 1);
}

#[test]
fn bridge_socks5_and_web_proxy_protocol() {
    let ipv4 = [0x05, 0x01, 0x00, 0x01, 149, 154, 167, 51, 0x01, 0xbb];
    assert_eq!(
        parse_socks5_request(&ipv4).expect("ipv4"),
        Socks5Target {
            host: "149.154.167.51".to_string(),
            port: 443,
        }
    );
    let mut domain = vec![0x05, 0x01, 0x00, 0x03, 11];
    domain.extend(b"example.com");
    domain.extend([0x04, 0x38]);
    assert_eq!(
        parse_socks5_request(&domain).expect("domain"),
        Socks5Target {
            host: "example.com".to_string(),
            port: 1080,
        }
    );
    assert!(parse_socks5_request(&[0x04, 0x01, 0x00, 0x01]).is_err());
    let hello = build_web_proxy_hello(
        "s3cr3t-value",
        &Socks5Target {
            host: "149.154.167.51".to_string(),
            port: 443,
        },
    );
    let value: serde_json::Value = serde_json::from_str(&hello).expect("hello json");
    assert_eq!(value["secret"], "s3cr3t-value");
    assert_eq!(value["host"], "149.154.167.51");
    assert_eq!(value["port"], 443);
    assert!(parse_web_proxy_reply("{\"ok\":true}").is_ok());
    assert!(parse_web_proxy_reply("{\"ok\":false,\"error\":\"bad secret\"}").is_err());
}

#[tokio::test]
async fn bridge_relays_socks5_to_web_proxy_websocket() {
    use futures::{SinkExt, StreamExt};
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("ws listener");
    let ws_addr = listener.local_addr().expect("ws addr");
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept");
        let mut ws = tokio_tungstenite::accept_async(stream)
            .await
            .expect("ws accept");
        let hello = ws.next().await.expect("hello frame").expect("hello");
        let text = hello.to_text().expect("hello text").to_string();
        let value: serde_json::Value = serde_json::from_str(&text).expect("hello json");
        assert_eq!(value["secret"], "bridge-secret");
        assert_eq!(value["host"], "149.154.167.51");
        assert_eq!(value["port"], 443);
        ws.send(tokio_tungstenite::tungstenite::Message::Text(
            "{\"ok\":true}".into(),
        ))
        .await
        .expect("ok reply");
        while let Some(frame) = ws.next().await {
            let frame = frame.expect("frame");
            if frame.is_binary() {
                let data = frame.into_data();
                let mut echoed = b"echo:".to_vec();
                echoed.extend_from_slice(&data);
                ws.send(tokio_tungstenite::tungstenite::Message::Binary(
                    echoed.into(),
                ))
                .await
                .expect("echo");
                break;
            }
        }
    });
    let temp = tempfile::tempdir().expect("tempdir");
    let mut config =
        TelegramConnectorConfig::for_test("telegram-test", temp.path().to_path_buf(), 100);
    config.proxy_mode = TelegramProxyMode::Web;
    config.web_proxy_url = Some(format!("ws://{ws_addr}/api/v1/ws"));
    config.web_proxy_secret = Some("bridge-secret".to_string());
    let bridge = start_bridge(&config).await.expect("bridge");
    let target = Socks5Target {
        host: "149.154.167.51".to_string(),
        port: 443,
    };
    let mut stream = connect_via_socks5(&bridge.socks5_url, &target)
        .await
        .expect("socks5 connect through bridge");
    stream.write_all(b"ping").await.expect("write");
    let mut reply = [0u8; 9];
    stream.read_exact(&mut reply).await.expect("read echo");
    assert_eq!(&reply, b"echo:ping");
    server.await.expect("server task");
}

#[tokio::test]
async fn bridge_plain_socks5_upstream() {
    let echo_listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("echo listener");
    let echo_addr = echo_listener.local_addr().expect("echo addr");
    tokio::spawn(async move {
        if let Ok((mut stream, _)) = echo_listener.accept().await {
            let mut buf = [0u8; 64];
            if let Ok(n) = stream.read(&mut buf).await {
                let _ = stream.write_all(&buf[..n]).await;
            }
        }
    });
    let upstream_listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("upstream listener");
    let upstream_addr = upstream_listener.local_addr().expect("upstream addr");
    let temp = tempfile::tempdir().expect("tempdir");
    let mut upstream_config =
        TelegramConnectorConfig::for_test("upstream", temp.path().to_path_buf(), 100);
    upstream_config.proxy_mode = TelegramProxyMode::Direct;
    let upstream_bridge = start_bridge(&upstream_config).await.expect("upstream bridge");
    drop(upstream_listener);
    let mut config =
        TelegramConnectorConfig::for_test("telegram-test", temp.path().to_path_buf(), 100);
    config.proxy_mode = TelegramProxyMode::Socks5;
    config.socks5_url = Some(upstream_bridge.socks5_url.clone());
    let bridge = start_bridge(&config).await.expect("bridge");
    let target = Socks5Target {
        host: echo_addr.ip().to_string(),
        port: echo_addr.port(),
    };
    let mut stream = connect_via_socks5(&bridge.socks5_url, &target)
        .await
        .expect("connect via plain socks5");
    stream.write_all(b"hello").await.expect("write");
    let mut reply = [0u8; 5];
    stream.read_exact(&mut reply).await.expect("read");
    assert_eq!(&reply, b"hello");
    let _ = upstream_addr;
}

#[tokio::test]
async fn empty_file_and_overwrite() {
    let (storage, fake, _db, _temp) = test_storage(100).await;
    storage.write("/empty", Bytes::new()).await.expect("empty");
    let (data, info) = storage.read("/empty").await.expect("read empty");
    assert!(data.is_empty());
    assert_eq!(info.size, 0);
    storage
        .write("/empty", Bytes::from_static(b"now filled"))
        .await
        .expect("overwrite");
    let (data, _) = storage.read("/empty").await.expect("read filled");
    assert_eq!(data.as_ref(), b"now filled");
    assert_eq!(fake.message_count(), 1);
}
