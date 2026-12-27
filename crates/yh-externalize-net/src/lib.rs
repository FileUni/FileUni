pub mod automation;
pub mod config;
pub mod hosting;
pub mod router;

pub use automation::ensure_tls_crypto_provider;
pub use automation::{
    acme_service, asset_service, ddns_service, dns_probe, entities, handlers, provider_catalog,
    provider_executor, secret_crypto, types,
};
pub use config::{
    ExternalizeNetAppConfig, ExternalizeNetConfig, ExternalizeNetConfigManager,
    get_externalize_net_config, get_externalize_net_config_manager, init_externalize_net_config,
};
pub use hosting::manager::{
    WebsiteRuntimeManager, get_website_runtime_manager, init_website_runtime_manager,
};

use sea_orm::DatabaseConnection;

pub async fn init_db(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    automation::init_db(db).await?;
    hosting::init_db(db).await?;
    Ok(())
}
