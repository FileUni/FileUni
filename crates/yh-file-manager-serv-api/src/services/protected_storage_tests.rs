use super::types::FileManagerService;
use crate::builder::create_file_manager_service_with_hub;
use crate::config::{
    ExternalAppsConfig, FileManagerApiConfig, FileManagerAppConfig, LatexPreviewConfig,
    PreviewSizeLimits, SearchConfig, get_file_manager_config_manager, init_file_manager_config,
};
use bytes::Bytes;
use once_cell::sync::Lazy;
use sea_orm::{ActiveModelTrait, ConnectionTrait, Database};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Mutex;
use yh_api_middlewares::request_context::{RequestContext, UserInfo};
use yh_filemanager_vfs_storage_hub::business::{
    NewRemoteMount, RemoteMountService, UserSettingsService,
};
use yh_filemanager_vfs_storage_hub::config::{
    VfsBatchOperationConfig, VfsConnectorConfig, VfsExternalToolConfig, VfsFileCompressConfig,
    VfsFileIndexConfig, VfsFileShareConfig, VfsMaintenanceConfig,
    VfsMediaHardwareAccelerationConfig, VfsMediaTranscodingConfig, VfsMediaTranscodingVideoConfig,
    VfsPolicyConfig, VfsPoolConfig, VfsProtectedStorageConfig, VfsProtectedStorageEncryptConfig,
    VfsProtectedStorageObfuscationConfig, VfsReadCacheConfig, VfsStorageHubConfig,
    VfsTempFileConfig, VfsThumbnailConfig, VfsThumbnailDocConfig, VfsThumbnailImageConfig,
    VfsThumbnailToolConfig, VfsThumbnailVideoConfig, VfsWriteCacheConfig,
};
use yh_filemanager_vfs_storage_hub::utils::temp_file::VfsTempFileManager;
use yh_filemanager_vfs_storage_hub::vfs::wal::{VfsWalManager, entity as wal_entity};
use yh_filemanager_vfs_storage_hub::{
    VfsStorage, VfsStorageHub, get_vfs_hub_config_manager, init_global_temp_manager,
    init_vfs_hub_config_manager, init_vfs_tables,
};
use yh_journal_log::JournalLogger;
use yh_user_center::models::roles;

static TEST_LOCK: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));

struct TestEnv {
    _guard: tokio::sync::MutexGuard<'static, ()>,
    service: Arc<FileManagerService>,
    db: Arc<sea_orm::DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    wal_manager: Arc<VfsWalManager>,
    context: RequestContext,
    _temp_root: PathBuf,
}

fn test_runtime_root() -> PathBuf {
    std::env::temp_dir().join("fileuni-protected-storage-tests")
}

fn test_core_config_yaml() -> &'static str {
        concat!(
            "server:\n",
            "  main_port: 19000\n",
            "  main_ip: 127.0.0.1\n",
            "branding:\n",
            "  footer_text: \u{00a9} 2026 FileUni\n",
            "  logo_name: FileUni\n",
            "  logo_url: /favicon.svg\n",
            "memory_allocator:\n",
            "  policy: auto\n",
            "  profile: balanced\n",
            "frontend:\n",
            "  jsdelivr_mirror_base: https://cdn.jsdelivr.net\n",
            "  default_login_route: mod=file-manager&page=files\n"
        )
    }

