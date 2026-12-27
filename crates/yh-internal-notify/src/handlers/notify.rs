use crate::services::{InternalNotifyService, NotifyPayload};
use axum::{
    Json,
    extract::{Extension, Query, State},
    response::IntoResponse,
};
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use yh_api_middlewares::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};

#[derive(Deserialize, IntoParams, ToSchema)]
pub struct ListParams {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub only_unread: Option<bool>,
}

#[derive(Serialize, ToSchema)]
pub struct NotificationDto {
    pub id: Uuid,
    pub title: String,
    pub content: String,
    pub msg_type: String,
    pub level: String,
    pub sender_id: Option<i64>,
    pub extra_data: Option<serde_json::Value>,
    #[schema(value_type = String)]
    pub created_at: chrono::DateTime<chrono::FixedOffset>,
    pub is_read: bool,
    #[schema(value_type = Option<String>)]
    pub read_at: Option<chrono::DateTime<chrono::FixedOffset>>,
}

#[derive(Deserialize, ToSchema)]
pub struct NotificationSelectionRequest {
    pub ids: Vec<Uuid>,
}


#[utoipa::path(
    get,
    path = "/api/v1/notifications",
    params(ListParams),
    responses((status = 200, body = Resp))
)]
pub async fn list_notifications(
    State(db): State<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Query(params): Query<ListParams>,
) -> Result<impl IntoResponse, AppError> {
    let user_id = parse_request_user_id(&ctx)?;
    let request_id = ctx.request_id;
    let client_ip = ctx.client_ip;
    let page = match params.page {
        Some(v) if v > 0 => v,
        Some(_) => {
            return Err(AppError::new(
                ErrorCode::InvalidParameter,
                "page must be greater than 0",
                request_id,
                client_ip,
            ));
        }
        None => 1,
    };
    let page_size = match params.page_size {
        Some(v) if v > 0 => v,
        Some(_) => {
            return Err(AppError::new(
                ErrorCode::InvalidParameter,
                "page_size must be greater than 0",
                request_id,
                client_ip,
            ));
        }
        None => 20,
    };
    let only_unread = params.only_unread.is_some_and(|v| v);
    let (list, _total) = match InternalNotifyService::get_user_notifications(
        &db,
        user_id,
        page,
        page_size,
        only_unread,
    )
    .await
    {
        Ok(v) => v,
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::NotifyDataAccessFailed,
                e.to_string(),
                request_id,
                client_ip,
            ));
        }
    };
    let dtos: Vec<NotificationDto> = list
        .into_iter()
        .map(|(n, r)| NotificationDto {
            id: n.id,
            title: n.title,
            content: n.content,
            msg_type: n.msg_type,
            level: n.level,
            sender_id: n.sender_id,
            extra_data: n.extra_data,
            created_at: n.created_at,
            is_read: r.is_read,
            read_at: r.read_at,
        })
        .collect();
    Ok(Resp::ok_with_data(request_id, client_ip, dtos))
}


#[utoipa::path(
    get,
    path = "/api/v1/notifications/unread-count",
    responses((status = 200, body = Resp))
)]
pub async fn get_unread_count(
    State(db): State<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
) -> Result<impl IntoResponse, AppError> {
    let user_id = parse_request_user_id(&ctx)?;
    let request_id = ctx.request_id;
    let client_ip = ctx.client_ip;
    let count = match InternalNotifyService::get_unread_count(&db, user_id).await {
        Ok(v) => v,
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::NotifyDataAccessFailed,
                e.to_string(),
                request_id,
                client_ip,
            ));
        }
    };
    Ok(Resp::ok_with_data(request_id, client_ip, count))
}


#[utoipa::path(
    post,
    path = "/api/v1/notifications/read",
    request_body = NotificationSelectionRequest,
    responses((status = 200, body = Resp))
)]
pub async fn mark_as_read(
    State(db): State<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Json(req): Json<NotificationSelectionRequest>,
) -> Result<impl IntoResponse, AppError> {
    let user_id = parse_request_user_id(&ctx)?;
    let request_id = ctx.request_id;
    let client_ip = ctx.client_ip;
    let affected = match InternalNotifyService::mark_as_read(&db, user_id, req.ids).await {
        Ok(v) => v,
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::NotifyDataAccessFailed,
                e.to_string(),
                request_id,
                client_ip,
            ));
        }
    };
    Ok(Resp::ok_with_data(request_id, client_ip, affected))
}


