use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct BatchFailedItem {

    pub file_path: String,

    pub error_message: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct BatchOperationStatistics {

    pub total: usize,

    pub success: usize,

    pub failed: usize,

    pub pending: usize,

    pub skipped: usize,

    pub total_size: i64,

    pub total_time_ms: i64,

    pub failed_items: Vec<BatchFailedItem>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct TaskQueryRequest {
    pub user_id: Option<String>,
    pub task_type: Option<String>,
    pub status: Option<String>,
    pub page: u64,
    pub page_size: u64,
}


#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TaskUpdateEvent {
    #[schema(value_type = String)]
    pub id: Uuid,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<i32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,

    #[schema(value_type = String)]
    pub updated_at: chrono::DateTime<chrono::FixedOffset>,
}
