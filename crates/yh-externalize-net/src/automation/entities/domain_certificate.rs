use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "yh_domain_certificates")]
pub struct Model {
    #[sea_orm(primary_key, column_type = "Text", auto_increment = false)]
    pub id: String,
    #[sea_orm(column_type = "Text")]
    pub name: String,
    pub enabled: bool,
    pub auto_renew: bool,
    #[sea_orm(column_type = "Text")]
    pub ca_provider: String,
    #[sea_orm(column_type = "Text")]
    pub challenge_type: String,
    #[sea_orm(column_type = "Text")]
    pub domains_json: String,
    #[sea_orm(column_type = "Text", nullable)]
    pub provider_account_id: Option<String>,
    #[sea_orm(column_type = "Text")]
    pub dns_config_json: String,
    #[sea_orm(column_type = "Text")]
    pub account_email: String,
    #[sea_orm(column_type = "Text", nullable)]
    pub account_key_pem_enc: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub cert_key_pem_enc: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub cert_pem: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub fullchain_pem: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub export_path: Option<String>,
    pub expires_at: Option<DateTimeUtc>,
    pub last_issue_at: Option<DateTimeUtc>,
    pub last_renew_at: Option<DateTimeUtc>,
    #[sea_orm(column_type = "Text", nullable)]
    pub last_status: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub last_error: Option<String>,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
