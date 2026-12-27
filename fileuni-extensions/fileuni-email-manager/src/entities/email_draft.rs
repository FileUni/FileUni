use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize, ToSchema)]
#[sea_orm(table_name = "yh_plg_email_drafts")]
pub struct Model {
    #[sea_orm(primary_key, column_type = "Text", auto_increment = false)]
    pub id: String,
    #[sea_orm(column_type = "Text", index)]
    pub user_id: String,
    #[sea_orm(column_type = "Text", nullable)]
    pub account_id: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub to_addr: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub cc_addr: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub bcc_addr: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub subject: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub body_html: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub attachments_json: Option<String>,

    #[sea_orm(column_type = "Text")]
    pub context_type: String,

    #[sea_orm(column_type = "Text", nullable, index)]
    pub context_ref_id: Option<String>,
    #[schema(value_type = String)]
    pub created_at: DateTimeUtc,
    #[schema(value_type = String)]
    pub updated_at: DateTimeUtc,
}
#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}
impl ActiveModelBehavior for ActiveModel {}
