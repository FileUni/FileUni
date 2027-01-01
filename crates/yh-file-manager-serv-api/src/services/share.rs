use crate::services::types::FileManagerService;
use crate::services::upload_download::limit_io_stream_by_bytes;
use bytes::Bytes;
use futures::StreamExt;
use futures::stream::BoxStream;
use sea_orm::EntityTrait;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use utoipa::ToSchema;
use yh_api_middlewares::request_context::RequestContext;
use yh_filemanager_vfs_storage_hub::business::entities::{file_index, file_share};
use yh_filemanager_vfs_storage_hub::business::services::ShareService;
use yh_filemanager_vfs_storage_hub::business::services::shares::{
    CreateShareParams, SharePermissions, ShareQueryOptions, UpdateShareParams,
    UpdateSharePermissions,
};
use yh_filemanager_vfs_storage_hub::utils::{
    is_direct_share_name_allowed, is_direct_share_path_allowed, resolve_share_descendant_path,
};
use yh_filemanager_vfs_storage_hub::{VfsFileInfo, vfs::error::VfsError};
use yh_user_center::models::users;

type IoByteStream = BoxStream<'static, Result<Bytes, std::io::Error>>;
type VfsByteStream = BoxStream<'static, Result<Bytes, VfsError>>;

#[derive(Debug)]
pub struct CreateFileShareOptions {
    pub password: Option<String>,
    pub expire_days: Option<u64>,
    pub max_downloads: Option<i64>,
    pub permissions: SharePermissions,
}

#[derive(Debug)]
pub struct UpdateFileShareOptions {
    pub password: Option<Option<String>>,
    pub expire_days: Option<Option<u64>>,
    pub max_downloads: Option<Option<i64>>,
    pub permissions: UpdateSharePermissions,
}

