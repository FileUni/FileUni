use crate::services::BloomService;
use axum::{http::StatusCode, response::Json};
use sea_orm::DatabaseConnection;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use yh_api_middlewares::{RequestContext, UserInfo, get_context};
use yh_journal_log::JournalLogger;
use yh_response::{AppError, Resp, error::ErrorCode};
use yh_safeaccess_guard::SafeAccessGuardService;
static BLOOM_WARMUP_STARTED: AtomicBool = AtomicBool::new(false);
fn ensure_bloom_warmup(db: Arc<DatabaseConnection>) {
    if yh_config_infra::utils::current_hardware_profile() == "low_memory" {
        return;
    }
    if BLOOM_WARMUP_STARTED
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
    {
        tokio::spawn(async move {
            let _ = tokio::time::timeout(
                Duration::from_secs(24 * 3600),
                BloomService::start_warmup_task(db),
            )
            .await;
        });
    }
}

#[derive(Clone)]
pub struct UserApi {
    pub db: Arc<DatabaseConnection>,
    pub journal_logger: Arc<JournalLogger>,
    pub sentinel: Arc<SafeAccessGuardService>,

    pub config_manager: Option<Arc<crate::config::UserManagerConfigManager>>,
}
impl UserApi {
    pub fn new(
        db: Arc<DatabaseConnection>,
        journal_logger: Arc<JournalLogger>,
        sentinel: Arc<SafeAccessGuardService>,
    ) -> Self {
        ensure_bloom_warmup(Arc::clone(&db));
        Self {
            db,
            journal_logger,
            sentinel,
            config_manager: None,
        }
    }

    pub fn with_config(
        db: Arc<DatabaseConnection>,
        journal_logger: Arc<JournalLogger>,
        sentinel: Arc<SafeAccessGuardService>,
        config_manager: Arc<crate::config::UserManagerConfigManager>,
    ) -> Self {
        ensure_bloom_warmup(Arc::clone(&db));
        Self {
            db,
            journal_logger,
            sentinel,
            config_manager: Some(config_manager),
        }
    }
    pub fn create_success_response<T>(
        &self,
        req: &axum::http::Request<axum::body::Body>,
        data: T,
    ) -> Json<Resp>
    where
        T: serde::Serialize,
    {
        let context = get_context(req);
        self.create_success_response_ctx(&context, data)
    }
    pub fn create_success_response_ctx<T>(&self, context: &RequestContext, data: T) -> Json<Resp>
    where
        T: serde::Serialize,
    {
        Json(Resp::ok_with_data(
            (*context.request_id).to_string(),
            (*context.client_ip).to_string(),
            data,
        ))
    }
    pub fn create_error_response(
        &self,
        req: &axum::http::Request<axum::body::Body>,
        code: u16,
        message: &str,
    ) -> Json<Resp> {
        let context = get_context(req);
        self.create_error_response_ctx(&context, code, message)
    }
    pub fn create_error_response_ctx(
        &self,
        context: &RequestContext,
        code: u16,
        message: &str,
    ) -> Json<Resp> {
        Json(Resp::err(
            code,
            (*context.request_id).to_string(),
            (*context.client_ip).to_string(),
            message,
        ))
    }

    pub fn error(
        &self,
        context: &RequestContext,
        code: ErrorCode,
        message: impl Into<String>,
    ) -> AppError {
        AppError::new(
            code,
            message,
            Arc::clone(&context.request_id),
            Arc::clone(&context.client_ip),
        )
    }

    pub async fn ping() -> Json<Resp> {
        Json(Resp::ok_default())
    }
}