fn build_vfs_config(global_mode: &str, temp_root: &Path) -> VfsStorageHubConfig {
    VfsStorageHubConfig {
        connectors: Some(vec![VfsConnectorConfig {
            name: Some("local-fs".into()),
            driver: Some("fs".into()),
            root: Some(temp_root.join("vfs-root").display().to_string().into()),
            enable: Some(true),
            options: Some(HashMap::new()),
        }]),
        pools: Some(vec![VfsPoolConfig {
            name: Some("default".into()),
            primary_connector: Some("local-fs".into()),
            backup_connector: Some("".into()),
            enable_write_cache: Some(false),
            enable: Some(true),
            options: Some(HashMap::new()),
        }]),
        policies: Some(vec![VfsPolicyConfig {
            role_id: Some("100".into()),
            pool_name: Some("default".into()),
            default_quota: Some(1024 * 1024 * 32),
            max_private_mounts: Some(3),
            min_mount_sync_interval_minutes: Some(5),
            max_mount_sync_timeout_secs: Some(900),
        }]),
        default_pool: Some("default".into()),
        temp_file: Some(VfsTempFileConfig {
            dir: Some(temp_root.join("tmp").display().to_string().into()),
            max_age: Some(3600),
        }),
        external_tools: Some(VfsExternalToolConfig {
            ffmpeg_path: Some("ffmpeg".into()),
        }),
        read_cache: Some(VfsReadCacheConfig {
            enable: Some(false),
            backend: Some("memory".into()),
            local_dir: Some(temp_root.join("read-cache").display().to_string().into()),
            capacity_bytes: Some(1024 * 1024),
            max_file_size_bytes: Some(1024 * 1024),
            cache_thumbnail_paths: Some(false),
            skip_extensions: Some(vec![]),
            ttl_secs: Some(1800),
        }),
        write_cache: Some(VfsWriteCacheConfig {
            enable: Some(false),
            backend: Some("memory".into()),
            local_dir: Some(temp_root.join("write-cache").display().to_string().into()),
            capacity_bytes: Some(1024 * 1024),
            max_file_size_bytes: Some(1024 * 1024),
            cache_thumbnail_paths: Some(false),
            skip_extensions: Some(vec![]),
            flush_concurrency: Some(2),
            flush_interval_ms: Some(20),
            flush_deadline_secs: Some(300),
            abnormal_spill_dir: Some(
                temp_root
                    .join("write-abnormal")
                    .display()
                    .to_string()
                    .into(),
            ),
        }),
        batch_operation: Some(VfsBatchOperationConfig {
            timeout_secs: Some(86400),
            max_concurrent_tasks: Some(2),
            max_concurrent_tasks_low_memory: Some(1),
            max_concurrent_tasks_throughput: Some(4),
            wal_min_size_bytes: Some(1),
            wal_skip_temp_path: Some(true),
        }),
        file_compress: Some(VfsFileCompressConfig {
            enable: Some(false),
            exe_7zip_path: Some("7z".into()),
            default_compression_format: Some("zip".into()),
            process_manager_max_concurrency: Some(1),
            process_manager_max_concurrency_low_memory: Some(1),
            process_manager_max_concurrency_throughput: Some(1),
            max_cpu_threads: Some(1),
            max_cpu_threads_low_memory: Some(1),
            max_cpu_threads_throughput: Some(1),
            compression_max_level: Some(5),
            timeout_secs: Some(60),
            max_extract_size_gb: Some(1),
            max_compress_items: Some(100),
            max_compress_total_size_mb: Some(256),
            max_compress_output_size_mb: Some(256),
            max_decompress_archive_size_mb: Some(256),
            decompression_formats: Some(vec![]),
            enable_archive_browser: Some(false),
        }),
        file_share: Some(VfsFileShareConfig {
            enable: Some(true),
            isdisable_seacher_engine: Some(true),
            enable_user_direct_share: Some(true),
            trash_retention_days: Some(30),
        }),
        file_index: Some(VfsFileIndexConfig {
            vfs_sync_index_mode: Some(1),
            max_concurrent_refresh: Some(2),
            max_concurrent_refresh_low_memory: Some(1),
            max_concurrent_refresh_throughput: Some(4),
            max_files_per_refresh: Some(1000),
            max_files_per_refresh_low_memory: Some(256),
            max_files_per_refresh_throughput: Some(2048),
            refresh_timeout: Some(300),
            refresh_trigger_filename: Some(".refresh".into()),
            enable_partition: Some(false),
            partition_count: Some(10),
            admin_consistency_check_batch_size: Some(100),
            admin_consistency_check_timeout: Some(300),
        }),
        thumbnail: Some(VfsThumbnailConfig {
            enabled: Some(true),
            cache_mode: Some("user_root".into()),
            allow_user_directory_mode_override: Some(true),
            allow_user_show_hidden_thumbnail_dirs: Some(true),
            default_show_thumbnail_directories: Some(false),
            cache_dir: Some(".cache".into()),
            thumb_size_px: Some(128),
            thumb_format: Some("jpg".into()),
            thumb_quality: Some(85),
            tools: Some(VfsThumbnailToolConfig {
                vips_path: Some("vips".into()),
                imagemagick_path: Some("convert".into()),
                ffmpeg_path: None,
                libreoffice_path: Some("soffice".into()),
                blender_path: Some("blender".into()),
            }),
            image: Some(VfsThumbnailImageConfig {
                enabled: Some(true),
                small_skip_mb: Some(1),
                max_size_mb: Some(100),
                imagemagick_max_mb: Some(20),
                timeout_secs: Some(10),
                backend: Some("builtin".into()),
            }),
            video: Some(VfsThumbnailVideoConfig {
                enabled: Some(true),
                max_size_mb: Some(500),
                imagemagick_max_mb: Some(0),
                timeout_secs: Some(30),
                seek_mode: Some("auto".into()),
                seek_seconds: Some(3),
                seek_ratio: Some(0.3),
            }),
            pdf: Some(VfsThumbnailDocConfig {
                enabled: Some(true),
                max_size_mb: Some(100),
                imagemagick_max_mb: Some(0),
                timeout_secs: Some(20),
                max_chars: Some(0),
            }),
            office: Some(VfsThumbnailDocConfig {
                enabled: Some(true),
                max_size_mb: Some(100),
                imagemagick_max_mb: Some(0),
                timeout_secs: Some(60),
                max_chars: Some(0),
            }),
            text: Some(VfsThumbnailDocConfig {
                enabled: Some(true),
                max_size_mb: Some(10),
                imagemagick_max_mb: Some(0),
                timeout_secs: Some(5),
                max_chars: Some(1000),
            }),
            model3d: Some(VfsThumbnailDocConfig {
                enabled: Some(false),
                max_size_mb: Some(100),
                imagemagick_max_mb: Some(0),
                timeout_secs: Some(60),
                max_chars: Some(0),
            }),
        }),
        media_transcoding: Some(VfsMediaTranscodingConfig {
            enabled: Some(false),
            cache_dir: Some(temp_root.join("media-cache").display().to_string()),
            cleanup_ttl_secs: Some(1800),
            timeout_secs: Some(7200),
            max_concurrent_tasks: Some(1),
            max_concurrent_tasks_low_memory: Some(1),
            max_concurrent_tasks_throughput: Some(2),
            allow_software_fallback: Some(true),
            video: Some(VfsMediaTranscodingVideoConfig {
                enabled: Some(true),
                delivery: Some("hls".into()),
                segment_duration_secs: Some(4),
                video_codec: Some("h264".into()),
                audio_codec: Some("aac".into()),
                preset: Some("veryfast".into()),
                crf: Some(23),
                max_width: Some(1920),
                max_height: Some(1080),
                max_fps: Some(30),
                audio_bitrate_kbps: Some(160),
            }),
            hardware: Some(VfsMediaHardwareAccelerationConfig {
                enabled: Some(false),
                backend: Some("none".into()),
                device: Some("".into()),
                allow_fallback_to_software: Some(true),
            }),
        }),
        protected_storage: Some(VfsProtectedStorageConfig {
            global_mode: Some(global_mode.into()),
            obfuscation: Some(VfsProtectedStorageObfuscationConfig {
                block_size_kib: Some(256),
                prng: Some("xorshift".into()),
                workers: Some(0),
            }),
            encrypt: Some(VfsProtectedStorageEncryptConfig {
                cipher: Some("aes-256-ctr".into()),
                wrap_key: Some("VERY_SECURE_PROTECTED_STORAGE_WRAP_KEY_32_BYTES".into()),
            }),
        }),
        maintenance: Some(VfsMaintenanceConfig {
            s3_multipart_cleanup_enabled: Some(true),
            s3_multipart_grace_period_secs: Some(3600),
        }),
    }
}