#[derive(Debug, Clone)]
pub struct ShareListParams {
    pub page: u64,
    pub page_size: u64,
    pub keyword: Option<String>,
    pub sort_by: Option<String>,
    pub order: Option<String>,
    pub has_password: Option<bool>,
    pub enable_direct: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ShareListItem {
    #[schema(example = "Ab12Cd34")]
    pub id: String,
    #[schema(example = "file-index-id")]
    pub file_index_id: String,
    #[schema(example = "user-id")]
    pub user_id: String,
    #[schema(example = "demo.txt")]
    pub name: String,
    #[schema(example = "/Docs/demo.txt")]
    pub path: String,
    #[schema(example = false)]
    pub is_dir: bool,
    #[schema(example = 1024)]
    pub size: i64,
    #[schema(example = "2026-03-29T12:34:56+00:00")]
    pub modified: String,
    #[schema(example = 0)]
    pub favorite_color: i32,
    #[schema(example = "demo.txt")]
    pub file_name: String,
    #[schema(example = "/Docs/demo.txt")]
    pub file_path: String,
    #[schema(example = 5)]
    pub view_count: i64,
    pub max_downloads: Option<i64>,
    #[schema(example = true)]
    pub is_public: bool,
    #[schema(example = false)]
    pub enable_direct: bool,
    #[schema(example = false)]
    pub can_upload: bool,
    #[schema(example = false)]
    pub can_update_no_create: bool,
    #[schema(example = false)]
    pub can_delete: bool,
    #[schema(example = false)]
    pub has_password: bool,
    pub expire_at: Option<String>,
    #[schema(example = "2026-03-29T12:00:00+00:00")]
    pub created_at: String,
    pub note: Option<String>,
    pub label: Option<String>,
    pub attributes: Option<String>,
    #[schema(example = false)]
    pub hide_download: bool,
    pub snapshot_path: Option<String>,
    pub snapshot_name: Option<String>,
    pub snapshot_is_dir: Option<bool>,
    #[schema(example = false)]
    pub is_deleted: bool,
}

fn resolve_share_relative_target(base_path: &str, requested_path: &str) -> Result<String, String> {
    if requested_path.trim().is_empty() || requested_path.trim() == "/" {
        return Err("INVALID_PATH".into());
    }
    let resolved =
        resolve_share_descendant_path(base_path, requested_path, true).map_err(str::to_string)?;
    let normalized_base = if base_path.trim().is_empty() || base_path == "/" {
        "/"
    } else {
        base_path.trim_end_matches('/')
    };
    if resolved == normalized_base {
        return Err("INVALID_PATH".into());
    }
    Ok(resolved)
}

fn resolve_share_browse_path(
    base_path: &str,
    sub_path: &str,
    is_dir: bool,
) -> Result<String, String> {
    resolve_share_descendant_path(base_path, sub_path, is_dir).map_err(str::to_string)
}

fn resolve_direct_share_path(
    base_path: &str,
    sub_path: &str,
    is_dir: bool,
) -> Result<String, String> {
    resolve_share_descendant_path(base_path, sub_path, is_dir).map_err(str::to_string)
}

fn into_vfs_stream(stream: IoByteStream) -> VfsByteStream {
    Box::pin(stream.map(|result| result.map_err(|e| VfsError::Internal(e.to_string()))))
}

fn into_io_stream(stream: VfsByteStream) -> IoByteStream {
    Box::pin(stream.map(|result| result.map_err(|e| std::io::Error::other(e.to_string()))))
}

fn directory_listing_display_name(item: &VfsFileInfo) -> String {
    if item.is_dir {
        let mut name = String::with_capacity(item.name.len() + 1);
        name.push_str(item.name.as_ref());
        name.push('/');
        name
    } else {
        item.name.to_string()
    }
}

fn directory_listing_size(item: &VfsFileInfo) -> String {
    if item.is_dir {
        "-".to_string()
    } else if item.size < 1024 {
        format!("{} B", item.size)
    } else if item.size < 1024 * 1024 {
        format!("{:.1} K", item.size as f64 / 1024.0)
    } else {
        format!("{:.1} M", item.size as f64 / 1024.0 / 1024.0)
    }
}

fn directory_listing_href(sub_path: &str, item_name: &str) -> String {
    let sub_path = sub_path.trim_matches('/');
    let logical = if sub_path.is_empty() {
        item_name.to_owned()
    } else {
        format!("{}/{}", sub_path, item_name)
    };
    crate::utils::encode_path_for_url(logical.as_str())
}

fn validate_active_share_file(
    share: &file_share::Model,
    file: &file_index::Model,
) -> Result<(), String> {
    if file.file_trashed_at.is_some() || file.path.contains("/.recycle_bin/") || file.path.ends_with("/.recycle_bin") {
        return Err("NOT_FOUND".into());
    }
    if let Some(exp) = share.expire_at
        && exp < chrono::Utc::now()
    {
        return Err("EXPIRED".into());
    }
    if let Some(max) = share.max_downloads
        && max > 0
        && share.view_count >= max
    {
        return Err("EXPIRED".into());
    }
    Ok(())
}

fn verify_share_password_or(
    share: &file_share::Model,
    password: Option<&str>,
    error: &'static str,
) -> Result<(), String> {
    if let Some(stored_hash) = &share.password {
        if let Some(value) = password
            && ShareService::verify_password(stored_hash, value)
        {
            return Ok(());
        }
        return Err(error.into());
    }
    Ok(())
}

fn public_entry_info_json(info: VfsFileInfo) -> serde_json::Value {
    serde_json::json!({
        "name": info.name,
        "path": info.path,
        "is_dir": info.is_dir,
        "size": info.size,
        "modified": info.modified
    })
}

async fn load_share_file(
    db: &sea_orm::DatabaseConnection,
    share_id: &str,
) -> Result<(file_share::Model, file_index::Model), String> {
    let (share, file_opt) = ShareService::get_share(db, share_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("NOT_FOUND")?;
    let file = file_opt.ok_or("FILE_GONE")?;
    Ok((share, file))
}

async fn share_owner_is_admin(
    db: &sea_orm::DatabaseConnection,
    user_id: &str,
) -> Result<bool, String> {
    let Ok(owner_id) = yh_user_center::utils::parse_user_id(user_id) else {
        return Ok(false);
    };
    let owner = users::Entity::find_by_id(owner_id)
        .one(db)
        .await
        .map_err(|e| e.to_string())?;
    Ok(owner.is_some_and(|user| user.role_id == 0))
}

fn build_share_list_entry(
    share: file_share::Model,
    file_opt: Option<file_index::Model>,
) -> ShareListItem {
    let file_share::Model {
        id,
        file_index_id,
        user_id,
        password,
        expire_at,
        view_count,
        max_downloads,
        is_public,
        enable_direct,
        can_upload,
        can_update_no_create,
        can_delete,
        note,
        label,
        attributes,
        hide_download,
        snapshot_path,
        snapshot_name,
        snapshot_is_dir,
        is_deleted,
        created_at,
    } = share;
    let (name, path, is_dir, size, modified, favorite_color) = if let Some(file) = file_opt {
        (
            file.name,
            file.path,
            file.is_dir,
            file.size,
            file.file_updated_at
                .unwrap_or(file.row_updated_at)
                .to_rfc3339(),
            file.favorite_color,
        )
    } else {
        let path = snapshot_path.clone().unwrap_or_default();
        let name = snapshot_name.clone().unwrap_or_else(|| {
            std::path::Path::new(path.as_str())
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("file")
                .to_string()
        });
        (
            name,
            path,
            snapshot_is_dir.unwrap_or(false),
            0,
            created_at.to_rfc3339(),
            0,
        )
    };
    let file_name = name.clone();
    let file_path = path.clone();

    ShareListItem {
        id,
        file_index_id,
        user_id,
        file_name,
        file_path,
        name,
        path,
        is_dir,
        size,
        modified,
        favorite_color,
        view_count,
        max_downloads,
        is_public,
        enable_direct,
        can_upload,
        can_update_no_create,
        can_delete,
        has_password: password.is_some(),
        expire_at: expire_at.map(|value| value.to_rfc3339()),
        created_at: created_at.to_rfc3339(),
        note,
        label,
        attributes,
        hide_download,
        snapshot_path,
        snapshot_name,
        snapshot_is_dir,
        is_deleted,
    }
}

impl FileManagerService {
    pub async fn create_file_share(
        &self,
        context: &RequestContext,
        path: &str,
        options: CreateFileShareOptions,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        let user_id = context.user_id.as_ref().ok_or("User not authenticated")?;
        let index_service = self.get_index_service().await?;
        let index_entry = if let Some(entry) = index_service
            .get_file_metadata(user_id.as_ref(), path)
            .await?
        {
            entry
        } else {
            let storage = self.get_storage_for_user(context).await?;
            let info = storage.stat(path).await?;
            index_service
                .upsert_file(user_id.as_ref(), path, &info)
                .await?
        };
        let permissions = if index_entry.is_dir {
            options.permissions
        } else {
            SharePermissions {
                enable_direct: options.permissions.enable_direct,
                ..SharePermissions::default()
            }
        };

        let share = ShareService::create_share(
            &self.db,
            CreateShareParams {
                user_id,
                file_index_id: &index_entry.id,
                password: options.password,
                expire_days: options.expire_days,
                max_downloads: options.max_downloads,
                permissions,
                note: None,
                label: None,
                attributes: None,
                hide_download: false,
            },
        )
        .await?;
        Ok(serde_json::to_value(share)?)
    }

    pub async fn update_file_share(
        &self,
        context: &RequestContext,
        share_id: &str,
        options: UpdateFileShareOptions,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        let user_id = context.user_id.as_ref().ok_or("User not authenticated")?;
        let (existing_share, file_opt) = ShareService::get_share(&self.db, share_id)
            .await?
            .ok_or("Share not found")?;
        if existing_share.user_id != user_id.as_ref() {
            return Err("Share not found".into());
        }
        let is_dir = file_opt.map(|f| f.is_dir).is_some_and(|v| v);
        let effective_permissions = if is_dir {
            options.permissions
        } else {
            UpdateSharePermissions {
                enable_direct: options.permissions.enable_direct,
                ..UpdateSharePermissions::default()
            }
        };
        let share = ShareService::update_share(
            &self.db,
            UpdateShareParams {
                user_id,
                id: share_id,
                password: options.password,
                expire_days: options.expire_days,
                max_downloads: options.max_downloads,
                permissions: effective_permissions,
                note: None,
                label: None,
                attributes: None,
                hide_download: None,
            },
        )
        .await?;
        Ok(serde_json::to_value(share)?)
    }

    pub async fn list_my_shares_paginated(
        &self,
        context: &RequestContext,
        params: ShareListParams,
    ) -> Result<(Vec<ShareListItem>, u64), Box<dyn std::error::Error>> {
        let user_id = context.user_id.as_ref().ok_or("User not authenticated")?;
        let query_options = ShareQueryOptions {
            page: params.page,
            page_size: params.page_size,
            keyword: params.keyword,
            sort_by: params.sort_by,
            order: params.order,
            has_password: params.has_password,
            enable_direct: params.enable_direct,
        };
        let (results, total) =
            ShareService::list_user_shares_paginated(&self.db, user_id, query_options).await?;
        let list = results
            .into_iter()
            .map(|(share, file_opt)| build_share_list_entry(share, file_opt))
            .collect::<Vec<_>>();
        Ok((list, total))
    }
    pub async fn list_my_shares(
        &self,
        context: &RequestContext,
    ) -> Result<Vec<ShareListItem>, Box<dyn std::error::Error>> {
        let params = ShareListParams {
            page: 1,
            page_size: 1000,
            sort_by: None,
            order: None,
            keyword: None,
            has_password: None,
            enable_direct: None,
        };
        let (items, _) = self.list_my_shares_paginated(context, params).await?;
        Ok(items)
    }
    pub async fn delete_share(
        &self,
        context: &RequestContext,
        share_id: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let user_id = context.user_id.as_ref().ok_or("User not authenticated")?;
        ShareService::delete_share(&self.db, user_id, share_id).await?;
        Ok(())
    }

    pub async fn clear_all_user_shares(
        &self,
        context: &RequestContext,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let user_id = context.user_id.as_ref().ok_or("User not authenticated")?;
        ShareService::delete_all_user_shares(&self.db, user_id).await?;
        Ok(())
    }
    pub async fn get_public_share(
        &self,
        share_id: &str,
        password: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let hub_config = yh_filemanager_vfs_storage_hub::get_vfs_hub_config().await;
        let (share, file) = load_share_file(&self.db, share_id).await?;
        validate_active_share_file(&share, &file)?;
        verify_share_password_or(&share, password, "PASSWORD_REQUIRED")?;
        Ok(serde_json::json!({
            "id": share.id,
            "file_name": file.name,
            "is_dir": file.is_dir,
            "created_at": share.created_at,
            "is_public": share.is_public,
            "enable_direct": share.enable_direct,
            "can_upload": share.can_upload,
            "can_update_no_create": share.can_update_no_create,
            "can_delete": share.can_delete,
            "expire_at": share.expire_at,
            "view_count": share.view_count,
            "seo_noindex": hub_config.get_file_share().is_isdisable_seacher_engine()
        }))
    }

    pub async fn public_share_upload_stream(
        &self,
        share_id: &str,
        requested_path: &str,
        password: Option<&str>,
        stream: BoxStream<'static, Result<Bytes, std::io::Error>>,
    ) -> Result<serde_json::Value, String> {
        let (share, base_file) = load_share_file(&self.db, share_id).await?;
        validate_active_share_file(&share, &base_file)?;
        if !base_file.is_dir {
            return Err("NOT_A_DIRECTORY".into());
        }
        if !share.can_upload {
            return Err("UPLOAD_FORBIDDEN".into());
        }
        verify_share_password_or(&share, password, "PASSWORD_REQUIRED")?;
        let full_path = resolve_share_relative_target(&base_file.path, requested_path)?;
        let max_size = self.get_max_upload_file_size().await;
        let storage = self
            .get_storage_by_user_id(&share.user_id)
            .await
            .map_err(|e| e.to_string())?;
        match storage.stat(&full_path).await {
            Ok(_) => return Err("ALREADY_EXISTS".into()),
            Err(VfsError::NotFound(_)) => {}
            Err(e) => return Err(e.to_string()),
        }
        let vfs_stream = into_vfs_stream(limit_io_stream_by_bytes(stream, max_size));
        let info = storage
            .write_stream(&full_path, vfs_stream)
            .await
            .map_err(|e| e.to_string())?;
        Ok(public_entry_info_json(info))
    }

    pub async fn public_share_update_stream(
        &self,
        share_id: &str,
        requested_path: &str,
        password: Option<&str>,
        stream: BoxStream<'static, Result<Bytes, std::io::Error>>,
    ) -> Result<serde_json::Value, String> {
        let (share, base_file) = load_share_file(&self.db, share_id).await?;
        validate_active_share_file(&share, &base_file)?;
        if !base_file.is_dir {
            return Err("NOT_A_DIRECTORY".into());
        }
        if !share.can_update_no_create {
            return Err("UPDATE_FORBIDDEN".into());
        }
        verify_share_password_or(&share, password, "PASSWORD_REQUIRED")?;
        let full_path = resolve_share_relative_target(&base_file.path, requested_path)?;
        let max_size = self.get_max_upload_file_size().await;
        let storage = self
            .get_storage_by_user_id(&share.user_id)
            .await
            .map_err(|e| e.to_string())?;
        let entry = match storage.stat(&full_path).await {
            Ok(entry) => entry,
            Err(VfsError::NotFound(_)) => {
                return Err("NOT_FOUND".into());
            }
            Err(e) => return Err(e.to_string()),
        };
        if entry.is_dir {
            return Err("DIRECTORY_OPERATION_NOT_ALLOWED".into());
        }
        let vfs_stream = into_vfs_stream(limit_io_stream_by_bytes(stream, max_size));
        let info = storage
            .write_stream(&full_path, vfs_stream)
            .await
            .map_err(|e| e.to_string())?;
        Ok(public_entry_info_json(info))
    }

    pub async fn public_share_delete_entry(
        &self,
        share_id: &str,
        requested_path: &str,
        password: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let (share, base_file) = load_share_file(&self.db, share_id).await?;
        validate_active_share_file(&share, &base_file)?;
        if !base_file.is_dir {
            return Err("NOT_A_DIRECTORY".into());
        }
        if !share.can_delete {
            return Err("DELETE_FORBIDDEN".into());
        }
        verify_share_password_or(&share, password, "PASSWORD_REQUIRED")?;
        let full_path = resolve_share_relative_target(&base_file.path, requested_path)?;
        let storage = self
            .get_storage_by_user_id(&share.user_id)
            .await
            .map_err(|e| e.to_string())?;
        match storage.stat(&full_path).await {
            Ok(_) => {}
            Err(VfsError::NotFound(_)) => {
                return Err("NOT_FOUND".into());
            }
            Err(e) => return Err(e.to_string()),
        }
        let info = storage
            .move_to_trash(&full_path)
            .await
            .map_err(|e| e.to_string())?;
        Ok(public_entry_info_json(info))
    }
    pub async fn get_share_content_stream(
        &self,
        share_id: &str,
        password: Option<&str>,
    ) -> Result<
        (
            futures::stream::BoxStream<'static, Result<bytes::Bytes, std::io::Error>>,
            String,
            String,
        ),
        String,
    > {
        let (share, file) = load_share_file(&self.db, share_id).await?;
        validate_active_share_file(&share, &file)?;
        verify_share_password_or(&share, password, "PASSWORD_REQUIRED")?;
        if file.is_dir {
            return Err("NOT_A_DIRECTORY".into());
        }
        let storage = self
            .get_storage_by_user_id(&share.user_id)
            .await
            .map_err(|e| e.to_string())?;
        let (stream, info) = storage
            .read_stream(&file.path)
            .await
            .map_err(|e| e.to_string())?;
        let _ = ShareService::increment_view_count(&self.db, share_id).await;
        use futures::StreamExt;
        Ok((
            Box::pin(stream.map(|r| r.map_err(|e| std::io::Error::other(e.to_string())))),
            mime_guess::from_path(&file.path)
                .first_or_octet_stream()
                .to_string(),
            info.name.to_string(),
        ))
    }

    pub async fn get_share_direct_content(
        &self,
        share_id: &str,
        sub_path: &str,
        password: Option<&str>,
    ) -> Result<
        (
            futures::stream::BoxStream<'static, Result<bytes::Bytes, std::io::Error>>,
            String,
            Option<String>,
        ),
        String,
    > {
        let hub_config = yh_filemanager_vfs_storage_hub::get_vfs_hub_config().await;
        let (share, base_file) = load_share_file(&self.db, share_id).await?;
        validate_active_share_file(&share, &base_file)?;


        let is_admin = share_owner_is_admin(self.db.as_ref(), &share.user_id).await?;
        if !hub_config.get_file_share().is_enable_user_direct_share() && !is_admin {
            return Err("FORBIDDEN".into());
        }
        if !share.enable_direct {
            return Err("FORBIDDEN".into());
        }
        verify_share_password_or(&share, password, "UNAUTHORIZED")?;
        if !base_file.is_dir && !is_direct_share_name_allowed(base_file.name.as_ref()) {
            return Err("NOT_FOUND".into());
        }
        if !is_direct_share_path_allowed(sub_path) {
            return Err("NOT_FOUND".into());
        }

        let full_path = resolve_direct_share_path(&base_file.path, sub_path, base_file.is_dir)?;
        let storage = self
            .get_storage_by_user_id(&share.user_id)
            .await
            .map_err(|e| e.to_string())?;
        let entry = storage
            .stat(&full_path)
            .await
            .map_err(|e: yh_filemanager_vfs_storage_hub::vfs::error::VfsError| e.to_string())?;
        if entry.is_dir {

            let entries = storage.list(&full_path).await.map_err(|e| e.to_string())?;
            let mut html =
                String::with_capacity(entries.len().saturating_mul(160).saturating_add(1024));
            let _ = write!(
                html,
                "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Index of {}</title>",
                crate::utils::escape_html(sub_path)
            );

            html.push_str(
                "<style>
                body { font-family: monospace; background: #fff; color: #000; padding: 20px; line-height: 1.2; }
                h1 { font-size: 24px; margin: 0 0 10px 0; border-bottom: 1px solid #ccc; padding-bottom: 10px; }
                table { width: 100%; border-collapse: collapse; }
                th { text-align: left; padding: 5px 10px; border-bottom: 1px solid #000; }
                td { padding: 3px 10px; }
                tr:hover td { background: #f0f0f0; }
                a { color: #0000ee; text-decoration: none; }
                a:hover { text-decoration: underline; }
                .size, .date { white-space: nowrap; text-align: right; }
                footer { margin-top: 20px; border-top: 1px solid #ccc; padding-top: 10px; font-size: 12px; color: #666; }
            </style></head><body><h1>Index of /",
            );
            html.push_str(crate::utils::escape_html(sub_path.trim_start_matches('/')).as_str());
            html.push_str("</h1><table><thead><tr><th>Name</th><th class=\"size\">Size</th><th class=\"date\">Last Modified</th></tr></thead><tbody>");

            if !sub_path.is_empty() && sub_path != "/" {
                let parent_path =
                    if let Some(last_slash) = sub_path.trim_end_matches('/').rfind('/') {
                        if let Some(path) = sub_path.get(..=last_slash) {
                            path
                        } else {
                            yh_console_log::yhlog(
                                "warn",
                                "share direct listing: invalid parent path slice, fallback to root",
                            );
                            "/"
                        }
                    } else {
                        "/"
                    };

                let parent_href = crate::utils::encode_path_for_url(parent_path);
                let _ = write!(
                    html,
                    "<tr><td colspan=\"3\"><a href=\"/api/v1/file/public/direct/{}/{}\">.. (Parent Directory)</a></td></tr>",
                    share_id, parent_href
                );
            }
            for item in entries {
                let display_name = directory_listing_display_name(&item);
                let size_str = directory_listing_size(&item);
                let modified_str = item
                    .modified
                    .map(|m| m.format("%Y-%m-%d %H:%M").to_string())
                    .unwrap_or_else(|| "-".to_string());
                let escaped_name = crate::utils::escape_html(display_name.as_str());
                let escaped_size = crate::utils::escape_html(size_str.as_str());
                let escaped_modified = crate::utils::escape_html(modified_str.as_str());
                if is_direct_share_name_allowed(item.name.as_ref()) {
                    let href = directory_listing_href(sub_path, item.name.as_ref());
                    let _ = write!(
                        html,
                        "<tr><td><a href=\"/api/v1/file/public/direct/{}/{}\">{}</a></td><td class=\"size\">{}</td><td class=\"date\">{}</td></tr>",
                        share_id, href, escaped_name, escaped_size, escaped_modified
                    );
                } else {
                    let _ = write!(
                        html,
                        "<tr><td>{} <span style=\"opacity:0.5\">(direct access unavailable)</span></td><td class=\"size\">{}</td><td class=\"date\">{}</td></tr>",
                        escaped_name, escaped_size, escaped_modified
                    );
                }
            }
            html.push_str("</tbody></table><footer>FILEUNI VFS HUB SERVER</footer></body></html>");
            let stream: IoByteStream = Box::pin(futures::stream::once(async move {
                Ok(bytes::Bytes::from(html))
            }));
            return Ok((stream, "text/html; charset=utf-8".into(), None));
        }

        let (stream, _info) = storage
            .read_stream(&full_path)
            .await
            .map_err(|e: yh_filemanager_vfs_storage_hub::vfs::error::VfsError| e.to_string())?;
        let mime = mime_guess::from_path(&full_path)
            .first_or_octet_stream()
            .to_string();
        let _ = ShareService::increment_view_count(&self.db, share_id).await;
        Ok((into_io_stream(stream), mime, Some(entry.name.to_string())))
    }

    pub async fn list_share_contents(
        &self,
        share_id: &str,
        sub_path: &str,
        password: Option<&str>,
    ) -> Result<Vec<yh_filemanager_vfs_storage_hub::vfs::VfsFileInfo>, String> {
        let (share, base_file) = load_share_file(&self.db, share_id).await?;
        validate_active_share_file(&share, &base_file)?;
        verify_share_password_or(&share, password, "PASSWORD_REQUIRED")?;

        let full_path = resolve_share_browse_path(&base_file.path, sub_path, base_file.is_dir)?;
        let storage = self
            .get_storage_by_user_id(&share.user_id)
            .await
            .map_err(|e| e.to_string())?;
        let entries = storage
            .list(&full_path)
            .await
            .map_err(|e: yh_filemanager_vfs_storage_hub::vfs::error::VfsError| e.to_string())?;

        let root_path = base_file.path.trim_end_matches('/');
        let mut relative_entries = Vec::new();
        for mut entry in entries {
            let entry_path = entry.path.as_ref();
            if entry_path.starts_with(root_path) {

                let rel = match entry_path.strip_prefix(root_path) {
                    Some(v) => v,
                    None => entry_path,
                };
                entry.path = std::sync::Arc::from(if rel.is_empty() { "/" } else { rel });
            }
            relative_entries.push(entry);
        }
        Ok(relative_entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn sample_share() -> file_share::Model {
        file_share::Model {
            id: "share1234".to_string(),
            file_index_id: "file-1".to_string(),
            user_id: "user-1".to_string(),
            password: Some("hashed".to_string()),
            expire_at: None,
            view_count: 3,
            max_downloads: Some(9),
            is_public: false,
            enable_direct: true,
            can_upload: false,
            can_update_no_create: false,
            can_delete: false,
            note: Some("note".to_string()),
            label: Some("label".to_string()),
            attributes: Some("{}".to_string()),
            hide_download: false,
            snapshot_path: Some("/Docs/demo.txt".to_string()),
            snapshot_name: Some("demo.txt".to_string()),
            snapshot_is_dir: Some(false),
            is_deleted: false,
            created_at: Utc::now().into(),
        }
    }

    #[test]
    fn build_share_list_entry_uses_indexed_file_when_available() {
        let share = sample_share();
        let file = file_index::Model {
            id: "file-1".to_string(),
            user_id: "user-1".to_string(),
            parent_path: "/Docs".to_string(),
            name: "indexed.txt".to_string(),
            path: "/Docs/indexed.txt".to_string(),
            is_dir: false,
            mount_id: None,
            storage_id: None,
            backend_type: None,
            backend_key: None,
            size: 42,
            physical_size: None,
            etag: None,
            protected_meta: None,
            file_created_at: None,
            file_updated_at: Some(Utc::now().into()),
            file_trashed_at: None,
            row_created_at: Utc::now().into(),
            row_updated_at: Utc::now().into(),
            row_deleted_at: None,
            favorite_color: 7,
            original_path: None,
            remark: None,
        };

        let item = build_share_list_entry(share, Some(file));
        assert_eq!(item.name, "indexed.txt");
        assert_eq!(item.path, "/Docs/indexed.txt");
        assert_eq!(item.favorite_color, 7);
        assert!(item.has_password);
    }

    #[test]
    fn build_share_list_entry_falls_back_to_snapshot() {
        let share = sample_share();
        let item = build_share_list_entry(share, None);

        assert_eq!(item.name, "demo.txt");
        assert_eq!(item.path, "/Docs/demo.txt");
        assert_eq!(item.size, 0);
        assert_eq!(item.file_name, "demo.txt");
        assert_eq!(item.file_path, "/Docs/demo.txt");
    }
}
