use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, EnumIter, DeriveActiveEnum, Serialize, Deserialize, ToSchema,
)]
#[sea_orm(rs_type = "String", db_type = "String(StringLen::N(10))")]
pub enum ConnectionSecurity {
    #[sea_orm(string_value = "NONE")]
    None,
    #[sea_orm(string_value = "SSL_TLS")]
    SslTls,
    #[sea_orm(string_value = "STARTTLS")]
    StartTls,
}
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "yh_plg_email_accounts")]
pub struct Model {
    #[sea_orm(primary_key, column_type = "Text", auto_increment = false)]
    pub id: String,
    #[sea_orm(column_type = "Text", index)]
    pub user_id: String,
    #[sea_orm(column_type = "Text")]
    pub email_address: String,
    #[sea_orm(column_type = "Text")]
    pub password: String,
    #[sea_orm(column_type = "Text")]
    pub imap_host: String,
    pub imap_port: i32,
    #[sea_orm(column_type = "Text")]
    pub smtp_host: String,
    pub smtp_port: i32,
    pub is_ssl: bool,
    pub imap_security: ConnectionSecurity,
    pub smtp_security: ConnectionSecurity,
    #[sea_orm(column_type = "Text", nullable)]
    pub display_name: Option<String>,
    pub is_active: bool,
    pub sync_enabled: bool,
    pub last_sync_at: Option<DateTimeUtc>,
    pub unread_count: Option<i64>,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}
#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(has_many = "super::plugin_mail_folder::Entity")]
    Folders,
    #[sea_orm(has_many = "super::plugin_mail_message::Entity")]
    Messages,
}
impl Related<super::plugin_mail_folder::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Folders.def()
    }
}
impl Related<super::plugin_mail_message::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Messages.def()
    }
}
impl ActiveModelBehavior for ActiveModel {}
