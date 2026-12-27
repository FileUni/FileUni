use chrono::NaiveDateTime;
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use utoipa::ToSchema;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub enum UserStatus {
    Active(String),
    Inactive(String),
    Banned(String),
}
impl std::fmt::Display for UserStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UserStatus::Active(_) => write!(f, "active"),
            UserStatus::Inactive(_) => write!(f, "inactive"),
            UserStatus::Banned(_) => write!(f, "banned"),
        }
    }
}
impl FromStr for UserStatus {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "active" => Ok(UserStatus::Active(s.to_string())),
            "inactive" => Ok(UserStatus::Inactive(s.to_string())),
            "banned" => Ok(UserStatus::Banned(s.to_string())),
            _ => Err(format!("user status is err: {}", s)),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "yh_users")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: i64,
    pub username: String,
    pub email: Option<String>,
    pub password_hash: String,
    pub password_type: i16,
    pub full_name: String,
    pub nickname: Option<String>,
    pub bio: Option<String>,
    pub phone: Option<String>,
    pub other_phones: Option<String>,
    pub email_verified: bool,
    pub email_verified_at: Option<DateTimeWithTimeZone>,
    pub phone_verified: bool,
    pub phone_verified_at: Option<DateTimeWithTimeZone>,
    pub security_question: Option<String>,
    pub security_answer: Option<String>,
    pub security_answer_type: Option<i16>,
    pub role_id: i16,
    pub status: String,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub last_login_at: Option<DateTimeWithTimeZone>,
    pub deleted_at: Option<DateTimeWithTimeZone>,
}
#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}
impl ActiveModelBehavior for ActiveModel {}
