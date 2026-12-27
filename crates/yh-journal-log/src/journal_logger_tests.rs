#[cfg(test)]
mod journal_tests {
    use crate::JournalLogger;
    use sea_orm::Database;
    use std::sync::Arc;

    fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
        assert!(result.is_ok(), "{} should succeed", context);
        let Ok(v) = result else {
            unreachable!("checked is_ok")
        };
        v
    }

    #[tokio::test]
    async fn test_journal_type_detection() {
        let db = must_ok(Database::connect("sqlite::memory:").await, "connect db");
        let logger = JournalLogger::with_perf_config(Arc::new(db), 10, 100);
        must_ok(logger.init_tables().await, "init tables");
        logger
            .log_event_simple(
                "user1",
                "USER:LOGIN",
                "127.0.0.1",
                None::<String>,
                true,
                None::<String>,
            )
            .await;
        logger
            .log_event_simple(
                "user1",
                "SYSTEM:STARTUP",
                "system",
                None::<String>,
                true,
                None::<String>,
            )
            .await;
        logger
            .log_event_simple(
                "user1",
                "SECURITY:BLOCK",
                "127.0.0.1",
                None::<String>,
                true,
                None::<String>,
            )
            .await;
        logger
            .log_event_simple(
                "user1",
                "FILE:UPLOAD",
                "test.txt",
                None::<String>,
                true,
                None::<String>,
            )
            .await;
    }

    #[tokio::test]
    async fn test_journal_error_logging() {
        let db = must_ok(Database::connect("sqlite::memory:").await, "connect db");
        let logger = JournalLogger::with_perf_config(Arc::new(db), 10, 100);
        must_ok(logger.init_tables().await, "init tables");
        logger
            .log_event_simple(
                "user1",
                "FILE:DELETE",
                "/path/to/file.txt",
                None::<String>,
                false,
                Some(String::from("Permission denied")),
            )
            .await;
    }

    #[tokio::test]
    async fn test_journal_lifecycle() {
        let db = must_ok(Database::connect("sqlite::memory:").await, "connect db");
        let logger = JournalLogger::with_perf_config(Arc::new(db), 10, 100);
        must_ok(logger.init_tables().await, "init tables");

        let id = must_ok(
            logger
                .log_start_simple("user1", "FILE:BATCH_PROCESS", "/batch/", None::<String>)
                .await,
            "log_start_simple",
        );
        assert!(id > 0);

        must_ok(logger.log_finish(id, true, None).await, "log_finish");

        let id2 = must_ok(
            logger
                .log_start_simple("user1", "FILE:BATCH_PROCESS", "/batch2/", None::<String>)
                .await,
            "log_start_simple",
        );
        must_ok(
            logger
                .log_finish(id2, false, Some(String::from("Processing error")))
                .await,
            "log_finish",
        );
    }

    #[tokio::test]
    async fn test_journal_with_dst() {
        let db = must_ok(Database::connect("sqlite::memory:").await, "connect db");
        let logger = JournalLogger::with_perf_config(Arc::new(db), 10, 100);
        must_ok(logger.init_tables().await, "init tables");
        logger
            .log_event_simple(
                "user1",
                "FILE:MOVE",
                "/source/file.txt",
                Some("/dest/file.txt"),
                true,
                None::<String>,
            )
            .await;
    }

    #[tokio::test]
    async fn test_multiple_sequential_logs() {
        let db = must_ok(Database::connect("sqlite::memory:").await, "connect db");
        let logger = JournalLogger::with_perf_config(Arc::new(db), 10, 100);
        must_ok(logger.init_tables().await, "init tables");
        for i in 0..10 {
            logger
                .log_event_simple(
                    "user1",
                    format!("FILE:UPLOAD:{}", i),
                    format!("file{}.txt", i),
                    None::<String>,
                    true,
                    None::<String>,
                )
                .await;
        }
    }
}
