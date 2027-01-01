use crate::services::mounts::annotate_file_infos_for_user;
use crate::services::types::{FileInfo, FileManagerService, PaginatedFileResult, PaginationParams};
use crate::services::utils::{file_index_to_file_info, vfs_info_to_file_info};
use std::sync::Arc;
use yh_api_middlewares::request_context::RequestContext;
use yh_filemanager_vfs_storage_hub::business::services::{
    IndexedSearchQuery, IndexedSearchService,
};

#[inline]
fn search_stream_page_size() -> i64 {
    match yh_config_infra::utils::current_hardware_profile() {
        "low_memory" => 64,
        "throughput" => 512,
        _ => 128,
    }
}

pub struct SearchFilesParams<'a> {
    pub root_path: Option<&'a str>,
    pub keyword: &'a str,
    pub page: i64,
    pub page_size: i64,
    pub sort_by: Option<&'a str>,
    pub order: Option<&'a str>,
}

fn should_auto_heal_search(
    root_path: &str,
    page: i64,
    search_cfg: &crate::config::SearchConfig,
) -> bool {
    search_cfg.is_allow_auto_heal_on_empty()
        && (search_cfg.is_allow_auto_heal_on_root() || root_path != "/")
        && (!search_cfg.is_auto_heal_only_first_page() || page <= 1)
}

impl FileManagerService {
    async fn should_show_thumbnail_directories(
        &self,
        context: &RequestContext,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        let vfs_cfg = yh_filemanager_vfs_storage_hub::config::get_vfs_hub_config().await;
        let thumb_cfg = vfs_cfg.get_thumbnail();
        if !thumb_cfg.is_allow_user_show_hidden_thumbnail_dirs() {
            return Ok(thumb_cfg.is_default_show_thumbnail_directories());
        }
        let Some(user_id) = context.user_id.as_deref() else {
            return Ok(thumb_cfg.is_default_show_thumbnail_directories());
        };
        let role_id = context
            .user_info
            .as_ref()
            .map(|info| info.role_id.to_string())
            .unwrap_or_else(|| "0".to_string());
        let settings = self
            .storage_hub
            .ensure_user_settings(&self.db, user_id, &role_id)
            .await?;
        Ok(settings.show_thumbnail_directories)
    }


    pub async fn list_files_paginated(
        &self,
        context: &RequestContext,
        path: &str,
        params: PaginationParams,
    ) -> Result<PaginatedFileResult, Box<dyn std::error::Error>> {
        let logical_path_str = crate::utils::normalize_logical_path(path);
        if logical_path_str.contains("/.recycle_bin/") || logical_path_str.ends_with("/.recycle_bin") {
            return Err("Access denied: Cannot browse recycle bin directly".into());
        }
        let storage = self.get_storage_for_user(context).await?;
        let show_thumbnail_directories = self.should_show_thumbnail_directories(context).await?;

        let vfs_params = yh_filemanager_vfs_storage_hub::vfs::VfsPaginationParams {
            page: params.page,
            page_size: params.page_size,
            sort_by: params.sort_by.as_deref(),
            order: params.order.as_deref(),
            keyword: params.keyword.as_deref(),
        };
        let (entries, total) = storage
            .list_files_paginated_with_sort(&logical_path_str, vfs_params)
            .await?;
        let mut files: Vec<FileInfo> = entries
            .into_iter()
            .filter(|e| !is_hidden_entry(&e.path, e.name.as_ref(), show_thumbnail_directories))
            .map(vfs_info_to_file_info)
            .collect();

        if params.check_share.is_some_and(|v| v) && !files.is_empty() {
            let user_id = context.user_id.as_deref().ok_or("User not authenticated")?;
            let paths: Vec<String> = files.iter().map(|f| f.path.to_owned()).collect();
            let index_service: Arc<
                yh_filemanager_vfs_storage_hub::business::services::FileIndexService,
            > = self.get_index_service().await?;
            let share_map = index_service
                .get_active_shares_for_paths(user_id, &paths)
                .await?;
            for file in &mut files {
                let (active, direct) = share_map.get(&file.path).copied().unwrap_or((false, false));
                file.has_active_share = Some(active);
                file.has_active_direct = Some(direct);
            }
        }
        if let Some(user_id) = context.user_id.as_deref() {
            annotate_file_infos_for_user(self.db.as_ref(), user_id, &mut files).await?;
        }
        Ok(PaginatedFileResult {
            files,
            page: params.page,
            page_size: params.page_size,
            total,
        })
    }

