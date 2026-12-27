use crate::entities::{domain_certificate, domain_ddns_entry};
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct DomainAssetItem {
    pub fqdn: String,
    pub status: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct CertificateAssetItem {
    pub id: String,
    pub name: String,
    pub domains_json: String,
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
    pub status: Option<String>,
}

pub async fn list_domains(db: &DatabaseConnection) -> Result<Vec<DomainAssetItem>, String> {
    let rows = domain_ddns_entry::Entity::find()
        .filter(domain_ddns_entry::Column::Enabled.eq(true))
        .all(db)
        .await
        .map_err(|e| format!("list domain assets failed: {}", e))?;

    Ok(rows
        .into_iter()
        .map(|row| DomainAssetItem {
            fqdn: row.fqdn,
            status: row.last_status,
        })
        .collect())
}

pub async fn list_certs(db: &DatabaseConnection) -> Result<Vec<CertificateAssetItem>, String> {
    let rows = domain_certificate::Entity::find()
        .filter(domain_certificate::Column::Enabled.eq(true))
        .all(db)
        .await
        .map_err(|e| format!("list cert assets failed: {}", e))?;

    Ok(rows
        .into_iter()
        .map(|row| CertificateAssetItem {
            id: row.id,
            name: row.name,
            domains_json: row.domains_json,
            expires_at: row.expires_at,
            status: row.last_status,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::{domain_certificate, domain_ddns_entry, domain_provider_account};
    use crate::init_db;
    use chrono::Utc;
    use sea_orm::{ActiveModelTrait, ActiveValue::Set, Database};

    fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
        match result {
            Ok(v) => v,
            Err(e) => panic!("{}: {}", context, e),
        }
    }

    #[tokio::test]
    async fn provider_account_can_be_reused_by_ddns_and_cert_assets() {
        let db = must_ok(
            Database::connect("sqlite::memory:").await,
            "in-memory sqlite should connect",
        );
        must_ok(init_db(&db).await, "init tables should succeed");
        let now = Utc::now();

        must_ok(
            domain_provider_account::ActiveModel {
                id: Set("provider-shared".to_string()),
                name: Set("shared".to_string()),
                provider_key: Set("cloudflare".to_string()),
                credential_json_enc: Set("{}".to_string()),
                config_json: Set("{}".to_string()),
                enabled: Set(true),
                created_at: Set(now),
                updated_at: Set(now),
            }
            .insert(&db)
            .await,
            "insert provider account should succeed",
        );

        must_ok(
            domain_ddns_entry::ActiveModel {
                id: Set("ddns-asset".to_string()),
                name: Set("ddns-asset".to_string()),
                enabled: Set(true),
                provider_account_id: Set("provider-shared".to_string()),
                zone: Set("example.com".to_string()),
                host: Set("@".to_string()),
                fqdn: Set("example.com".to_string()),
                ttl: Set(120),
                proxied: Set(false),
                ipv4_enabled: Set(true),
                ipv6_enabled: Set(false),
                ipv4_source_json: Set("{}".to_string()),
                ipv6_source_json: Set("{}".to_string()),
                webhook_json: Set("{}".to_string()),
                force_update: Set(false),
                last_ipv4: Set(None),
                last_ipv6: Set(None),
                last_status: Set(Some("idle".to_string())),
                last_error: Set(None),
                last_run_at: Set(None),
                created_at: Set(now),
                updated_at: Set(now),
            }
            .insert(&db)
            .await,
            "insert ddns asset should succeed",
        );

        must_ok(
            domain_certificate::ActiveModel {
                id: Set("cert-asset".to_string()),
                name: Set("cert-asset".to_string()),
                enabled: Set(true),
                auto_renew: Set(true),
                ca_provider: Set("letsencrypt".to_string()),
                challenge_type: Set("dns01".to_string()),
                domains_json: Set("[\"example.com\"]".to_string()),
                provider_account_id: Set(Some("provider-shared".to_string())),
                dns_config_json: Set("{}".to_string()),
                account_email: Set("admin@example.com".to_string()),
                account_key_pem_enc: Set(None),
                cert_key_pem_enc: Set(Some("KEY".to_string())),
                cert_pem: Set(Some("CERT".to_string())),
                fullchain_pem: Set(Some("FULLCHAIN".to_string())),
                export_path: Set(None),
                expires_at: Set(None),
                last_issue_at: Set(None),
                last_renew_at: Set(None),
                last_status: Set(Some("idle".to_string())),
                last_error: Set(None),
                created_at: Set(now),
                updated_at: Set(now),
            }
            .insert(&db)
            .await,
            "insert cert asset should succeed",
        );

        let domains = must_ok(list_domains(&db).await, "domain assets should query");
        assert_eq!(domains.len(), 1);
        let first_domain = match domains.first() {
            Some(v) => v,
            None => panic!("domain asset should exist"),
        };
        assert_eq!(first_domain.fqdn, "example.com");
        assert_eq!(first_domain.status.as_deref(), Some("idle"));

        let certs = must_ok(list_certs(&db).await, "cert assets should query");
        assert_eq!(certs.len(), 1);
        let first_cert = match certs.first() {
            Some(v) => v,
            None => panic!("cert asset should exist"),
        };
        assert_eq!(first_cert.id, "cert-asset");
        assert_eq!(first_cert.status.as_deref(), Some("idle"));
    }
}