fn build_file_manager_config() -> FileManagerAppConfig {
    FileManagerAppConfig {
        file_manager_api: FileManagerApiConfig {
            file_download_token_key: Some("CHANGE_ME_TO_A_SECURE_STRING_32_BYTES".into()),
            file_download_token_expire_minutes: Some(60),
            down_token_max_use: Some(100),
            enable_markdown_vditor: Some(true),
            webapi_upload_max_file_size: Some(1024),
            latex_preview: Some(LatexPreviewConfig {
                mode: Some("latexmk".into()),
                enable_latexmk: Some(true),
                enable_latexjs: Some(true),
                enable_codemirror: Some(true),
                latexmk_path: Some("latexmk".into()),
                latexmk_timeout_secs: Some(60),
                max_input_size_mb: Some(4),
                max_output_size_mb: Some(10),
                allow_shell_escape: Some(false),
            }),
            search: Some(SearchConfig {
                rate_limit_window_secs: Some(60),
                rate_limit_max_requests_per_user: Some(20),
                min_keyword_chars: Some(2),
                max_page_size: Some(100),
                allow_auto_heal_on_empty: Some(true),
                allow_auto_heal_on_root: Some(false),
                auto_heal_only_first_page: Some(true),
            }),
            preview_size_limits: Some(PreviewSizeLimits {
                default_mb: Some(10),
                text_mb: Some(5),
                markdown_mb: Some(5),
                pdf_mb: Some(50),
                image_mb: Some(20),
                tex_mb: Some(10),
                office_mb: Some(50),
            }),
        },
        external_apps: ExternalAppsConfig {
            enabled: Some(false),
            wopi_enabled: Some(false),
            microsoft_viewer_enabled: Some(false),
            google_viewer_enabled: Some(false),
            wopi_discovery_url: Some("https://example.invalid/discovery".into()),
            wopi_allowed_hosts: Some(vec![]),
        },
    }
}