    pub async fn list_files(
        &self,
        context: &RequestContext,
        path: &str,
    ) -> Result<Vec<FileInfo>, Box<dyn std::error::Error>> {
        let logical_path_str = crate::utils::normalize_logical_path(path);
        if logical_path_str.contains("/.recycle_bin/") || logical_path_str.ends_with("/.recycle_bin") {
            return Err("Access denied: Cannot browse recycle bin directly".into());
        }
        let storage = self.get_storage_for_user(context).await?;
        let show_thumbnail_directories = self.should_show_thumbnail_directories(context).await?;
        let entries = storage.list(&logical_path_str).await?;
        let files: Vec<FileInfo> = entries
            .into_iter()
            .filter(|e| !is_hidden_entry(&e.path, e.name.as_ref(), show_thumbnail_directories))
            .map(vfs_info_to_file_info)
            .collect();
        let mut files = files;
        if let Some(user_id) = context.user_id.as_deref() {
            annotate_file_infos_for_user(self.db.as_ref(), user_id, &mut files).await?;
        }
        Ok(files)
    }

    pub async fn search_files_paginated(
        &self,
        context: &RequestContext,
        params: SearchFilesParams<'_>,
    ) -> Result<PaginatedFileResult, Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let show_thumbnail_directories = self.should_show_thumbnail_directories(context).await?;
        let user_id = context.user_id.as_deref().ok_or("User not authenticated")?;
        let search_service = IndexedSearchService::new(Arc::clone(&self.db));
        let root_path = params.root_path.unwrap_or("/");
        let search_cfg = if let Some(config) = crate::config::get_file_manager_config() {
            let read_guard = config.read().await;
            read_guard.file_manager_api.get_search().clone()
        } else {
            return Err("File manager config is not initialized".into());
        };
        let heal_if_empty = should_auto_heal_search(root_path, params.page, &search_cfg);
        let (entries, total) = search_service
            .search_with_storage(
                storage.as_ref(),
                user_id,
                IndexedSearchQuery {
                    root_path,
                    keyword: Some(params.keyword),
                    include_path_keyword: true,
                    include_original_path_keyword: false,
                    favorites_only: false,
                    trashed_only: false,
                    favorite_color: None,
                    nextcloud_file_numeric_id: None,
                    media_kind: None,
                    modified_between: None,
                    sort_by: params.sort_by,
                    order: params.order,
                    page: params.page,
                    page_size: params.page_size,
                    heal_if_empty,
                },
            )
            .await?;
        let files: Vec<FileInfo> = entries
            .into_iter()
            .filter(|e| !is_hidden_entry(&e.path, e.name.as_str(), show_thumbnail_directories))
            .map(file_index_to_file_info)
            .collect();
        let mut files = files;
        if let Some(user_id) = context.user_id.as_deref() {
            annotate_file_infos_for_user(self.db.as_ref(), user_id, &mut files).await?;
        }
        Ok(PaginatedFileResult {
            files,
            page: params.page,
            page_size: params.page_size,
            total,
        })
    }
    pub async fn search_files(
        &self,
        context: &RequestContext,
        keyword: &str,
    ) -> Result<Vec<FileInfo>, Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let show_thumbnail_directories = self.should_show_thumbnail_directories(context).await?;
        let mut all_entries = Vec::new();
        let mut page = 1_i64;
        let page_size = search_stream_page_size();
        loop {
            let (entries, total) = storage
                .search_files_paginated(keyword, page, page_size)
                .await?;
            let batch_len = entries.len() as i64;
            all_entries.extend(entries);
            if batch_len < page_size || (page * page_size) >= total {
                break;
            }
            page += 1;
        }
        let results: Vec<FileInfo> = all_entries
            .into_iter()
            .filter(|e| !is_hidden_entry(&e.path, e.name.as_ref(), show_thumbnail_directories))
            .map(vfs_info_to_file_info)
            .collect();
        let mut results = results;
        if let Some(user_id) = context.user_id.as_deref() {
            annotate_file_infos_for_user(self.db.as_ref(), user_id, &mut results).await?;
        }
        Ok(results)
    }

    pub async fn list_recycle_bin(
        &self,
        context: &RequestContext,
        page: u64,
        page_size: u64,
        sort_by: Option<String>,
        order: Option<String>,
        keyword: Option<String>,
    ) -> Result<(Vec<FileInfo>, u64), Box<dyn std::error::Error>> {
        let storage = self.get_storage_for_user(context).await?;
        let show_thumbnail_directories = self.should_show_thumbnail_directories(context).await?;
        let user_id = context.user_id.as_deref().ok_or("User not authenticated")?;
        let search_service = IndexedSearchService::new(Arc::clone(&self.db));
        let (entries, total) = search_service
            .search_with_storage(
                storage.as_ref(),
                user_id,
                IndexedSearchQuery {
                    root_path: "/",
                    keyword: keyword.as_deref(),
                    include_path_keyword: true,
                    include_original_path_keyword: true,
                    favorites_only: false,
                    trashed_only: true,
                    favorite_color: None,
                    nextcloud_file_numeric_id: None,
                    media_kind: None,
                    modified_between: None,
                    sort_by: sort_by.as_deref(),
                    order: order.as_deref(),
                    page: page as i64,
                    page_size: page_size as i64,
                    heal_if_empty: false,
                },
            )
            .await?;
        let mut list: Vec<FileInfo> = entries
            .into_iter()
            .filter(|e| !is_hidden_entry(&e.path, e.name.as_str(), show_thumbnail_directories))
            .map(file_index_to_file_info)
            .collect();
        if let Some(user_id) = context.user_id.as_deref() {
            annotate_file_infos_for_user(self.db.as_ref(), user_id, &mut list).await?;
        }
        Ok((list, total as u64))
    }
}

