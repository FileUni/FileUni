use super::common::{FileSearchQuery, PaginatedResponse, PaginationInfo};
use crate::services::FileManagerService;
use crate::services::file_list::SearchFilesParams;
use axum::{
    Extension,
    extract::Query,
    response::{IntoResponse, Response},
};
use std::sync::Arc;
use yh_api_middlewares::request_context::RequestContext;
use yh_fast_kv_storage_hub::api::helpers::incr_ex;
use yh_response::{AppError, Resp, error::ErrorCode};

fn is_search_keyword_too_short(keyword: &str, min_chars: u64) -> bool {
    keyword.chars().count() < min_chars as usize
}

fn clamp_search_page_size(page_size: Option<String>, max_page_size: u64) -> i64 {
    page_size
        .and_then(|s| s.parse().ok())
        .unwrap_or(20)
        .clamp(1, max_page_size as i64)
}

#[utoipa::path(
    get,
    path = "/api/v1/file/search",
    params(FileSearchQuery),
    responses((status = 200, description = "Search results retrieved successfully", body = Resp)),
    security(("jwt" = []))
)]
pub async fn search_files(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Query(query): Query<FileSearchQuery>,
) -> Result<Response, AppError> {
    let keyword = query.keyword.trim();
    let search_cfg = if let Some(config) = crate::config::get_file_manager_config() {
        let read_guard = config.read().await;
        read_guard.file_manager_api.get_search().clone()
    } else {
        return Err(AppError::new(
            ErrorCode::ConfigReadFailed,
            "File manager config is not initialized".to_string(),
            context.request_id.clone(),
            context.client_ip.clone(),
        ));
    };
    if is_search_keyword_too_short(keyword, search_cfg.get_min_keyword_chars()) {
        return Err(AppError::new(
            ErrorCode::InvalidParameter,
            format!(
                "Search keyword must be at least {} characters",
                search_cfg.get_min_keyword_chars()
            ),
            context.request_id.clone(),
            context.client_ip.clone(),
        ));
    }
    let user_id = context.user_id.as_deref().ok_or_else(|| {
        AppError::new(
            ErrorCode::Unauthorized,
            "User not authenticated".to_string(),
            context.request_id.clone(),
            context.client_ip.clone(),
        )
    })?;
    let rate_limit_key = format!("yh:file_search:uid:{}", user_id);
    let count = incr_ex(&rate_limit_key, search_cfg.get_rate_limit_window_secs())
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::KvConnectionFailed,
                format!("Search rate limit cache error: {}", e),
                context.request_id.clone(),
                context.client_ip.clone(),
            )
        })?;
    if count as u64 > search_cfg.get_rate_limit_max_requests_per_user() {
        return Err(AppError::new(
            ErrorCode::TooManyAttempts,
            format!(
                "Too many searches in {} seconds",
                search_cfg.get_rate_limit_window_secs()
            ),
            context.request_id.clone(),
            context.client_ip.clone(),
        ));
    }
    let page = query
        .page
        .and_then(|s| s.parse().ok())
        .unwrap_or(1)
        .max(1);
    let page_size = clamp_search_page_size(query.page_size.clone(), search_cfg.get_max_page_size());
    match service
        .search_files_paginated(
            &context,
            SearchFilesParams {
                root_path: query.path.as_deref(),
                keyword,
                page,
                page_size,
                sort_by: query.sort_by.as_deref(),
                order: query.order.as_deref(),
            },
        )
        .await
    {
        Ok(result) => {
            let pagination = PaginationInfo {
                page: result.page,
                page_size: result.page_size,
                total: result.total,
                total_pages: (result.total + result.page_size - 1) / result.page_size,
                has_next: result.page * result.page_size < result.total,
                has_prev: result.page > 1,
            };
            let response = PaginatedResponse {
                data: result.files,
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

#[cfg(test)]
mod tests {
    use super::{clamp_search_page_size, is_search_keyword_too_short};

    #[test]
    fn keyword_length_validation_respects_min_chars() {
        assert!(is_search_keyword_too_short("a", 2));
        assert!(!is_search_keyword_too_short("ab", 2));
        assert!(!is_search_keyword_too_short("文件", 2));
    }

    #[test]
    fn page_size_is_clamped_by_config() {
        assert_eq!(clamp_search_page_size(None, 100), 20);
        assert_eq!(clamp_search_page_size(Some("0".into()), 100), 1);
        assert_eq!(clamp_search_page_size(Some("999".into()), 100), 100);
        assert_eq!(clamp_search_page_size(Some("50".into()), 100), 50);
    }
}
