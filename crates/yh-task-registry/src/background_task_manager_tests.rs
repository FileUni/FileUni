use std::sync::Arc;
use std::time::Duration;

use sea_orm::{ActiveModelTrait, ColumnTrait, Database, EntityTrait, QueryFilter, Set};

use crate::background_task_manager::{BackgroundTaskManager, types::TaskQueryRequest};
use crate::batch_log_entity;
use crate::config::{TaskJobConfig, TaskRegistryAppConfig};

struct LocalTestConfig {
    db_dsn: String,
}

impl LocalTestConfig {
    fn new() -> Self {
        Self {
            db_dsn: "sqlite::memory:".to_string(),
        }
    }
}

async fn with_timeout<F, T>(duration: Duration, future: F) -> Result<T, tokio::time::error::Elapsed>
where
    F: std::future::Future<Output = T>,
{
    tokio::time::timeout(duration, future).await
}

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    assert!(result.is_ok(), "{} should succeed", context);
    let Ok(v) = result else {
        unreachable!("checked is_ok")
    };
    v
}

async fn setup_manager() -> (BackgroundTaskManager, LocalTestConfig) {
    let test_config = LocalTestConfig::new();
    let db = must_ok(
        Database::connect(&test_config.db_dsn).await,
        "connect test db",
    );
    let manager = must_ok(
        BackgroundTaskManager::new(Arc::new(db)).await,
        "create task manager",
    );
    must_ok(manager.init_tables().await, "init task tables");
    (manager, test_config)
}

#[tokio::test]
async fn create_update_and_query_tasks() {
    must_ok(
        with_timeout(Duration::from_secs(10), async {
            let (manager, _cfg) = setup_manager().await;

            let id_1 = must_ok(
                manager
                    .create_task(
                        "user-a",
                        "batch_move",
                        serde_json::json!({"src_paths": ["/a"]}),
                    )
                    .await,
                "create task 1",
            );
            let _id_2 = must_ok(
                manager
                    .create_task(
                        "user-b",
                        "batch_delete",
                        serde_json::json!({"paths": ["/b"]}),
                    )
                    .await,
                "create task 2",
            );

            must_ok(
                manager.update_progress(id_1, 42, Some("running")).await,
                "update progress",
            );
            let task_opt = must_ok(manager.get_task(id_1).await, "load task");
            assert!(task_opt.is_some(), "task should exist");
            let Some(task) = task_opt else {
                unreachable!("checked is_some")
            };
            assert_eq!(task.progress, 42);
            assert_eq!(task.status, "running");

            let (tasks, total) = must_ok(
                manager
                    .query_tasks(TaskQueryRequest {
                        user_id: Some("user-a".to_string()),
                        task_type: Some("batch_move".to_string()),
                        status: Some("running".to_string()),
                        page: 1,
                        page_size: 10,
                    })
                    .await,
                "query tasks",
            );
            assert_eq!(total, 1);
            assert_eq!(tasks.len(), 1);
            let first_task_opt = tasks.first();
            assert!(first_task_opt.is_some(), "query should return one task");
            let Some(first_task) = first_task_opt else {
                unreachable!("checked is_some")
            };
            assert_eq!(first_task.id, id_1);
        })
        .await,
        "test timed out",
    );
}

#[tokio::test]
async fn cancel_active_task_marks_it_failed() {
    must_ok(
        with_timeout(Duration::from_secs(10), async {
            let (manager, _cfg) = setup_manager().await;
            let (id, _token) = must_ok(
                manager
                    .create_task_cancelable(
                        "user-a",
                        "batch_copy",
                        serde_json::json!({"src_paths": ["/a"]}),
                    )
                    .await,
                "create cancelable task",
            );

            let cancelled = must_ok(manager.cancel_task(id).await, "cancel task");
            assert!(cancelled);

            let task_opt = must_ok(manager.get_task(id).await, "load task");
            assert!(task_opt.is_some(), "task should exist");
            let Some(task) = task_opt else {
                unreachable!("checked is_some")
            };
            assert_eq!(task.status, "failed");
            assert_eq!(task.message.as_deref(), Some("Task cancelled by user"));
        })
        .await,
        "test timed out",
    );
}

