use std::path::{Path, PathBuf};

pub struct TestConfig {
    pub temp_dir: PathBuf,
    pub db_dsn: String,
}

impl Default for TestConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl TestConfig {
    pub fn new() -> Self {
        let temp_dir = std::env::temp_dir().join(format!("fileuni-test-{}", uuid::Uuid::now_v7()));
        if let Err(e) = std::fs::create_dir_all(&temp_dir) {
            panic!("Failed to create temp directory: {e}");
        }
        Self {
            temp_dir,
            db_dsn: "sqlite::memory:".to_string(),
        }
    }

    pub fn cleanup(&self) {
        if self.temp_dir.exists() {
            let _ = std::fs::remove_dir_all(&self.temp_dir);
        }
    }
}

impl Drop for TestConfig {
    fn drop(&mut self) {
        self.cleanup();
    }
}

pub fn create_temp_file(dir: &Path, name: &str, content: &[u8]) -> PathBuf {
    let file_path = dir.join(name);
    if let Err(e) = std::fs::write(&file_path, content) {
        panic!("Failed to write temp file: {e}");
    }
    file_path
}

pub fn create_temp_dir(dir: &Path, name: &str) -> PathBuf {
    let dir_path = dir.join(name);
    if let Err(e) = std::fs::create_dir_all(&dir_path) {
        panic!("Failed to create temp directory: {e}");
    }
    dir_path
}

pub async fn with_timeout<F, T>(
    duration: std::time::Duration,
    future: F,
) -> Result<T, tokio::time::error::Elapsed>
where
    F: std::future::Future<Output = T>,
{
    tokio::time::timeout(duration, future).await
}

pub async fn retry<F, T, E>(
    mut attempts: u32,
    delay: std::time::Duration,
    mut operation: F,
) -> Result<T, E>
where
    F: FnMut() -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, E>> + Send>>,
{
    loop {
        match operation().await {
            Ok(result) => return Ok(result),
            Err(_) if attempts > 1 => {
                attempts -= 1;
                tokio::time::sleep(delay).await;
            }
            Err(e) => return Err(e),
        }
    }
}

pub mod assertions {
    use std::time::Duration;

    pub async fn assert_completes_within<F>(
        duration: Duration,
        future: F,
    ) -> Result<F::Output, tokio::time::error::Elapsed>
    where
        F: std::future::Future,
    {
        tokio::time::timeout(duration, future).await
    }

    pub fn assert_approx_eq(a: f64, b: f64, epsilon: f64) {
        assert!(
            (a - b).abs() < epsilon,
            "Values {} and {} are not approximately equal (epsilon: {})",
            a,
            b,
            epsilon
        );
    }
}