#[utoipa::path(
    post,
    path = "/api/v1/notifications/read-all",
    responses((status = 200, body = Resp))
)]
pub async fn mark_all_as_read(
    State(db): State<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
) -> Result<impl IntoResponse, AppError> {
    let user_id = parse_request_user_id(&ctx)?;
    let request_id = ctx.request_id;
    let client_ip = ctx.client_ip;
    let affected = match InternalNotifyService::mark_all_as_read(&db, user_id).await {
        Ok(v) => v,
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::NotifyDataAccessFailed,
                e.to_string(),
                request_id,
                client_ip,
            ));
        }
    };
    Ok(Resp::ok_with_data(request_id, client_ip, affected))
}


#[utoipa::path(
    delete,
    path = "/api/v1/notifications",
    request_body = NotificationSelectionRequest,
    responses((status = 200, body = Resp))
)]
pub async fn delete_notifications(
    State(db): State<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Json(req): Json<NotificationSelectionRequest>,
) -> Result<impl IntoResponse, AppError> {
    let user_id = parse_request_user_id(&ctx)?;
    let request_id = ctx.request_id;
    let client_ip = ctx.client_ip;
    let affected = match InternalNotifyService::delete_notifications(&db, user_id, req.ids).await {
        Ok(v) => v,
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::NotifyDataAccessFailed,
                e.to_string(),
                request_id,
                client_ip,
            ));
        }
    };
    Ok(Resp::ok_with_data(request_id, client_ip, affected))
}


#[derive(Deserialize, ToSchema)]
pub struct AdminSendRequest {
    pub title: String,
    pub content: String,
    pub msg_type: String,
    pub level: String,
    pub recipient_ids: Option<Vec<i64>>,
    pub role_ids: Option<Vec<i16>>,
    pub extra_data: Option<serde_json::Value>,
}

fn parse_request_user_id(ctx: &RequestContext) -> Result<i64, AppError> {
    let request_id = Arc::<str>::from(ctx.request_id.as_ref());
    let client_ip = Arc::<str>::from(ctx.client_ip.as_ref());
    let value = ctx.user_id.as_deref().ok_or_else(|| {
        AppError::new(
            ErrorCode::Unauthorized,
            "Unauthorized",
            Arc::<str>::from(request_id.as_ref()),
            Arc::<str>::from(client_ip.as_ref()),
        )
    })?;
    yh_user_center::utils::parse_user_id(value)
        .map_err(|e| AppError::new(ErrorCode::InvalidUserId, e, request_id, client_ip))
}


#[utoipa::path(
    post,
    path = "/api/v1/admin/notifications",
    request_body = AdminSendRequest,
    responses((status = 200, body = Resp))
)]
pub async fn admin_send_notification(
    State(db): State<Arc<DatabaseConnection>>,
    Extension(ctx): Extension<RequestContext>,
    Json(req): Json<AdminSendRequest>,
) -> Result<impl IntoResponse, AppError> {
    let user_id = parse_request_user_id(&ctx)?;
    let request_id = ctx.request_id;
    let client_ip = ctx.client_ip;
    let mut final_recipient_ids = req.recipient_ids.unwrap_or_default();

    if let Some(role_ids) = req.role_ids
        && !role_ids.is_empty()
    {
        use yh_user_center::models::users;
        let users = users::Entity::find()
            .filter(users::Column::RoleId.is_in(role_ids))
            .filter(users::Column::DeletedAt.is_null())
            .all(&*db)
            .await
            .map_err(|e| {
                AppError::new(
                    ErrorCode::NotifyDataAccessFailed,
                    e.to_string(),
                    Arc::<str>::from(request_id.as_ref()),
                    Arc::<str>::from(client_ip.as_ref()),
                )
            })?;
        for user in users {
            if !final_recipient_ids.contains(&user.id) {
                final_recipient_ids.push(user.id);
            }
        }
    }
    if final_recipient_ids.is_empty() {
        return Err(AppError::new(
            ErrorCode::InvalidParameter,
            "Recipient list cannot be empty",
            request_id,
            client_ip,
        ));
    }
    let payload = NotifyPayload {
        title: req.title,
        content: req.content,
        msg_type: req.msg_type,
        level: req.level,
        sender_id: Some(user_id),
        recipient_ids: final_recipient_ids,
        extra_data: req.extra_data,
        expired_at: None,
    };
    let notification_id = match InternalNotifyService::send_notification(&db, payload).await {
        Ok(v) => v,
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::NotifyDataAccessFailed,
                e.to_string(),
                request_id,
                client_ip,
            ));
        }
    };
    Ok(Resp::ok_with_data(request_id, client_ip, notification_id))
}