async fn ensure_test_config_initialized() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let temp_root = test_runtime_root();
    let _ = std::fs::create_dir_all(&temp_root);
    let config_path = temp_root.join("test-config.yml");
    let vfs_value = serde_json::to_value(
        &yh_filemanager_vfs_storage_hub::config::VfsStorageHubAppConfig {
            vfs_storage_hub: build_vfs_config("disabled", &temp_root),
        },
    )
    .expect("serialize vfs test config");
    let file_manager_cfg = build_file_manager_config();
    let file_manager_value =
        serde_json::to_value(&file_manager_cfg).expect("serialize file manager test config");
    let mut merged = yh_config_infra::format::parse_config_content(
        test_core_config_yaml(),
        yh_config_infra::format::ConfigFormat::Yaml,
    )
    .expect("parse core config");
    for value in [vfs_value, file_manager_value] {
        if let (Some(target), Some(source)) = (merged.as_object_mut(), value.as_object()) {
            for (key, item) in source {
                target.insert(key.clone(), item.clone());
            }
        }
    }
    let yaml = yh_config_infra::format::serialize_yaml(&merged).expect("serialize test config");
    std::fs::write(&config_path, yaml).expect("write test config");
    yh_config_infra::core_crate_config::init_core_config(
        config_path.to_str().expect("config path"),
    )
    .await
    .expect("init core config manager");
    init_vfs_hub_config_manager(config_path.to_str().expect("config path"))
        .await
        .expect("init vfs config manager");
    init_file_manager_config(config_path.to_str().expect("config path"))
        .await
        .unwrap();
}

