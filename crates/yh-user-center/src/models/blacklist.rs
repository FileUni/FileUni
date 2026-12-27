use chrono::NaiveDateTime;
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use utoipa::ToSchema;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub enum BlacklistType {
    ClientId(String),
    UserId(String),
    Ip(String),
}
impl std::fmt::Display for BlacklistType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BlacklistType::ClientId(_) => write!(f, "client_id"),
            BlacklistType::UserId(_) => write!(f, "user_id"),
            BlacklistType::Ip(_) => write!(f, "ip"),
        }
    }
}
impl FromStr for BlacklistType {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "client_id" => Ok(BlacklistType::ClientId(s.to_string())),
            "user_id" => Ok(BlacklistType::UserId(s.to_string())),
            "ip" => Ok(BlacklistType::Ip(s.to_string())),
            _ => Err(format!("blacklist type is err: {}", s)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "yh_blacklist")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub guard_type: String,
    pub blacklist_type: String,
    pub value: String,
    pub created_by: i64,
    pub created_at: DateTimeWithTimeZone,
    pub reason: Option<String>,
    pub expires_at: Option<DateTimeWithTimeZone>,
}
#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}
impl ActiveModelBehavior for ActiveModel {}
