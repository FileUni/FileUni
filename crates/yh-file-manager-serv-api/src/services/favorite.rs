use crate::services::types::{
    FileInfo, FileManagerService, FileOperationResponse, PaginationParams,
};
use crate::services::utils::{file_index_to_file_info, vfs_info_to_file_info};
use futures::stream::{self, StreamExt};
use std::sync::Arc;
use yh_api_middlewares::request_context::RequestContext;
use yh_filemanager_vfs_storage_hub::business::services::{
    IndexedSearchQuery, IndexedSearchService,
};
impl FileManagerService {

    pub async fn add_favorite(
        &self,
        context: &RequestContext,
        file_path: &str,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        self.set_favorite_color(context, file_path, 1).await
    }
    pub async fn set_favorite_color(
        &self,
        context: &RequestContext,
        file_path: &str,
        color: i32,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let info = storage.set_favorite(file_path, color).await?;
        Ok(FileOperationResponse {
            success: true,
            message: if color > 0 {
                "Favorite updated"
            } else {
                "Favorite removed"
            }
            .to_string(),
            data: Some(serde_json::to_value(vfs_info_to_file_info(info))?),
        })
    }

    pub async fn remove_favorite(
        &self,
        context: &RequestContext,
        file_path: &str,
    ) -> Result<FileOperationResponse, Box<dyn std::error::Error>> {
        self.set_favorite_color(context, file_path, 0).await
    }

    pub async fn list_favorites(
        &self,
        context: &RequestContext,
        color: Option<i32>,
        check_share: bool,
    ) -> Result<(Vec<FileInfo>, u64), Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let results = storage.list_favorites(color).await?;
        let total = results.len() as u64;
        let mut items: Vec<FileInfo> = results.into_iter().map(vfs_info_to_file_info).collect();
        if check_share && !items.is_empty() {
            let user_id = context.user_id.as_deref().ok_or("User not authenticated")?;
            let paths: Vec<String> = items.iter().map(|f| f.path.to_owned()).collect();
            let index_service: Arc<
                yh_filemanager_vfs_storage_hub::business::services::FileIndexService,
            > = self.get_index_service().await?;
            let share_map = index_service
                .get_active_shares_for_paths(user_id, &paths)
                .await?;
            for file in &mut items {
                let (active, direct) = share_map.get(&file.path).copied().unwrap_or((false, false));
                file.has_active_share = Some(active);
                file.has_active_direct = Some(direct);
            }
        }
        Ok((items, total))
    }

    pub async fn list_favorites_paginated(
        &self,
        context: &RequestContext,
        params: PaginationParams,
        color_filter: Option<i32>,
    ) -> Result<(Vec<FileInfo>, u64), Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let user_id = context.user_id.as_deref().ok_or("User not authenticated")?;
        let search_service = IndexedSearchService::new(Arc::clone(&self.db));
        let (results, total) = search_service
            .search_with_storage(
                storage.as_ref(),
                user_id,
                IndexedSearchQuery {
                    root_path: "/",
                    keyword: params.keyword.as_deref(),
                    include_path_keyword: true,
                    include_original_path_keyword: false,
                    favorites_only: true,
                    trashed_only: false,
                    favorite_color: color_filter,
                    nextcloud_file_numeric_id: None,
                    media_kind: None,
                    modified_between: None,
                    sort_by: params.sort_by.as_deref(),
                    order: params.order.as_deref(),
                    page: params.page,
                    page_size: params.page_size,
                    heal_if_empty: false,
                },
            )
            .await?;
        let items: Vec<FileInfo> = results.into_iter().map(file_index_to_file_info).collect();
        Ok((items, total as u64))
    }

    pub async fn clear_favorites(
        &self,
        context: &RequestContext,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (all, _) = self.list_favorites(context, None, false).await?;
        let _ = stream::iter(all)
            .map(|item| async move {
                let _ = self.remove_favorite(context, &item.path).await;
            })
            .buffer_unordered(8)
            .collect::<Vec<_>>()
            .await;
        Ok(())
    }
}