#[tokio::test]
async fn interrupted_recovery_marks_running_and_pending() {
    must_ok(
        with_timeout(Duration::from_secs(10), async {
            let (manager, _cfg) = setup_manager().await;

            let pending_id = must_ok(
                manager
                    .create_task(
                        "user-a",
                        "batch_move",
                        serde_json::json!({"src_paths": ["/a"]}),
                    )
                    .await,
                "create pending task",
            );
            let running_id = must_ok(
                manager
                    .create_task(
                        "user-a",
                        "batch_copy",
                        serde_json::json!({"src_paths": ["/b"]}),
                    )
                    .await,
                "create running task",
            );
            must_ok(
                manager
                    .update_progress(running_id, 10, Some("running"))
                    .await,
                "set running",
            );

            let affected = must_ok(manager.handle_interrupted_tasks().await, "mark interrupted");
            assert_eq!(affected, 2);

            let pending_opt = must_ok(manager.get_task(pending_id).await, "load pending");
            assert!(pending_opt.is_some(), "pending task should exist");
            let Some(pending) = pending_opt else {
                unreachable!("checked is_some")
            };
            let running_opt = must_ok(manager.get_task(running_id).await, "load running");
            assert!(running_opt.is_some(), "running task should exist");
            let Some(running) = running_opt else {
                unreachable!("checked is_some")
            };
            assert_eq!(pending.status, "interrupted");
            assert_eq!(running.status, "interrupted");
        })
        .await,
        "test timed out",
    );
}

#[tokio::test]
async fn batch_statistics_and_scoped_access_are_correct() {
    must_ok(
        with_timeout(Duration::from_secs(10), async {
            let (manager, _cfg) = setup_manager().await;
            let task_id = must_ok(
                manager
                    .create_task(
                        "user-a",
                        "batch_delete",
                        serde_json::json!({"paths": ["/a", "/b", "/c"]}),
                    )
                    .await,
                "create task",
            );

            let now = chrono::Utc::now().into();
            let logs = [
                ("/a", "success", None, Some(100_i64), Some(10_i64)),
                ("/b", "failed", Some("boom"), Some(200_i64), Some(20_i64)),
                ("/c", "pending", None, Some(300_i64), None),
            ];

            for (file_path, status, error_message, file_size, execution_time_ms) in logs {
                must_ok(
                    batch_log_entity::ActiveModel {
                        id: Set(uuid::Uuid::now_v7()),
                        task_id: Set(task_id),
                        user_id: Set("user-a".to_string()),
                        operation_type: Set("delete".to_string()),
                        file_path: Set(file_path.to_string()),
                        target_path: Set(None),
                        status: Set(status.to_string()),
                        error_message: Set(error_message.map(ToString::to_string)),
                        file_size: Set(file_size),
                        execution_time_ms: Set(execution_time_ms),
                        created_at: Set(now),
                        updated_at: Set(now),
                    }
                    .insert(manager.get_db())
                    .await,
                    "insert batch log",
                );
            }

            let stats = must_ok(
                manager.get_batch_statistics_scoped(task_id, "user-a").await,
                "scoped stats",
            );
            assert_eq!(stats.total, 3);
            assert_eq!(stats.success, 1);
            assert_eq!(stats.failed, 1);
            assert_eq!(stats.pending, 1);
            assert_eq!(stats.total_size, 600);
            assert_eq!(stats.total_time_ms, 30);
            assert_eq!(stats.failed_items.len(), 1);
            let failed_first_opt = stats.failed_items.first();
            assert!(failed_first_opt.is_some(), "failed item should exist");
            let Some(failed_first) = failed_first_opt else {
                unreachable!("checked is_some")
            };
            assert_eq!(failed_first.file_path, "/b");

            let unauthorized = manager.get_batch_logs_scoped(task_id, "user-b").await;
            assert!(unauthorized.is_err());
        })
        .await,
        "test timed out",
    );
}