async fn apply_test_config(global_mode: &str, temp_root: &Path) {
    let vfs_manager = get_vfs_hub_config_manager().expect("vfs config manager");
    let file_manager = get_file_manager_config_manager().expect("file manager config manager");
    {
        let arc = vfs_manager.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(
            yh_filemanager_vfs_storage_hub::config::VfsStorageHubAppConfig {
                vfs_storage_hub: build_vfs_config(global_mode, temp_root),
            },
        );
    }
    {
        let arc = file_manager.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(build_file_manager_config());
    }
    init_global_temp_manager(VfsTempFileManager::with_temp_dir(temp_root.join("tmp"))).await;
}

fn test_context(user_id: &str, role_id: i16) -> RequestContext {
    RequestContext {
        request_id: Arc::from("rid-test"),
        user_id: Some(Arc::from(user_id.to_string())),
        client_ip: Arc::from("127.0.0.1"),
        token: None,
        user_info: Some(UserInfo {
            user_id: Arc::from(user_id.to_string()),
            username: Some(Arc::from("tester")),
            role_id,
            session_id: None,
            status: Some(Arc::from("active")),
        }),
        client_id: Some(Arc::from("test-client")),
    }
}

async fn create_test_env(global_mode: &str, user_id: &str) -> TestEnv {
    let guard = TEST_LOCK.lock().await;
    ensure_test_config_initialized().await;
    let temp_root = test_runtime_root().join(uuid::Uuid::now_v7().to_string());
    std::fs::create_dir_all(&temp_root).expect("create temp root");
    std::fs::create_dir_all(temp_root.join("vfs-root")).expect("create vfs root");
    apply_test_config(global_mode, &temp_root).await;

    let db = Arc::new(
        Database::connect("sqlite::memory:")
            .await
            .expect("connect db"),
    );
    let backend = db.get_database_backend();
    let role_schema = sea_orm::Schema::new(backend)
        .create_table_from_entity(roles::Entity)
        .if_not_exists()
        .to_owned();
    db.execute(backend.build(&role_schema))
        .await
        .expect("create roles table");
    let _ = roles::ActiveModel {
        role_id: sea_orm::Set(100),
        role_key: sea_orm::Set("test-role".to_string()),
        name: sea_orm::Set("Test Role".to_string()),
        description: sea_orm::Set(Some("Protected storage test role".to_string())),
        is_system: sea_orm::Set(true),
        default_storage_quota: sea_orm::Set(33_554_432),
        created_at: sea_orm::Set(chrono::Utc::now().into()),
        updated_at: sea_orm::Set(chrono::Utc::now().into()),
    }
    .insert(db.as_ref())
    .await
    .expect("seed roles table");
    init_vfs_tables(&db).await.expect("init vfs tables");
    let journal_logger = Arc::new(JournalLogger::with_perf_config(Arc::clone(&db), 8, 20));
    journal_logger
        .init_tables()
        .await
        .expect("init journal tables");
    let wal_manager = Arc::new(VfsWalManager::new(Arc::clone(&db)));
    wal_manager.init_tables().await.expect("init wal tables");

    let hub_config = yh_filemanager_vfs_storage_hub::get_vfs_hub_config().await;
    let mut hub = VfsStorageHub::new(hub_config, Arc::clone(&db))
        .await
        .expect("create storage hub");
    hub.set_wal_manager(Arc::clone(&wal_manager));
    let hub = Arc::new(hub);

    let service = create_file_manager_service_with_hub(
        Arc::clone(&db),
        Arc::clone(&hub),
        Arc::clone(&journal_logger),
        Arc::clone(&wal_manager),
        temp_root
            .join("test-config.yml")
            .to_str()
            .unwrap_or("config.yml"),
    );

    TestEnv {
        _guard: guard,
        service,
        db,
        storage_hub: hub,
        wal_manager,
        context: test_context(user_id, 100),
        _temp_root: temp_root,
    }
}

