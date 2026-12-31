use crate::admin_handlers;
use crate::config::FileManagerConfigManager;
use crate::handlers::{
    archive, batch, compress, download, favorite, file, integration, media_playback, mounts,
    preview, s3_auth, search, share, ssh_keys, system, telegram, thumbnail, upload,
};
use crate::services::FileManagerService;
use axum::{
    Router, middleware,
    routing::{delete, get, post, put},
};
use std::sync::Arc;
use yh_api_middlewares::jwt_auth::jwt_auth_middleware;

pub async fn create_router(
    file_manager_service: Arc<FileManagerService>,
    _config_manager: Arc<FileManagerConfigManager>,
) -> Router {
    let wal_manager = Arc::clone(&file_manager_service.wal_manager);

    let public_router = Router::new()
        .route(
            "/get-content",
            get(download::get_content).head(download::get_content),
        )
        .route("/compress-download", get(download::compress_download))
        .route("/archive/extract-file", get(archive::download_archive_item))
        .route("/public/share/{id}", get(share::get_public_share))
        .route("/public/share/{id}/content", get(share::get_share_content))
        .route("/public/share/{id}/list", get(share::list_share_contents))
        .route(
            "/public/share/{id}/upload-raw",
            post(share::upload_share_raw_stream),
        )
        .route(
            "/public/share/{id}/content",
            put(share::update_share_raw_stream),
        )
        .route(
            "/public/share/{id}/entry",
            delete(share::delete_share_entry),
        )
        .route("/public/direct/{id}", get(share::get_share_direct_root))
        .route("/public/direct/{id}/", get(share::get_share_direct_root))
        .route("/public/direct/{id}/{*path}", get(share::get_share_direct))
        .route("/thumbnail", get(thumbnail::get_thumbnail))
        .route(
            "/web-media/hls/{session_id}/{*asset}",
            get(media_playback::get_web_video_hls_asset),
        )

        .route(
            "/wopi/files/{*id}",
            get(integration::wopi::handle_wopi_request)
                .post(integration::wopi::handle_wopi_request),
        );

    let protected_router = Router::new()
        .route(
            "/admin/file-manager/wal/terminate",
            post(system::terminate_wal),
        )
        .route(
            "/admin/file-manager/wal/issues",
            get(system::list_wal_issues),
        )
        .route(
            "/admin/file-manager/wal/export",
            get(system::export_wal_records),
        )
        .route(
            "/admin/file-manager/wal/{id}/diagnostics",
            get(system::diagnose_wal_issue),
        )
        .route(
            "/admin/file-manager/wal/{id}/replay",
            post(system::replay_wal_issue),
        )
        .route(
            "/admin/file-manager/wal/{id}/mark-handled",
            post(system::mark_wal_issue_handled),
        )
        .route(
            "/admin/file-manager/wal/replay-batch",
            post(system::replay_wal_issue_batch),
        )
        .route(
            "/admin/file-manager/wal/mark-handled-batch",
            post(system::mark_wal_issue_handled_batch),
        )
        .route(
            "/admin/file-manager/performance/vfs-snapshot",
            get(system::get_vfs_performance_snapshot),
        )
        .route(
            "/admin/file-manager/trash/cleanup-now",
            post(system::cleanup_trash_now),
        )
        .route(
            "/admin/file-manager/task/{id}",
            get(system::get_task_status),
        )
        .route(
            "/admin/file-manager/task/{id}/statistics",
            get(system::get_batch_statistics),
        )
        .route(
            "/admin/file-manager/task/{id}/export",
            get(system::export_batch_report),
        )
        .route(
            "/admin/file-manager/task/{id}/continue",
            post(system::continue_batch_operation),
        )
        .route("/task/{id}", get(system::get_task_status))
        .route("/task/{id}/events", get(system::watch_task_events))
        .route("/task/{id}/statistics", get(system::get_batch_statistics))
        .route("/task/{id}/export", get(system::export_batch_report))
        .route(
            "/admin/storage-stats",
            get(admin_handlers::get_storage_stats),
        )
        .route("/admin/user-dirs", get(admin_handlers::get_all_user_dirs))
        .route(
            "/admin/full-index-sync",
            post(admin_handlers::full_index_recalibration),
        )
        .route(
            "/admin/index-sync/{user_id}",
            post(admin_handlers::admin_sync_index_for_user),
        )
        .route(
            "/admin/index-rebuild/{user_id}",
            post(admin_handlers::admin_rebuild_index_for_user),
        )
        .route(
            "/admin/quota/recalibrate",
            post(admin_handlers::recalibrate_all_quotas),
        )
        .route(
            "/admin/recalibrate/{user_id}",
            post(admin_handlers::recalibrate_storage_usage),
        )
        .route(
            "/admin/user-settings/{user_id}",
            get(admin_handlers::get_user_file_settings)
                .put(admin_handlers::update_user_file_settings),
        )
        .route(
            "/admin/maintenance/status",
            get(admin_handlers::get_maintenance_status),
        )
        .route(
            "/admin/maintenance/locked-users",
            get(admin_handlers::get_locked_users),
        )
        .route("/admin/mounts", get(mounts::admin_list_mounts))
        .route("/admin/mounts/{user_id}", post(mounts::admin_create_mount))
        .route(
            "/admin/mounts/{user_id}/{mount_id}",
            put(mounts::admin_update_mount).delete(mounts::admin_delete_mount),
        )
        .route(
            "/admin/mounts/{user_id}/{mount_id}/sync",
            post(mounts::admin_sync_mount),
        )
        .route("/admin/telegram/status", get(telegram::telegram_status))
        .route(
            "/admin/telegram/login/phone",
            post(telegram::telegram_login_phone),
        )
        .route(
            "/admin/telegram/login/code",
            post(telegram::telegram_login_code),
        )
        .route(
            "/admin/telegram/login/password",
            post(telegram::telegram_login_password),
        )
        .route(
            "/admin/telegram/rebuild-index",
            post(telegram::telegram_rebuild_index),
        )
        .route(
            "/admin/thumbnail/clear-all",
            post(thumbnail::clear_thumbnail_cache_all_users),
        )
        .route("/shares/create", post(share::create_share))
        .route("/shares/my", get(share::list_my_shares))
        .route("/shares/clear-all", post(share::clear_all_shares))
        .route(
            "/shares/{id}",
            delete(share::delete_share).patch(share::update_share),
        )
        .route("/favorites/list", get(favorite::list_favorites))
        .route("/favorites/add", post(favorite::add_favorite))
        .route("/favorites/remove", post(favorite::remove_favorite))
        .route("/favorites/set-color", post(favorite::set_favorite_color))
        .route("/favorites/clear-all", post(file::clear_favorites))
        .route(
            "/favorites/clear-invalid",
            post(file::clear_invalid_favorites),
        )
        .route("/recycle-bin/list", get(file::list_recycle_bin))
        .route("/recycle-bin/clear-all", post(file::clear_recycle_bin))
        .route("/recycle-bin/restore", post(file::restore_recycle_item))
        .route(
            "/recycle-bin/delete-permanent",
            post(file::delete_recycle_items_permanent),
        )
        .route("/storage-stats", get(file::get_my_storage_stats))
        .route(
            "/mounts",
            get(mounts::list_mounts).post(mounts::create_mount),
        )
        .route(
            "/mounts/{mount_id}",
            put(mounts::update_mount).delete(mounts::delete_mount),
        )
        .route("/mounts/{mount_id}/sync", post(mounts::sync_mount))
        .route("/list", get(file::list_files))
        .route("/stat", get(file::get_file_stat))
        .route("/sync-index", post(file::manual_sync_index))
        .route("/create", post(file::create_file))
        .route("/create-dir", post(file::create_directory))
        .route("/delete", delete(file::delete_file))
        .route("/upload-raw", post(upload::upload_raw_stream))
        .route("/content", put(file::update_file_content))
        .route(
            "/get-file-download-token",
            get(download::get_file_download_token),
        )
        .route(
            "/web-playback/video",
            get(media_playback::get_web_video_playback_entry),
        )
        .route("/rename", post(file::rename_file))
        .route("/copy", post(file::copy_file))
        .route("/move", post(file::move_file))
        .route("/migrate-storage", post(file::migrate_file_storage))
        .route("/search", get(search::search_files))

        .route(
            "/integration/apps",
            get(integration::apps::get_available_apps),
        )
        .route(
            "/integration/wopi/host",
            get(integration::wopi::get_wopi_host),
        )
        .route("/integration/wopi/open", get(integration::wopi::wopi_open))
        .route("/preview/latex", post(preview::preview_latex))
        .route("/thumbnail/status", get(thumbnail::get_thumbnail_status))
        .route(
            "/thumbnail/disable",
            post(thumbnail::set_thumbnail_disabled),
        )
        .route("/thumbnail/clear", post(thumbnail::clear_thumbnail_cache))
        .route("/batch-delete", post(batch::batch_delete))
        .route(
            "/batch-delete-permanent",
            post(file::delete_files_permanent_direct),
        )
        .route("/batch-move", post(batch::batch_move))
        .route("/batch-copy", post(batch::batch_copy))
        .route("/batch-compress", post(batch::batch_compress))
        .route("/batch-compress-all", post(batch::batch_compress_all))
        .route("/batch-decompress", post(batch::batch_decompress))
        .route("/video-compress", post(batch::video_compress))
        .route("/compress", post(compress::compress_file))
        .route("/decompress", post(compress::decompress_file))
        .route(
            "/delete-permanent",
            post(file::delete_file_permanent_direct),
        )
        .route("/archive/list", get(archive::list_archive))
        .route(
            "/ssh-key",
            get(ssh_keys::get_ssh_key)
                .post(ssh_keys::set_ssh_key)
                .delete(ssh_keys::delete_ssh_key),
        )
        .route("/s3-keys", get(s3_auth::get_s3_keys))
        .route("/s3-keys/regenerate", post(s3_auth::regenerate_s3_keys))
        .route(
            "/user-settings",
            get(file::get_user_file_settings).put(file::update_user_file_settings),
        )
        .route(
            "/protected-storage/status",
            get(file::get_user_protected_storage_status),
        )
        .route(
            "/protected-storage/enable",
            post(file::enable_user_protected_storage),
        )
        .layer(middleware::from_fn(jwt_auth_middleware));
    public_router
        .merge(protected_router)
        .layer(axum::Extension(wal_manager))
        .layer(axum::Extension(file_manager_service.to_owned()))
        .with_state(file_manager_service)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{
        ExternalAppsConfig, FileManagerApiConfig, FileManagerAppConfig, LatexPreviewConfig,
        PreviewSizeLimits, SearchConfig, init_file_manager_config,
    };
    use crate::get_file_manager_config_manager;
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use once_cell::sync::Lazy;
    use sea_orm::{ConnectionTrait, Database};
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use tokio::sync::Mutex;
    use tower::ServiceExt;
    use yh_api_middlewares::jwt_auth::{Claims, JwtAuthMiddleware, JwtConfig};
    use yh_filemanager_vfs_storage_hub::config::{
        VfsBatchOperationConfig, VfsConnectorConfig, VfsExternalToolConfig, VfsFileCompressConfig,
        VfsFileIndexConfig, VfsFileShareConfig, VfsMaintenanceConfig,
        VfsMediaHardwareAccelerationConfig, VfsMediaTranscodingConfig,
        VfsMediaTranscodingVideoConfig, VfsPolicyConfig, VfsPoolConfig, VfsProtectedStorageConfig,
        VfsProtectedStorageEncryptConfig, VfsProtectedStorageObfuscationConfig, VfsReadCacheConfig,
        VfsStorageHubConfig, VfsTempFileConfig, VfsThumbnailConfig, VfsThumbnailDocConfig,
        VfsThumbnailImageConfig, VfsThumbnailToolConfig, VfsThumbnailVideoConfig,
        VfsWriteCacheConfig,
    };
    use yh_filemanager_vfs_storage_hub::vfs::wal::VfsWalManager;
    use yh_filemanager_vfs_storage_hub::{init_vfs_hub_config_manager, init_vfs_tables};
    use yh_user_center::models::roles;

    static TEST_LOCK: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));

    fn test_runtime_root() -> PathBuf {
        std::env::temp_dir().join("fileuni-file-api-router-tests")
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

    fn build_vfs_config(temp_root: &Path) -> VfsStorageHubConfig {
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
                role_id: Some("0".into()),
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
                flush_concurrency: Some(1),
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
                max_concurrent_refresh: Some(1),
                max_concurrent_refresh_low_memory: Some(1),
                max_concurrent_refresh_throughput: Some(1),
                max_files_per_refresh: Some(100),
                max_files_per_refresh_low_memory: Some(100),
                max_files_per_refresh_throughput: Some(100),
                refresh_timeout: Some(60),
                refresh_trigger_filename: Some(".refresh".into()),
                enable_partition: Some(false),
                partition_count: Some(1),
                admin_consistency_check_batch_size: Some(10),
                admin_consistency_check_timeout: Some(60),
            }),
            thumbnail: Some(VfsThumbnailConfig {
                enabled: Some(false),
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
                    ffmpeg_path: Some("ffmpeg".into()),
                    libreoffice_path: Some("soffice".into()),
                    blender_path: Some("blender".into()),
                }),
                image: Some(VfsThumbnailImageConfig {
                    enabled: Some(true),
                    small_skip_mb: Some(1),
                    max_size_mb: Some(20),
                    imagemagick_max_mb: Some(20),
                    timeout_secs: Some(10),
                    backend: Some("builtin".into()),
                }),
                video: Some(VfsThumbnailVideoConfig {
                    enabled: Some(false),
                    max_size_mb: Some(100),
                    imagemagick_max_mb: Some(0),
                    timeout_secs: Some(10),
                    seek_mode: Some("auto".into()),
                    seek_seconds: Some(1),
                    seek_ratio: Some(0.3),
                }),
                pdf: Some(VfsThumbnailDocConfig {
                    enabled: Some(false),
                    max_size_mb: Some(20),
                    imagemagick_max_mb: Some(20),
                    timeout_secs: Some(10),
                    max_chars: Some(1000),
                }),
                office: Some(VfsThumbnailDocConfig {
                    enabled: Some(false),
                    max_size_mb: Some(20),
                    imagemagick_max_mb: Some(20),
                    timeout_secs: Some(10),
                    max_chars: Some(1000),
                }),
                text: Some(VfsThumbnailDocConfig {
                    enabled: Some(false),
                    max_size_mb: Some(20),
                    imagemagick_max_mb: Some(20),
                    timeout_secs: Some(10),
                    max_chars: Some(1000),
                }),
                model3d: Some(VfsThumbnailDocConfig {
                    enabled: Some(false),
                    max_size_mb: Some(20),
                    imagemagick_max_mb: Some(20),
                    timeout_secs: Some(10),
                    max_chars: Some(1000),
                }),
            }),
            maintenance: Some(VfsMaintenanceConfig {
                s3_multipart_cleanup_enabled: Some(false),
                s3_multipart_grace_period_secs: Some(3600),
            }),
            media_transcoding: Some(VfsMediaTranscodingConfig {
                enabled: Some(false),
                cache_dir: Some(temp_root.join("media-cache").display().to_string()),
                cleanup_ttl_secs: Some(1800),
                timeout_secs: Some(600),
                max_concurrent_tasks: Some(1),
                max_concurrent_tasks_low_memory: Some(1),
                max_concurrent_tasks_throughput: Some(1),
                allow_software_fallback: Some(true),
                video: Some(VfsMediaTranscodingVideoConfig {
                    enabled: Some(false),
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
                    allow_fallback_to_software: Some(true),
                    device: Some("/dev/dri/renderD128".into()),
                }),
            }),
            protected_storage: Some(VfsProtectedStorageConfig {
                global_mode: Some("disabled".into()),
                encrypt: Some(VfsProtectedStorageEncryptConfig {
                    cipher: Some("aes-256-ctr".into()),
                    wrap_key: Some("VERY_SECURE_PROTECTED_STORAGE_WRAP_KEY".into()),
                }),
                obfuscation: Some(VfsProtectedStorageObfuscationConfig {
                    block_size_kib: Some(256),
                    prng: Some("xorshift".into()),
                    workers: Some(0),
                }),
            }),
        }
    }

    fn build_file_manager_api_config() -> FileManagerApiConfig {
        FileManagerApiConfig {
            file_download_token_key: Some("CHANGE_ME_TO_A_SECURE_STRING_32_BYTES".to_string()),
            file_download_token_expire_minutes: Some(60),
            down_token_max_use: Some(100),
            enable_markdown_vditor: Some(true),
            webapi_upload_max_file_size: Some(1024),
            preview_size_limits: Some(PreviewSizeLimits {
                default_mb: Some(10),
                text_mb: Some(5),
                markdown_mb: Some(5),
                pdf_mb: Some(50),
                image_mb: Some(20),
                tex_mb: Some(10),
                office_mb: Some(50),
            }),
            latex_preview: Some(LatexPreviewConfig {
                mode: Some("latexjs".into()),
                enable_latexmk: Some(false),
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
        }
    }

    async fn write_test_config(config_path: &Path) {
        let vfs_value = serde_json::to_value(
            &yh_filemanager_vfs_storage_hub::config::VfsStorageHubAppConfig {
                vfs_storage_hub: build_vfs_config(config_path.parent().expect("config parent")),
            },
        )
        .expect("serialize vfs config");
        let file_manager_value = serde_json::to_value(&FileManagerAppConfig {
            file_manager_api: build_file_manager_api_config(),
            external_apps: ExternalAppsConfig {
                enabled: Some(false),
                wopi_enabled: Some(false),
                microsoft_viewer_enabled: Some(false),
                google_viewer_enabled: Some(false),
                wopi_discovery_url: Some("https://example.com/hosting/discovery".into()),
                wopi_allowed_hosts: Some(Vec::new()),
            },
        })
        .expect("serialize file manager config");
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
        let serialized =
            yh_config_infra::format::serialize_yaml(&merged).expect("serialize test config");
        std::fs::write(config_path, serialized).expect("write config");
        yh_config_infra::core_crate_config::init_core_config(
            config_path.to_str().expect("config path"),
        )
        .await
        .expect("init core config");
        init_vfs_hub_config_manager(config_path.to_str().expect("config path"))
            .await
            .expect("init vfs config");
    }

    #[tokio::test]
    async fn wal_issue_route_uses_injected_wal_manager_extension() {
        let _guard = TEST_LOCK.lock().await;
        let temp_root = test_runtime_root().join(uuid::Uuid::now_v7().to_string());
        std::fs::create_dir_all(temp_root.join("vfs-root")).expect("create vfs root");
        let config_path = temp_root.join("test-config.yml");
        write_test_config(&config_path).await;
        let _ = init_file_manager_config(config_path.to_str().expect("config path")).await;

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
        init_vfs_tables(&db).await.expect("init vfs tables");

        let wal_manager = Arc::new(VfsWalManager::new(Arc::clone(&db)));
        wal_manager.init_tables().await.expect("init wal tables");
        let router = Router::new()
            .route(
                "/admin/file-manager/wal/issues",
                get(crate::handlers::system::list_wal_issues),
            )
            .layer(middleware::from_fn(jwt_auth_middleware))
            .layer(axum::Extension(Arc::clone(&wal_manager)))
            .layer(axum::Extension(Arc::new(JwtConfig::default())));

        let now = chrono::Utc::now().timestamp();
        let claims = Claims {
            sub: Arc::from("admin-user"),
            client_id: Arc::from("test-client"),
            sid: Arc::from("test-session"),
            role_id: 0,
            username: Arc::from("admin"),
            status: Arc::from("active"),
            typ: Arc::from("access"),
            iat: now,
            exp: now + 3600,
        };
        let token = JwtAuthMiddleware::new(JwtConfig::default())
            .generate_token(&claims, false)
            .expect("generate token");

        let response = router
            .oneshot(
                Request::builder()
                    .uri("/admin/file-manager/wal/issues?page=1&page_size=10&scope=issues&status=all")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::empty())
                    .expect("build request"),
            )
            .await
            .expect("execute request");

        assert_ne!(
            response.status(),
            StatusCode::INTERNAL_SERVER_ERROR,
            "router should inject wal manager extension for WAL handlers"
        );
        assert_eq!(response.status(), StatusCode::OK);
    }

    async fn build_search_test_router() -> Router {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let temp_root = test_runtime_root().join(uuid::Uuid::now_v7().to_string());
        std::fs::create_dir_all(temp_root.join("vfs-root")).expect("create vfs root");
        let config_path = temp_root.join("test-config.yml");
        write_test_config(&config_path).await;
        let _ = init_file_manager_config(config_path.to_str().expect("config path")).await;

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
        init_vfs_tables(&db).await.expect("init vfs tables");

        let journal_logger = Arc::new(yh_journal_log::JournalLogger::with_perf_config(
            Arc::clone(&db),
            8,
            20,
        ));
        journal_logger
            .init_tables()
            .await
            .expect("init journal tables");
        let wal_manager = Arc::new(VfsWalManager::new(Arc::clone(&db)));
        wal_manager.init_tables().await.expect("init wal tables");

        let hub_config = yh_filemanager_vfs_storage_hub::get_vfs_hub_config().await;
        let mut hub =
            yh_filemanager_vfs_storage_hub::VfsStorageHub::new(hub_config, Arc::clone(&db))
                .await
                .expect("create storage hub");
        hub.set_wal_manager(Arc::clone(&wal_manager));
        let hub = Arc::new(hub);

        let service = crate::builder::create_file_manager_service_with_hub(
            Arc::clone(&db),
            Arc::clone(&hub),
            Arc::clone(&journal_logger),
            Arc::clone(&wal_manager),
            config_path.to_str().expect("config path"),
        );
        let cfg_manager = get_file_manager_config_manager().expect("file manager config manager");
        create_router(service, cfg_manager)
            .await
            .layer(axum::Extension(Arc::new(JwtConfig::default())))
    }

    fn bearer_token() -> String {
        let now = chrono::Utc::now().timestamp();
        let claims = Claims {
            sub: Arc::from("search-user"),
            client_id: Arc::from("test-client"),
            sid: Arc::from("test-session"),
            role_id: 100,
            username: Arc::from("tester"),
            status: Arc::from("active"),
            typ: Arc::from("access"),
            iat: now,
            exp: now + 3600,
        };
        let token = JwtAuthMiddleware::new(JwtConfig::default())
            .generate_token(&claims, false)
            .expect("generate token");
        format!("Bearer {token}")
    }

    #[tokio::test]
    async fn search_route_rejects_short_keyword() {
        let _guard = TEST_LOCK.lock().await;
        let router = build_search_test_router().await;
        let response = router
            .oneshot(
                Request::builder()
                    .uri("/search?keyword=a&page=1&page_size=20")
                    .header(header::AUTHORIZATION, bearer_token())
                    .body(Body::empty())
                    .expect("build request"),
            )
            .await
            .expect("execute request");
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
}
