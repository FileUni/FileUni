use super::common::{FavoriteActionRequest, FavoriteListQuery, PaginatedResponse, PaginationInfo};
use crate::services::FileManagerService;
use axum::{
    Extension, Json,
    extract::Query,
    response::{IntoResponse, Response},
};
use std::sync::Arc;
use yh_api_middlewares::request_context::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};

#[utoipa::path(
    get,
    path = "/api/v1/file/favorites/list",
    params(FavoriteListQuery),
    responses((status = 200, description = "Favorites retrieved successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn list_favorites(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Query(query): Query<FavoriteListQuery>,
) -> Result<Response, AppError> {
    let page = query
        .base
        .page
        .and_then(|s| s.parse().ok())
        .unwrap_or(1)
        .max(1);
    let page_size = query
        .base
        .page_size
        .and_then(|s| s.parse().ok())
        .unwrap_or(20)
        .clamp(1, 1000);
    let sort_by = query.base.sort_by;
    let order = query.base.order;
    let keyword = query.base.keyword;
    let color_filter = query.color;
    let params = crate::services::types::PaginationParams {
        page,
        page_size,
        sort_by,
        order,
        keyword,
        check_share: None,
    };
    match service
        .list_favorites_paginated(&context, params, color_filter)
        .await
    {
        Ok((results, total)) => {
            let pagination = PaginationInfo {
                page,
                page_size,
                total: total as i64,
                total_pages: (total as i64 + page_size - 1) / page_size,
                has_next: page * page_size < total as i64,
                has_prev: page > 1,
            };
            let response = PaginatedResponse {
                data: results,
                pagination,
            };
            Ok(
                (Resp::ok_with_data(context.request_id, context.client_ip, response))
                    .into_response(),
            )
        }
        Err(e) => Err(AppError::new(
            ErrorCode::FileOperationFailed,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/favorites/set-color",
    request_body = FavoriteActionRequest,
    responses((status = 200, description = "Favorite color set", body = Resp)),
    security(("jwt" = []))
)]
pub async fn set_favorite_color(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<FavoriteActionRequest>,
) -> Result<Response, AppError> {
    let path = &req.path;
    let color = req.color.unwrap_or(1);
    if path.is_empty() {
        return Err(AppError::new(
            ErrorCode::BadRequest,
            "Path is required",
            context.request_id,
            context.client_ip,
        ));
    }
    match service.set_favorite_color(&context, path, color).await {
        Ok(_) => Ok((Resp::ok_empty(context.request_id, context.client_ip)).into_response()),
        Err(e) => Err(AppError::new(
            ErrorCode::FileOperationFailed,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}

pub async fn add_favorite(
    service: Extension<Arc<FileManagerService>>,
    context: Extension<RequestContext>,
    Json(req): Json<FavoriteActionRequest>,
) -> Result<Response, AppError> {
    set_favorite_color(service, context, Json(req)).await
}
pub async fn remove_favorite(
    service: Extension<Arc<FileManagerService>>,
    context: Extension<RequestContext>,
    Json(req): Json<FavoriteActionRequest>,
) -> Result<Response, AppError> {
    let mut req = req;
    req.color = Some(0);
    set_favorite_color(service, context, Json(req)).await
}