async fn rebuild_test_env(env: TestEnv, global_mode: &str) -> TestEnv {
    let TestEnv {
        _guard,
        service,
        db,
        storage_hub,
        wal_manager,
        context,
        _temp_root,
    } = env;
    drop(service);
    drop(storage_hub);

    apply_test_config(global_mode, &_temp_root).await;

    let journal_logger = Arc::new(JournalLogger::with_perf_config(Arc::clone(&db), 8, 20));
    let hub_config = yh_filemanager_vfs_storage_hub::get_vfs_hub_config().await;
    let mut hub = VfsStorageHub::new(hub_config, Arc::clone(&db))
        .await
        .expect("recreate storage hub");
    hub.set_wal_manager(Arc::clone(&wal_manager));
    let hub = Arc::new(hub);
    let service = create_file_manager_service_with_hub(
        Arc::clone(&db),
        Arc::clone(&hub),
        journal_logger,
        Arc::clone(&wal_manager),
        _temp_root
            .join("test-config.yml")
            .to_str()
            .unwrap_or("config.yml"),
    );

    TestEnv {
        _guard,
        service,
        db,
        storage_hub: hub,
        wal_manager,
        context,
        _temp_root,
    }
}

#[tokio::test]
async fn enable_protected_root_on_empty_root_succeeds_and_sets_timestamps() {
    let env = create_test_env("obfuscate", "user-enable-root").await;
    env.service
        .enable_user_protected_storage(&env.context, "/")
        .await
        .expect("enable root protected storage");
    let settings = UserSettingsService::get_user_settings(env.db.as_ref(), "user-enable-root")
        .await
        .expect("get settings")
        .expect("settings row");
    assert_eq!(settings.protected_root.as_deref(), Some("/"));
    assert_eq!(settings.protected_mode.as_deref(), Some("obfuscate"));
    assert!(settings.protected_key_slot_id.is_some());
    assert!(settings.protected_enabled_at.is_some());
    assert!(settings.protected_updated_at.is_some());
}

#[tokio::test]
async fn enable_protected_root_on_empty_subdir_succeeds() {
    let env = create_test_env("obfuscate", "user-enable-subdir").await;
    let storage = env
        .service
        .get_storage_for_user(&env.context)
        .await
        .expect("get storage");
    storage.create_dir("/private").await.expect("create dir");
    env.service
        .enable_user_protected_storage(&env.context, "/private")
        .await
        .expect("enable subdir protected storage");
    let settings = UserSettingsService::get_user_settings(env.db.as_ref(), "user-enable-subdir")
        .await
        .expect("get settings")
        .expect("settings row");
    assert_eq!(settings.protected_root.as_deref(), Some("/private"));
    assert!(settings.protected_enabled_at.is_some());
    assert!(settings.protected_updated_at.is_some());
}

#[tokio::test]
async fn enable_protected_root_on_non_empty_dir_fails() {
    let env = create_test_env("obfuscate", "user-non-empty").await;
    let storage = env
        .service
        .get_storage_for_user(&env.context)
        .await
        .expect("get storage");
    storage.create_dir("/private").await.expect("create dir");
    storage
        .write("/private/readme.txt", Bytes::from_static(b"hello"))
        .await
        .expect("write file");
    let err = env
        .service
        .enable_user_protected_storage(&env.context, "/private")
        .await
        .expect_err("non-empty protected root should fail");
    assert!(err.to_string().contains("empty directory"));
}

#[tokio::test]
async fn enable_protected_root_on_mount_path_fails() {
    let env = create_test_env("obfuscate", "user-mount").await;
    RemoteMountService::create_mount(
        env.db.as_ref(),
        NewRemoteMount {
            id: uuid::Uuid::now_v7().to_string(),
            user_id: "user-mount".to_string(),
            name: "fake-mount".to_string(),
            driver: "s3".to_string(),
            root: "/".to_string(),
            mount_dir: "/remote".to_string(),
            sync_peer_dir: None,
            sync_mode: 1,
            sync_interval_minutes: 5,
            sync_timeout_secs: 60,
            enable: true,
            options: HashMap::new(),
        },
    )
    .await
    .expect("insert remote mount");

    let err = env
        .service
        .enable_user_protected_storage(&env.context, "/remote")
        .await
        .expect_err("mount path must be rejected");
    assert!(err.to_string().contains("mount directories"));
}

