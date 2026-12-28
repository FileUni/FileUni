use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "yh_telegram_files")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub storage_id: String,
    pub user_id: String,
    #[sea_orm(column_type = "Text")]
    pub parent_path: String,
    pub name: String,
    #[sea_orm(column_type = "Text")]
    pub path: String,
    pub is_dir: bool,
    pub size: i64,
    pub sha256: Option<String>,
    pub part_count: i64,
    pub part_size: i64,
    pub state: String,
    pub favorite_color: i32,
    #[sea_orm(column_type = "Text", nullable)]
    pub original_path: Option<String>,
    pub trashed_at: Option<DateTimeWithTimeZone>,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