#[tokio::test]
async fn continue_batch_operation_retries_failed_items_only() {
    must_ok(
        with_timeout(Duration::from_secs(10), async {
            let (manager, _cfg) = setup_manager().await;
            let task_id = must_ok(
                manager
                    .create_task(
                        "user-a",
                        "batch_delete",
                        serde_json::json!({"paths": ["/ok", "/fail-1", "/fail-2"]}),
                    )
                    .await,
                "create task",
            );
            must_ok(
                manager
                    .update_task_full(task_id, 50, Some("failed"), Some("partial failure"))
                    .await,
                "set task failed",
            );

            let now = chrono::Utc::now().into();
            for (path, status) in [
                ("/ok", "success"),
                ("/fail-1", "failed"),
                ("/fail-2", "failed"),
            ] {
                must_ok(
                    batch_log_entity::ActiveModel {
                        id: Set(uuid::Uuid::now_v7()),
                        task_id: Set(task_id),
                        user_id: Set("user-a".to_string()),
                        operation_type: Set("delete".to_string()),
                        file_path: Set(path.to_string()),
                        target_path: Set(None),
                        status: Set(status.to_string()),
                        error_message: Set((status == "failed").then_some("failed".to_string())),
                        file_size: Set(None),
                        execution_time_ms: Set(None),
                        created_at: Set(now),
                        updated_at: Set(now),
                    }
                    .insert(manager.get_db())
                    .await,
                    "insert retry source log",
                );
            }

            let (new_task_id, retry_count) = must_ok(
                manager.continue_batch_operation(task_id).await,
                "continue batch operation",
            );
            assert_eq!(retry_count, 2);

            let new_task_opt = must_ok(manager.get_task(new_task_id).await, "load new task");
            assert!(new_task_opt.is_some(), "new task should exist");
            let Some(new_task) = new_task_opt else {
                unreachable!("checked is_some")
            };
            let payload: serde_json::Value =
                must_ok(serde_json::from_str(&new_task.payload), "parse payload");
            let retry_paths_opt = payload.get("paths").and_then(serde_json::Value::as_array);
            assert!(retry_paths_opt.is_some(), "payload paths should be array");
            let Some(retry_paths) = retry_paths_opt else {
                unreachable!("checked is_some")
            };
            assert_eq!(retry_paths.len(), 2);
            assert!(retry_paths.iter().any(|v| v == "/fail-1"));
            assert!(retry_paths.iter().any(|v| v == "/fail-2"));

            let copied_logs = must_ok(
                batch_log_entity::Entity::find()
                    .filter(batch_log_entity::Column::TaskId.eq(new_task_id))
                    .all(manager.get_db())
                    .await,
                "query copied logs",
            );
            assert_eq!(copied_logs.len(), 2);
            assert!(copied_logs.iter().all(|l| l.status == "pending"));
        })
        .await,
        "test timed out",
    );
}