#[tokio::test]
async fn protected_data_becomes_unreadable_when_global_mode_mismatches() {
    let env = create_test_env("obfuscate", "user-mode-mismatch").await;
    let storage = env
        .service
        .get_storage_for_user(&env.context)
        .await
        .expect("get storage");
    storage.create_dir("/private").await.expect("create dir");
    env.service
        .enable_user_protected_storage(&env.context, "/private")
        .await
        .expect("enable protected subdir");
    storage
        .write("/private/hello.txt", Bytes::from_static(b"hello protected"))
        .await
        .expect("write protected file");

    drop(storage);
    let env = rebuild_test_env(env, "encrypt").await;
    env.service
        .storage_hub
        .invalidate_user_settings_cache("user-mode-mismatch");


    let storage2 = env
        .service
        .get_storage_for_user(&env.context)
        .await
        .expect("get fresh storage");
    let err = storage2
        .read("/private/hello.txt")
        .await
        .expect_err("mode mismatch must block reads");
    let message = err.to_string();
    assert!(
        message.contains("global mode does not match"),
        "unexpected error: {message}"
    );
}

#[tokio::test]
async fn protected_subdir_delete_is_permanent_and_thumbnail_is_blocked() {
    let env = create_test_env("obfuscate", "user-subdir-rules").await;
    let storage = env
        .service
        .get_storage_for_user(&env.context)
        .await
        .expect("get storage");
    storage.create_dir("/private").await.expect("create dir");
    env.service
        .enable_user_protected_storage(&env.context, "/private")
        .await
        .expect("enable subdir");
    storage
        .write("/private/a.txt", Bytes::from_static(b"hello"))
        .await
        .expect("write protected file");

    env.service
        .delete_file(&env.context, "/private/a.txt")
        .await
        .expect("delete file");
    assert!(
        !storage
            .exists("/private/a.txt")
            .await
            .expect("exists check")
    );
    assert!(storage.list_trash().await.expect("list trash").is_empty());

    storage
        .write("/private/b.txt", Bytes::from_static(b"hello"))
        .await
        .expect("write second file");
    let err = env
        .service
        .get_thumbnail_bytes(
            Arc::clone(&storage),
            "/private/b.txt",
            "user-subdir-rules",
            "100",
        )
        .await
        .expect_err("thumbnail must be blocked for protected subdir");
    assert!(err.to_string().contains("Thumbnail is disabled"));
}

#[tokio::test]
async fn protected_same_domain_move_wal_replay_repairs_missing_metadata() {
    let env = create_test_env("obfuscate", "user-protected-move-replay").await;
    let storage = env
        .service
        .get_storage_for_user(&env.context)
        .await
        .expect("get storage");
    storage.create_dir("/private").await.expect("create dir");
    env.service
        .enable_user_protected_storage(&env.context, "/private")
        .await
        .expect("enable protected subdir");
    storage
        .write(
            "/private/a.txt",
            Bytes::from_static(b"hello protected move"),
        )
        .await
        .expect("write protected file");
    storage
        .move_file("/private/a.txt", "/private/moved.txt")
        .await
        .expect("move protected file");

    yh_filemanager_vfs_storage_hub::business::services::FileIndexService::new(Arc::clone(&env.db))
        .delete_file("user-protected-move-replay", "/private/moved.txt")
        .await
        .expect("delete moved metadata");

    let now: chrono::DateTime<chrono::FixedOffset> = chrono::Utc::now().into();
    let wal_row = wal_entity::ActiveModel {
        user_id: sea_orm::Set("user-protected-move-replay".to_string()),
        operation_type: sea_orm::Set("MOVE".to_string()),
        operation_data: sea_orm::Set(
            serde_json::to_string(
                &yh_filemanager_vfs_storage_hub::vfs::wal::WalOperation::Move {
                    src: "/private/a.txt".to_string(),
                    dst: "/private/moved.txt".to_string(),
                },
            )
            .expect("serialize wal move"),
        ),
        status: sea_orm::Set("physical_done".to_string()),
        failure_reason: sea_orm::Set(None),
        created_at: sea_orm::Set(now),
        updated_at: sea_orm::Set(now),
        completed_at: sea_orm::Set(None),
        ..Default::default()
    }
    .insert(env.db.as_ref())
    .await
    .expect("insert wal row");

    env.wal_manager
        .replay_issue(wal_row.id, Arc::clone(&env.storage_hub))
        .await
        .expect("replay protected move wal");

    assert!(
        storage
            .exists("/private/moved.txt")
            .await
            .expect("moved file should exist after replay")
    );
    let (bytes, _) = storage
        .read("/private/moved.txt")
        .await
        .expect("read repaired file");
    assert_eq!(bytes, Bytes::from_static(b"hello protected move"));
}

