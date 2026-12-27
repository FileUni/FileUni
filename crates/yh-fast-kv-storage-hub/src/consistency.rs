use std::future::Future;
use yh_console_log::yhlog;

pub async fn write_through<T, DBFn, DBFut, CacheFn, CacheFut>(
    operation_name: &str,
    db_op: DBFn,
    cache_op: CacheFn,
) -> Result<T, Box<dyn std::error::Error + Send + Sync>>
where
    DBFn: FnOnce() -> DBFut,
    DBFut: Future<Output = Result<T, Box<dyn std::error::Error + Send + Sync>>>,
    CacheFn: Fn() -> CacheFut + Send + Sync + 'static,
    CacheFut: Future<Output = Result<(), Box<dyn std::error::Error + Send + Sync>>> + Send,
{
    let result = db_op().await?;
    if let Err(e) = cache_op().await {
        yhlog(
            "warn",
            &format!(
                "[Consistency] Initial cache update failed for '{}': {}. Starting background retries.",
                operation_name, e
            ),
        );

        let op_name = operation_name.to_string();
        tokio::spawn(async move {
            let mut attempts = 0;
            let max_attempts = 3;
            let mut delay = std::time::Duration::from_secs(1);
            while attempts < max_attempts {
                tokio::time::sleep(delay).await;
                attempts += 1;
                match cache_op().await {
                    Ok(_) => {
                        yhlog(
                            "info",
                            &format!(
                                "[Consistency] Background retry successful for '{}' on attempt {}.",
                                op_name, attempts
                            ),
                        );
                        return;
                    }
                    Err(e) => {
                        yhlog(
                            "warn",
                            &format!(
                                "[Consistency] Background retry failed for '{}' (attempt {}/{}): {}",
                                op_name, attempts, max_attempts, e
                            ),
                        );
                        delay *= 2;
                    }
                }
            }
            yhlog(
                "error",
                &format!(
                    "[Consistency] Background retry exhausted for '{}' after {} attempts.",
                    op_name, max_attempts
                ),
            );
        });
    }
    Ok(result)
}


pub async fn cache_evict<T, DBFn, DBFut, CacheFn, CacheFut>(
    operation_name: &str,
    db_op: DBFn,
    cache_op: CacheFn,
) -> Result<T, Box<dyn std::error::Error + Send + Sync>>
where
    DBFn: FnOnce() -> DBFut,
    DBFut: Future<Output = Result<T, Box<dyn std::error::Error + Send + Sync>>>,
    CacheFn: Fn() -> CacheFut + Send + Sync + 'static,
    CacheFut: Future<Output = Result<(), Box<dyn std::error::Error + Send + Sync>>> + Send,
{
    write_through(operation_name, db_op, cache_op).await
}
