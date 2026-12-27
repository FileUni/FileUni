pub mod acme_service;
pub mod asset_service;
pub mod ddns_service;
pub mod dns_probe;
pub mod entities;
pub mod handlers;
pub mod openapi;
pub mod provider_catalog;
pub mod provider_executor;
pub mod router;
pub mod secret_crypto;
pub mod types;

use once_cell::sync::OnceCell;
use sea_orm::sea_query::Index;
use sea_orm::{ConnectionTrait, DatabaseConnection, Schema};

static TLS_PROVIDER_INIT: OnceCell<()> = OnceCell::new();

pub fn ensure_tls_crypto_provider() -> Result<(), String> {
    TLS_PROVIDER_INIT
        .get_or_try_init(|| {
            yh_rust_crypto::install_default_provider()
                .map_err(|e| format!("install rustls crypto provider failed: {}", e))?;
            Ok(())
        })
        .map(|_| ())
}

pub async fn init_db(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    let schema = Schema::new(db.get_database_backend());
    let builder = db.get_database_backend();

    let provider_stmt = builder.build(
        schema
            .create_table_from_entity(entities::domain_provider_account::Entity)
            .if_not_exists(),
    );
    db.execute(provider_stmt).await?;

    let ddns_stmt = builder.build(
        schema
            .create_table_from_entity(entities::domain_ddns_entry::Entity)
            .if_not_exists(),
    );
    db.execute(ddns_stmt).await?;

    let ddns_log_stmt = builder.build(
        schema
            .create_table_from_entity(entities::domain_ddns_run_log::Entity)
            .if_not_exists(),
    );
    db.execute(ddns_log_stmt).await?;

    let cert_stmt = builder.build(
        schema
            .create_table_from_entity(entities::domain_certificate::Entity)
            .if_not_exists(),
    );
    db.execute(cert_stmt).await?;

    let cert_log_stmt = builder.build(
        schema
            .create_table_from_entity(entities::domain_cert_run_log::Entity)
            .if_not_exists(),
    );
    db.execute(cert_log_stmt).await?;
    let zerossl_stmt = builder.build(
        schema
            .create_table_from_entity(entities::domain_zerossl_account::Entity)
            .if_not_exists(),
    );
    db.execute(zerossl_stmt).await?;

    let idx_provider_key = Index::create()
        .if_not_exists()
        .name("idx_yh_domain_provider_accounts_provider_key")
        .table(entities::domain_provider_account::Entity)
        .col(entities::domain_provider_account::Column::ProviderKey)
        .to_owned();
    db.execute(builder.build(&idx_provider_key)).await?;

    let idx_ddns_provider = Index::create()
        .if_not_exists()
        .name("idx_yh_domain_ddns_entries_provider_account_id")
        .table(entities::domain_ddns_entry::Entity)
        .col(entities::domain_ddns_entry::Column::ProviderAccountId)
        .to_owned();
    db.execute(builder.build(&idx_ddns_provider)).await?;

    let idx_ddns_fqdn = Index::create()
        .if_not_exists()
        .name("idx_yh_domain_ddns_entries_fqdn")
        .table(entities::domain_ddns_entry::Entity)
        .col(entities::domain_ddns_entry::Column::Fqdn)
        .to_owned();
    db.execute(builder.build(&idx_ddns_fqdn)).await?;

    let idx_ddns_log_entry = Index::create()
        .if_not_exists()
        .name("idx_yh_domain_ddns_run_logs_entry_id")
        .table(entities::domain_ddns_run_log::Entity)
        .col(entities::domain_ddns_run_log::Column::DdnsEntryId)
        .to_owned();
    db.execute(builder.build(&idx_ddns_log_entry)).await?;

    let idx_ddns_log_run_at = Index::create()
        .if_not_exists()
        .name("idx_yh_domain_ddns_run_logs_run_at")
        .table(entities::domain_ddns_run_log::Entity)
        .col(entities::domain_ddns_run_log::Column::RunAt)
        .to_owned();
    db.execute(builder.build(&idx_ddns_log_run_at)).await?;

    let idx_cert_expires = Index::create()
        .if_not_exists()
        .name("idx_yh_domain_certificates_expires_at")
        .table(entities::domain_certificate::Entity)
        .col(entities::domain_certificate::Column::ExpiresAt)
        .to_owned();
    db.execute(builder.build(&idx_cert_expires)).await?;

    let idx_cert_provider = Index::create()
        .if_not_exists()
        .name("idx_yh_domain_certificates_provider_account_id")
        .table(entities::domain_certificate::Entity)
        .col(entities::domain_certificate::Column::ProviderAccountId)
        .to_owned();
    db.execute(builder.build(&idx_cert_provider)).await?;

    let idx_cert_log_cert_id = Index::create()
        .if_not_exists()
        .name("idx_yh_domain_cert_run_logs_cert_id")
        .table(entities::domain_cert_run_log::Entity)
        .col(entities::domain_cert_run_log::Column::CertId)
        .to_owned();
    db.execute(builder.build(&idx_cert_log_cert_id)).await?;

    let idx_cert_log_run_at = Index::create()
        .if_not_exists()
        .name("idx_yh_domain_cert_run_logs_run_at")
        .table(entities::domain_cert_run_log::Entity)
        .col(entities::domain_cert_run_log::Column::RunAt)
        .to_owned();
    db.execute(builder.build(&idx_cert_log_run_at)).await?;

    let zerossl_name_idx_stmt = Index::create()
        .if_not_exists()
        .name("idx_yh_domain_zerossl_accounts_name")
        .table(entities::domain_zerossl_account::Entity)
        .col(entities::domain_zerossl_account::Column::Name)
        .to_owned();
    let zerossl_name_idx = builder.build(&zerossl_name_idx_stmt);
    db.execute(zerossl_name_idx).await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::{Database, EntityTrait};

    fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
        match result {
            Ok(v) => v,
            Err(e) => panic!("{}: {}", context, e),
        }
    }

    #[tokio::test]
    async fn init_db_creates_new_tables() {
        let db = must_ok(
            Database::connect("sqlite::memory:").await,
            "in-memory sqlite should connect",
        );

        must_ok(init_db(&db).await, "init_db should succeed");

        let new_provider = entities::domain_provider_account::Entity::find()
            .one(&db)
            .await;
        assert!(
            new_provider.is_ok(),
            "new provider table should be queryable"
        );
    }
}
