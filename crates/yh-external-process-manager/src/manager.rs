use anyhow::Result;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use yh_config_infra::ConfigDoc;
use yh_console_log::yhlog;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskPriority {
    High,
    Normal,
    Low,
}

#[derive(Debug, Clone, ConfigDoc)]
pub struct ProcessManagerConfig {
    #[config(
        desc_zh = "最大并发外部进程数",
        desc_en = "Maximum concurrent external processes",
        example = "4"
    )]
    pub max_concurrency: usize,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct ProcessManagerStatus {
    pub max_concurrency: usize,
    pub available_permits: usize,
    pub active_tasks: usize,
    pub total_tasks_executed: usize,
}

#[derive(Clone)]
pub struct ExternalProcessManager {
    semaphore: Arc<Semaphore>,
    max_concurrency: usize,
    active_tasks: Arc<AtomicUsize>,
    total_tasks: Arc<AtomicUsize>,
}

pub struct ExternalProcessPermit {
    _permit: OwnedSemaphorePermit,
    active_tasks: Arc<AtomicUsize>,
}

impl Drop for ExternalProcessPermit {
    fn drop(&mut self) {
        self.active_tasks.fetch_sub(1, Ordering::SeqCst);
    }
}

impl ExternalProcessManager {

    pub fn new(config: ProcessManagerConfig) -> Self {
        yhlog(
            "info",
            &format!(
                "Initializing ExternalProcessManager with max concurrency: {}",
                config.max_concurrency
            ),
        );
        Self {
            semaphore: Arc::new(Semaphore::new(config.max_concurrency)),
            max_concurrency: config.max_concurrency,
            active_tasks: Arc::new(AtomicUsize::new(0)),
            total_tasks: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub async fn run_with_permit<F, Fut, T>(&self, _priority: TaskPriority, f: F) -> Result<T>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<T>>,
    {
        let _permit = self.acquire_permit(_priority).await?;
        f().await
    }

    pub async fn acquire_permit(&self, _priority: TaskPriority) -> Result<ExternalProcessPermit> {
        self.total_tasks.fetch_add(1, Ordering::SeqCst);
        let permit = Arc::clone(&self.semaphore)
            .acquire_owned()
            .await
            .map_err(|e| anyhow::anyhow!("Failed to acquire process permit: {}", e))?;
        self.active_tasks.fetch_add(1, Ordering::SeqCst);
        Ok(ExternalProcessPermit {
            _permit: permit,
            active_tasks: Arc::clone(&self.active_tasks),
        })
    }

    pub async fn run_with_permit_timeout<F, Fut, T>(
        &self,
        priority: TaskPriority,
        timeout: std::time::Duration,
        f: F,
    ) -> Result<T>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<T>>,
    {
        match tokio::time::timeout(timeout, self.run_with_permit(priority, f)).await {
            Ok(res) => res,
            Err(_) => Err(anyhow::anyhow!(
                "External process execution timed out after {:?}",
                timeout
            )),
        }
    }

    pub fn get_status(&self) -> ProcessManagerStatus {
        ProcessManagerStatus {
            max_concurrency: self.max_concurrency,
            available_permits: self.semaphore.available_permits(),
            active_tasks: self.active_tasks.load(Ordering::SeqCst),
            total_tasks_executed: self.total_tasks.load(Ordering::SeqCst),
        }
    }

    pub fn available_permits(&self) -> usize {
        self.semaphore.available_permits()
    }
}

pub static PROCESS_MANAGER: once_cell::sync::OnceCell<Arc<ExternalProcessManager>> =
    once_cell::sync::OnceCell::new();
pub fn init_global_manager(config: ProcessManagerConfig) {
    let _ = PROCESS_MANAGER.set(Arc::new(ExternalProcessManager::new(config)));
}
pub fn get_global_manager() -> Option<&'static Arc<ExternalProcessManager>> {
    PROCESS_MANAGER.get()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn test_manager(max_concurrency: usize) -> ExternalProcessManager {
        ExternalProcessManager {
            semaphore: Arc::new(Semaphore::new(max_concurrency)),
            max_concurrency,
            active_tasks: Arc::new(AtomicUsize::new(0)),
            total_tasks: Arc::new(AtomicUsize::new(0)),
        }
    }

    #[tokio::test]
    async fn run_with_permit_updates_counters() {
        let mgr = test_manager(1);
        let out = match mgr
            .run_with_permit(TaskPriority::Normal, || async move {
                Ok::<_, anyhow::Error>(7usize)
            })
            .await
        {
            Ok(v) => v,
            Err(e) => panic!("run_with_permit should succeed: {}", e),
        };
        assert_eq!(out, 7);
        let st = mgr.get_status();
        assert_eq!(st.max_concurrency, 1);
        assert_eq!(st.active_tasks, 0);
        assert_eq!(st.total_tasks_executed, 1);
        assert_eq!(st.available_permits, 1);
    }

    #[tokio::test]
    async fn run_with_permit_timeout_fails_when_permit_unavailable() {
        let mgr = test_manager(1);
        let held_permit = match mgr.semaphore.acquire().await {
            Ok(v) => v,
            Err(e) => panic!("acquire permit should succeed: {}", e),
        };

        let timed = mgr
            .run_with_permit_timeout(
                TaskPriority::Low,
                Duration::from_millis(20),
                || async move { Ok::<_, anyhow::Error>(()) },
            )
            .await;
        assert!(timed.is_err());

        drop(held_permit);
    }

    #[test]
    fn test_task_priority_variants() {
        assert_eq!(TaskPriority::High, TaskPriority::High);
        assert_eq!(TaskPriority::Normal, TaskPriority::Normal);
        assert_eq!(TaskPriority::Low, TaskPriority::Low);
        assert_ne!(TaskPriority::High, TaskPriority::Low);
    }

    #[test]
    fn test_task_priority_copy_equivalence() {
        let priority = TaskPriority::High;
        let cloned = priority;
        assert_eq!(priority, cloned);
    }

    #[test]
    fn test_task_priority_debug() {
        let high = format!("{:?}", TaskPriority::High);
        let normal = format!("{:?}", TaskPriority::Normal);
        let low = format!("{:?}", TaskPriority::Low);

        assert!(high.contains("High"));
        assert!(normal.contains("Normal"));
        assert!(low.contains("Low"));
    }

    #[test]
    fn test_process_manager_config() {
        let config = ProcessManagerConfig { max_concurrency: 4 };
        assert_eq!(config.max_concurrency, 4);
    }

    #[test]
    fn test_process_manager_status_debug() {
        let status = ProcessManagerStatus {
            max_concurrency: 4,
            available_permits: 2,
            active_tasks: 2,
            total_tasks_executed: 10,
        };
        let debug_str = format!("{:?}", status);
        assert!(debug_str.contains("max_concurrency"));
        assert!(debug_str.contains("available_permits"));
    }

    #[tokio::test]
    async fn test_available_permits() {
        let mgr = test_manager(4);
        assert_eq!(mgr.available_permits(), 4);

        let permit = match mgr.semaphore.acquire().await {
            Ok(v) => v,
            Err(e) => panic!("acquire permit should succeed: {}", e),
        };
        assert_eq!(mgr.available_permits(), 3);
        drop(permit);
        assert_eq!(mgr.available_permits(), 4);
    }

    #[tokio::test]
    async fn test_concurrent_tasks() {
        let mgr = test_manager(2);
        let fut1 = mgr.run_with_permit(TaskPriority::High, || async move {
            tokio::time::sleep(Duration::from_millis(10)).await;
            Ok::<_, anyhow::Error>(1)
        });
        let fut2 = mgr.run_with_permit(TaskPriority::Normal, || async move {
            tokio::time::sleep(Duration::from_millis(10)).await;
            Ok::<_, anyhow::Error>(2)
        });
        let (r1_res, r2_res) = tokio::join!(fut1, fut2);
        let r1 = match r1_res {
            Ok(v) => v,
            Err(e) => panic!("task1 should return success: {}", e),
        };
        let r2 = match r2_res {
            Ok(v) => v,
            Err(e) => panic!("task2 should return success: {}", e),
        };

        assert_eq!(r1, 1);
        assert_eq!(r2, 2);
        assert_eq!(mgr.get_status().total_tasks_executed, 2);
    }

    #[tokio::test]
    async fn test_run_with_permit_success() {
        let mgr = test_manager(1);
        let result = mgr
            .run_with_permit(TaskPriority::High, || async move {
                Ok::<_, anyhow::Error>("success")
            })
            .await;
        assert!(result.is_ok());
        let output = match result {
            Ok(v) => v,
            Err(e) => panic!("run_with_permit should succeed: {}", e),
        };
        assert_eq!(output, "success");
    }

    #[tokio::test]
    async fn test_run_with_permit_error_propagation() {
        let mgr = test_manager(1);
        let result = mgr
            .run_with_permit(TaskPriority::Low, || async move {
                Err::<(), _>(anyhow::anyhow!("test error"))
            })
            .await;
        assert!(result.is_err());
        if let Err(err) = result {
            assert!(err.to_string().contains("test error"));
        }
    }

    #[tokio::test]
    async fn test_timeout_success_within_limit() {
        let mgr = test_manager(1);
        let result = mgr
            .run_with_permit_timeout(
                TaskPriority::Normal,
                Duration::from_secs(1),
                || async move { Ok::<_, anyhow::Error>(42) },
            )
            .await;
        assert!(result.is_ok());
        let output = match result {
            Ok(v) => v,
            Err(e) => panic!("timeout run should succeed: {}", e),
        };
        assert_eq!(output, 42);
    }
}
