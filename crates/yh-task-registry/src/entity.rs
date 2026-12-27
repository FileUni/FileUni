use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize, ToSchema)]
#[sea_orm(table_name = "yh_task_registry")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub user_id: String,

    pub task_type: String,

    pub status: String,

    pub payload: String,

    pub progress: i32,

    pub message: Option<String>,
    #[schema(value_type = String)]
    pub created_at: chrono::DateTime<chrono::FixedOffset>,
    #[schema(value_type = String)]
    pub updated_at: chrono::DateTime<chrono::FixedOffset>,
}
#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}
impl ActiveModelBehavior for ActiveModel {}
