use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "yh_web_sites")]
pub struct Model {
    #[sea_orm(primary_key, column_type = "Text", auto_increment = false)]
    pub id: String,
    #[sea_orm(column_type = "Text")]
    pub name: String,
    pub enabled: bool,
    #[sea_orm(column_type = "Text")]
    pub listen_ips_json: String,
    #[sea_orm(column_type = "Text")]
    pub listen_ports_json: String,
    #[sea_orm(column_type = "Text")]
    pub hostnames_json: String,
    pub tls_enabled: bool,
    #[sea_orm(column_type = "Text", nullable)]
    pub tls_acme_cert_id: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub tls_cert_path: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub tls_key_path: Option<String>,
    #[sea_orm(column_type = "Text")]
    pub route_mode: String,
    #[sea_orm(column_type = "Text", nullable)]
    pub static_root: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub proxy_upstream: Option<String>,
    pub proxy_tls_insecure_skip_verify: bool,
    #[sea_orm(column_type = "Text", nullable)]
    pub proxy_headers_json: Option<String>,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}
#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}
impl ActiveModelBehavior for ActiveModel {}