#[tokio::test]
async fn protected_same_domain_copy_failure_rolls_back_partial_state() {
    let env = create_test_env("obfuscate", "user-protected-copy-rollback").await;
    let storage = env
        .service
        .get_storage_for_user(&env.context)
        .await
        .expect("get storage");
    storage.create_dir("/private").await.expect("create dir");
    env.service
        .enable_user_protected_storage(&env.context, "/private")
        .await
        .expect("enable protected subdir");
    storage
        .create_dir("/private/src")
        .await
        .expect("create src dir");
    storage
        .write("/private/src/a.txt", Bytes::from_static(b"first"))
        .await
        .expect("write first file");
    storage
        .write("/private/src/b.txt", Bytes::from_static(b"second"))
        .await
        .expect("write second file");

    let index_service = yh_filemanager_vfs_storage_hub::business::services::FileIndexService::new(
        Arc::clone(&env.db),
    );
    let first_meta = index_service
        .get_file_metadata("user-protected-copy-rollback", "/private/src/a.txt")
        .await
        .expect("query first metadata")
        .expect("first metadata");
    let second_meta = index_service
        .get_file_metadata("user-protected-copy-rollback", "/private/src/b.txt")
        .await
        .expect("query second metadata")
        .expect("second metadata");

    if let Some(backend_key) = second_meta.backend_key.as_deref() {
        env.service
            .storage_hub
            .route_for_user(env.db.as_ref(), "user-protected-copy-rollback", "100")
            .await
            .expect("route pool")
            .delete(backend_key)
            .await
            .expect("remove second backend blob to trigger copy failure");
    }

    let err = storage
        .copy_file("/private/src", "/private/dst")
        .await
        .expect_err("protected copy should fail after backend corruption");
    let err_text = err.to_string();
    assert!(
        !err_text.is_empty(),
        "copy failure should expose an error message"
    );

    assert!(
        !storage
            .exists("/private/dst")
            .await
            .expect("dst dir should not remain after rollback")
    );
    let repaired_first = index_service
        .get_file_metadata("user-protected-copy-rollback", "/private/dst/a.txt")
        .await
        .expect("query rolled back first target");
    assert!(
        repaired_first.is_none(),
        "target metadata should be rolled back"
    );
    let repaired_second = index_service
        .get_file_metadata("user-protected-copy-rollback", "/private/dst/b.txt")
        .await
        .expect("query rolled back second target");
    assert!(
        repaired_second.is_none(),
        "target metadata should be rolled back"
    );

    let first_backend = first_meta.backend_key.expect("first backend key");
    let second_backend = second_meta.backend_key.expect("second backend key");
    let pool = env
        .service
        .storage_hub
        .route_for_user(env.db.as_ref(), "user-protected-copy-rollback", "100")
        .await
        .expect("route pool");
    assert!(
        pool.exists(&first_backend)
            .await
            .expect("first backend exists")
    );
    assert!(
        !pool
            .exists(&second_backend)
            .await
            .expect("second backend removed")
    );
}
