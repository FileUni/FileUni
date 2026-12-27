use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "yh_domain_ddns_entries")]
pub struct Model {
    #[sea_orm(primary_key, column_type = "Text", auto_increment = false)]
    pub id: String,
    #[sea_orm(column_type = "Text")]
    pub name: String,
    pub enabled: bool,
    #[sea_orm(column_type = "Text")]
    pub provider_account_id: String,
    #[sea_orm(column_type = "Text")]
    pub zone: String,
    #[sea_orm(column_type = "Text")]
    pub host: String,
    #[sea_orm(column_type = "Text")]
    pub fqdn: String,
    pub ttl: i32,
    pub proxied: bool,
    pub ipv4_enabled: bool,
    pub ipv6_enabled: bool,
    #[sea_orm(column_type = "Text")]
    pub ipv4_source_json: String,
    #[sea_orm(column_type = "Text")]
    pub ipv6_source_json: String,
    #[sea_orm(column_type = "Text")]
    pub webhook_json: String,
    pub force_update: bool,
    #[sea_orm(column_type = "Text", nullable)]
    pub last_ipv4: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub last_ipv6: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub last_status: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub last_error: Option<String>,
    pub last_run_at: Option<DateTimeUtc>,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
