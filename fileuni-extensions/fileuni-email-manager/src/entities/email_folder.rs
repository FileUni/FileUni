use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "yh_plg_email_folders")]
pub struct Model {
    #[sea_orm(primary_key, column_type = "Text", auto_increment = false)]
    pub id: String,
    #[sea_orm(column_type = "Text", index)]
    pub account_id: String,
    #[sea_orm(column_type = "Text")]
    pub name: String,
    #[sea_orm(column_type = "Text", nullable)]
    pub display_name: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub parent_id: Option<String>,
    pub uid_validity: i64,
    pub uid_next: i64,
    pub message_count: i64,
    pub unread_count: i64,
    pub is_system: bool,
    pub sort_order: i32,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}
#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::plugin_mail_account::Entity",
        from = "Column::AccountId",
        to = "super::plugin_mail_account::Column::Id",
        on_update = "NoAction",
        on_delete = "Cascade"
    )]
    Account,
    #[sea_orm(has_many = "super::plugin_mail_message::Entity")]
    Messages,
}
impl Related<super::plugin_mail_account::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Account.def()
    }
}
impl Related<super::plugin_mail_message::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Messages.def()
    }
}
impl ActiveModelBehavior for ActiveModel {}