#[tokio::test]
async fn continue_batch_operation_supports_legacy_compress_task_type() {
    must_ok(
        with_timeout(Duration::from_secs(10), async {
            let (manager, _cfg) = setup_manager().await;
            let task_id = must_ok(
                manager
                    .create_task(
                        "user-a",
                        "compress",
                        serde_json::json!({
                            "paths": ["/ok.txt", "/failed.txt"],
                            "archive_name": "/archive.zip",
                            "options": {
                                "format": "Zip",
                                "password": null,
                                "encrypt_filenames": false,
                                "compression_level": 5
                            },
                            "delete_source": false
                        }),
                    )
                    .await,
                "create legacy compress task",
            );
            must_ok(
                manager
                    .update_task_full(task_id, 50, Some("failed"), Some("partial failure"))
                    .await,
                "set task failed",
            );

            let now = chrono::Utc::now().into();
            must_ok(
                batch_log_entity::ActiveModel {
                    id: Set(uuid::Uuid::now_v7()),
                    task_id: Set(task_id),
                    user_id: Set("user-a".to_string()),
                    operation_type: Set("compress".to_string()),
                    file_path: Set("/failed.txt".to_string()),
                    target_path: Set(Some("/archive.zip".to_string())),
                    status: Set("failed".to_string()),
                    error_message: Set(Some("failed".to_string())),
                    file_size: Set(None),
                    execution_time_ms: Set(None),
                    created_at: Set(now),
                    updated_at: Set(now),
                }
                .insert(manager.get_db())
                .await,
                "insert retry source log",
            );

            let (new_task_id, retry_count) = must_ok(
                manager.continue_batch_operation(task_id).await,
                "continue legacy compress task",
            );
            assert_eq!(retry_count, 1);

            let new_task_opt = must_ok(manager.get_task(new_task_id).await, "load new task");
            assert!(new_task_opt.is_some(), "new task should exist");
            let Some(new_task) = new_task_opt else {
                unreachable!("checked is_some")
            };
            assert_eq!(new_task.task_type, "compress");

            let payload: serde_json::Value =
                must_ok(serde_json::from_str(&new_task.payload), "parse payload");
            let retry_paths_opt = payload.get("paths").and_then(serde_json::Value::as_array);
            assert!(retry_paths_opt.is_some(), "payload paths should be array");
            let Some(retry_paths) = retry_paths_opt else {
                unreachable!("checked is_some")
            };
            assert_eq!(retry_paths.len(), 1);
            assert_eq!(retry_paths[0], "/failed.txt");
        })
        .await,
        "test timed out",
    );
}

#[test]
fn task_config_validation_checks_required_and_cron_fields() {
    let missing_job = || TaskJobConfig {
        enabled: None,
        cron_expression: None,
    };
    let invalid_config = TaskRegistryAppConfig {
        task_registry: crate::config::TaskRegistryConfig {
            cache_ttl_cleanup: missing_job(),
            process_timeout_check: missing_job(),
            temp_cleanup: missing_job(),
            quota_calibration: missing_job(),
            file_index_sync: missing_job(),
            interrupted_task_checker: missing_job(),
            audit_log_pruning: missing_job(),
            s3_multipart_cleanup: missing_job(),
            database_health_check: missing_job(),
            share_cleanup: missing_job(),
            bloom_filter_warmup: missing_job(),
            bloom_filter_warmup_tuning: crate::config::BloomFilterWarmupTuningConfig {
                reserve_capacity: None,
                max_users_per_run: None,
                yield_every_users: None,
                sleep_ms_per_yield: None,
            },
            quota_calibration_tuning: crate::config::SequentialTaskLoopTuningConfig {
                max_users_per_run: None,
                yield_every_users: None,
                sleep_ms_per_user: None,
            },
            file_index_sync_tuning: crate::config::SequentialTaskLoopTuningConfig {
                max_users_per_run: None,
                yield_every_users: None,
                sleep_ms_per_user: None,
            },
            domain_ddns_sync_check: missing_job(),
            domain_acme_renewal_check: missing_job(),
            trash_cleanup: missing_job(),
            notification_cleanup: missing_job(),
            task_cleanup: missing_job(),
            system_backup: missing_job(),
            task_retention_days: None,
        },
    };

    let mut errors = Vec::new();
    invalid_config.validate(&mut errors);
    assert!(!errors.is_empty());

    let job = TaskJobConfig {
        enabled: Some(true),
        cron_expression: Some("0 */10 * * * *".into()),
    };
    let mut cron_errors = Vec::new();
    job.validate_cron_expression(&mut cron_errors, "cache_ttl_cleanup");
    assert!(cron_errors.is_empty());
}