fn is_hidden_entry(path: &str, name: &str, show_thumbnail_directories: bool) -> bool {
    if name == ".recycle_bin" || name == ".protected" {
        return true;
    }
    if !show_thumbnail_directories
        && (name == ".fileuni-thumbnail" || name == ".thumbs" || name == ".thumbs_cache")
    {
        return true;
    }
    if path.starts_with("/.protected") {
        return true;
    }
    if !show_thumbnail_directories
        && (path.contains("/.fileuni-thumbnail/")
            || path.contains("/.thumbs/")
            || path.starts_with("/.thumbs_cache"))
    {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::should_auto_heal_search;
    use crate::config::SearchConfig;

    fn make_search_config(
        allow_auto_heal_on_empty: bool,
        allow_auto_heal_on_root: bool,
        auto_heal_only_first_page: bool,
    ) -> SearchConfig {
        SearchConfig {
            rate_limit_window_secs: Some(60),
            rate_limit_max_requests_per_user: Some(20),
            min_keyword_chars: Some(2),
            max_page_size: Some(100),
            allow_auto_heal_on_empty: Some(allow_auto_heal_on_empty),
            allow_auto_heal_on_root: Some(allow_auto_heal_on_root),
            auto_heal_only_first_page: Some(auto_heal_only_first_page),
        }
    }

    #[test]
    fn auto_heal_is_disabled_when_feature_is_off() {
        let cfg = make_search_config(false, false, true);
        assert!(!should_auto_heal_search("/docs", 1, &cfg));
    }

    #[test]
    fn auto_heal_blocks_root_when_root_heal_is_disabled() {
        let cfg = make_search_config(true, false, true);
        assert!(!should_auto_heal_search("/", 1, &cfg));
        assert!(should_auto_heal_search("/docs", 1, &cfg));
    }

    #[test]
    fn auto_heal_only_allows_first_page_when_configured() {
        let cfg = make_search_config(true, true, true);
        assert!(should_auto_heal_search("/", 1, &cfg));
        assert!(!should_auto_heal_search("/", 2, &cfg));
    }
}
