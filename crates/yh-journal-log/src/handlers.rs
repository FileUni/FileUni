use crate::{JournalLogger, entity};
use axum::{
    extract::{Query, State},
    response::Json,
};
use sea_orm::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::{IntoParams, ToSchema};
use yh_config_infra::request_context::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};
#[derive(Debug, Deserialize, IntoParams)]
pub struct JournalQuery {

    pub page: Option<u64>,

    pub page_size: Option<u64>,

    pub user_id: Option<String>,

    pub journal_type: Option<String>,

    pub action: Option<String>,

    pub status: Option<String>,
}
#[derive(Debug, Serialize, ToSchema)]
pub struct JournalListResponse {
    pub items: Vec<entity::Model>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}
use axum::Extension;

#[cfg_attr(debug_assertions, utoipa::path(
    get,
    path = "/api/v1/admin/journal/logs",
    params(JournalQuery),
    tag = "admin",
    responses(
        (status = 200, description = "Journal logs retrieved successfully", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
        (status = 403, description = "Forbidden", body = Resp)
    ),
    security(
        ("jwt" = [])
    )
))]
pub async fn admin_list_logs(
    State(logger): State<Arc<JournalLogger>>,
    Extension(ctx): Extension<RequestContext>,
    Query(query): Query<JournalQuery>,
) -> Result<Json<Resp>, AppError> {
    fn apply_filters(
        mut select: Select<entity::Entity>,
        query: &JournalQuery,
    ) -> Select<entity::Entity> {
        if let Some(user_id) = &query.user_id {
            select = select.filter(entity::Column::UserId.contains(user_id));
        }
        if let Some(j_type) = &query.journal_type {
            select = select.filter(entity::Column::JournalType.eq(j_type));
        }
        if let Some(action) = &query.action {
            select = select.filter(entity::Column::Action.contains(action));
        }
        if let Some(status) = &query.status {
            select = select.filter(entity::Column::Status.eq(status));
        }
        select
    }

    let request_id = ctx.request_id;
    let client_ip = ctx.client_ip;
    let page = match query.page {
        Some(v) if v > 0 => v,
        Some(_) => {
            return Err(AppError::new(
                ErrorCode::InvalidParameter,
                "page must be greater than 0",
                request_id,
                client_ip,
            ));
        }
        None => {
            return Err(AppError::new(
                ErrorCode::InvalidParameter,
                "page is required",
                request_id,
                client_ip,
            ));
        }
    };
    let page_size = match query.page_size {
        Some(v) if v > 0 => v,
        Some(_) => {
            return Err(AppError::new(
                ErrorCode::InvalidParameter,
                "page_size must be greater than 0",
                request_id,
                client_ip,
            ));
        }
        None => {
            return Err(AppError::new(
                ErrorCode::InvalidParameter,
                "page_size is required",
                request_id,
                client_ip,
            ));
        }
    };
    let offset = (page - 1) * page_size;
    let total = match apply_filters(entity::Entity::find(), &query)
        .count(&*logger.db)
        .await
    {
        Ok(total) => total,
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Failed to count journal logs: {}", e));
            return Err(AppError::new(
                ErrorCode::UserDataAccessFailed,
                "Failed to count logs",
                request_id,
                client_ip,
            ));
        }
    };
    let items = match apply_filters(entity::Entity::find(), &query)
        .order_by_desc(entity::Column::CreatedAt)
        .offset(offset)
        .limit(page_size)
        .all(&*logger.db)
        .await
    {
        Ok(items) => items,
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Failed to fetch journal logs: {}", e));
            return Err(AppError::new(
                ErrorCode::UserDataAccessFailed,
                "Failed to fetch logs",
                request_id,
                client_ip,
            ));
        }
    };
    let response = JournalListResponse {
        items,
        total,
        page,
        page_size,
    };
    let data = match serde_json::to_value(response) {
        Ok(data) => data,
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::InternalError,
                e.to_string(),
                request_id,
                client_ip,
            ));
        }
    };
    Ok(Json(Resp::ok(request_id, client_ip, data)))
}

pub fn create_admin_router(logger: Arc<JournalLogger>) -> axum::Router {
    axum::Router::new()
        .route("/logs", axum::routing::get(admin_list_logs))
        .with_state(logger)
}
