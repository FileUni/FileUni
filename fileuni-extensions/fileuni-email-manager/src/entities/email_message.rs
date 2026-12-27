use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "yh_plg_email_messages")]
pub struct Model {
    #[sea_orm(primary_key, column_type = "Text", auto_increment = false)]
    pub id: String,
    #[sea_orm(column_type = "Text", index)]
    pub folder_id: String,
    #[sea_orm(column_type = "Text", index)]
    pub account_id: String,
    pub uid: i64,
    #[sea_orm(column_type = "Text")]
    pub message_id: String,
    #[sea_orm(column_type = "Text")]
    pub subject: String,
    #[sea_orm(column_type = "Text")]
    pub from_addr: String,
    #[sea_orm(column_type = "Text")]
    pub from_name: String,
    #[sea_orm(column_type = "Text")]
    pub to_addr: String,
    #[sea_orm(column_type = "Text", nullable)]
    pub cc_addr: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub bcc_addr: Option<String>,
    #[sea_orm(column_type = "Text")]
    pub date: String,
    pub size: i64,
    pub has_attachments: bool,
    #[sea_orm(column_type = "Text", nullable)]
    pub attachment_names: Option<String>,
    pub is_read: bool,
    pub is_flagged: bool,
    pub is_replied: bool,
    #[sea_orm(column_type = "Text", nullable)]
    pub preview_text: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub storage_path: Option<String>,
    pub fetched_at: DateTimeUtc,
    pub created_at: DateTimeUtc,
}
#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::plugin_mail_folder::Entity",
        from = "Column::FolderId",
        to = "super::plugin_mail_folder::Column::Id",
        on_update = "NoAction",
        on_delete = "Cascade"
    )]
    Folder,
    #[sea_orm(
        belongs_to = "super::plugin_mail_account::Entity",
        from = "Column::AccountId",
        to = "super::plugin_mail_account::Column::Id",
        on_update = "NoAction",
        on_delete = "Cascade"
    )]
    Account,
}
impl Related<super::plugin_mail_folder::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Folder.def()
    }
}
impl Related<super::plugin_mail_account::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Account.def()
    }
}
impl ActiveModelBehavior for ActiveModel {}
