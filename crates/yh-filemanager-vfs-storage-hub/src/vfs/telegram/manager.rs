use super::config::TelegramConnectorConfig;
use super::grammers_transport::GrammersTransport;
use super::login::{TelegramLoginFlow, TelegramLoginStatus, TelegramLoginStep};
use super::storage::TelegramStorage;
use super::transport::TelegramTransport;
use crate::vfs::{VfsError, VfsResult};
use std::sync::Arc;
use tokio::sync::Mutex;

pub struct TelegramBackend {
    config: Arc<TelegramConnectorConfig>,
    flow: Mutex<Option<Arc<TelegramLoginFlow>>>,
}

impl TelegramBackend {
    pub fn new(config: TelegramConnectorConfig) -> Self {
        Self {
            config: Arc::new(config),
            flow: Mutex::new(None),
        }
    }

    pub fn with_transport(
        config: TelegramConnectorConfig,
        transport: Arc<dyn TelegramTransport>,
    ) -> Self {
        Self {
            config: Arc::new(config),
            flow: Mutex::new(Some(Arc::new(TelegramLoginFlow::new(transport)))),
        }
    }

    pub fn config(&self) -> Arc<TelegramConnectorConfig> {
        Arc::clone(&self.config)
    }

    pub async fn login_flow(&self) -> VfsResult<Arc<TelegramLoginFlow>> {
        let mut guard = self.flow.lock().await;
        if let Some(flow) = guard.as_ref() {
            return Ok(Arc::clone(flow));
        }
        let transport = GrammersTransport::connect(&self.config)
            .await
            .map_err(VfsError::Internal)?;
        let flow = Arc::new(TelegramLoginFlow::new(
            transport as Arc<dyn TelegramTransport>,
        ));
        *guard = Some(Arc::clone(&flow));
        Ok(flow)
    }

    pub async fn transport(&self) -> VfsResult<Arc<dyn TelegramTransport>> {
        Ok(self.login_flow().await?.transport())
    }

    pub async fn login_status(&self) -> VfsResult<TelegramLoginStatus> {
        let has_flow = self.flow.lock().await.is_some();
        if !has_flow && !self.config.session_file.exists() {
            return Ok(TelegramLoginStatus {
                configured: true,
                authorized: false,
                step: TelegramLoginStep::Phone,
                account_label: None,
                password_hint: None,
            });
        }
        self.login_flow()
            .await?
            .status()
            .await
            .map_err(VfsError::Internal)
    }

    pub async fn storage_for_user(
        &self,
        db: Arc<sea_orm::DatabaseConnection>,
        user_id: &str,
    ) -> VfsResult<TelegramStorage> {
        Ok(TelegramStorage::new(
            db,
            self.transport().await?,
            Arc::clone(&self.config),
            user_id.to_string(),
        ))
    }
}
