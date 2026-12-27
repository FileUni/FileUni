use crate::services::FileManagerService;
use axum::{
    Extension, Json,
    extract::Path,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use utoipa::ToSchema;
use yh_api_middlewares::request_context::RequestContext;
use yh_filemanager_vfs_storage_hub::business::services::{
    UserSettingsService, UserSettingsUpdatePatch,
};
use yh_response::{AppError, Resp, error::ErrorCode};
use yh_task_registry::BackgroundTaskManager;

const ADMIN_LONG_TASK_TIMEOUT: Duration = Duration::from_secs(24 * 3600);

fn spawn_admin_background_task<F>(task_name: &'static str, task: F)
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    tokio::spawn(async move {
        if tokio::time::timeout(ADMIN_LONG_TASK_TIMEOUT, task)
            .await
            .is_err()
        {
            yh_console_log::yhlog(
                "error",
                &format!(
                    "Admin background task '{}' timed out after 24 hours",
                    task_name
                ),
            );
        }
    });
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UserFileSettings {
    pub user_id: String,
    pub pool_name: String,
    pub base_dir: String,
    pub storage_type: String,
    pub sftp_enable_password: bool,
    #[schema(example = false)]
    pub thumbnail_disable_text: bool,
    #[schema(example = false)]
    pub thumbnail_disable_markdown: bool,
    #[schema(example = false)]
    pub thumbnail_disable_pdf: bool,
    #[schema(example = false)]
    pub thumbnail_disable_image: bool,
    #[schema(example = false)]
    pub thumbnail_disable_video: bool,
    #[schema(example = false)]
    pub thumbnail_disable_audio: bool,
    #[schema(example = false)]
    pub thumbnail_disable_office: bool,
    #[schema(example = false)]
    pub thumbnail_disable_tex: bool,
    pub s3_access_key: Option<String>,
    pub s3_secret_key: Option<String>,
    pub storage_quota: i64,
    pub storage_used: i64,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct MaintenanceStatus {
    pub locked_users: Vec<String>,
    pub is_global_maintenance: bool,
}
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RecalibrateQuotaRequest {
    pub user_ids: Option<Vec<String>>,
}

#[utoipa::path(
    post,
    path = "/api/v1/file/admin/quota/recalibrate",
    request_body = RecalibrateQuotaRequest,
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn recalibrate_all_quotas(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(task_manager): Extension<Arc<BackgroundTaskManager>>,
    Extension(context): Extension<RequestContext>,
    Json(req): Json<RecalibrateQuotaRequest>,
) -> Result<Response, AppError> {
    if !context.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            context.request_id,
            context.client_ip,
        ));
    }
    match service.recalibrate_quotas(req.user_ids, task_manager).await {
        Ok(task_id) => Ok((
            StatusCode::OK,
            Json(Resp::ok_with_data(
                context.request_id,
                context.client_ip,
                serde_json::json!({ "task_id": task_id }),
            )),
        )
            .into_response()),
        Err(e) => Err(AppError::new(
            ErrorCode::TaskExecutionFailed,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/file/admin/maintenance/status",
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn get_maintenance_status(
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    if !context.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            context.request_id,
            context.client_ip,
        ));
    }
    let status = MaintenanceStatus {
        locked_users: yh_filemanager_vfs_storage_hub::vfs::get_all_locked_users(),
        is_global_maintenance: yh_filemanager_vfs_storage_hub::vfs::is_maintenance_mode(),
    };
    Ok((
        StatusCode::OK,
        Json(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            status,
        )),
    )
        .into_response())
}
#[utoipa::path(
    post,
    path = "/api/v1/file/admin/recalibrate/{user_id}",
    params(("user_id" = String, Path, description = "User ID")),
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
#[axum::debug_handler]
pub async fn recalibrate_storage_usage(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path(user_id): Path<String>,
) -> Result<Response, AppError> {
    if !context.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            context.request_id,
            context.client_ip,
        ));
    }
    let storage_res = service.get_storage_by_id(&user_id, "0").await;
    let storage = match storage_res {
        Ok(s) => s,
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::FileOperationFailed,
                e.to_string(),
                context.request_id,
                context.client_ip,
            ));
        }
    };
    let total_used = match storage.get_recursive_size("/").await {
        Ok(size) => size,
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::FileOperationFailed,
                e.to_string(),
                context.request_id,
                context.client_ip,
            ));
        }
    };
    let user_settings_opt =
        match UserSettingsService::get_user_settings(&service.db, &user_id).await {
            Ok(s) => s,
            Err(e) => {
                yh_console_log::yhlog("error", &format!("Failed to find user settings: {}", e));
                return Err(AppError::new(
                    ErrorCode::FileManagerDataAccessFailed,
                    e.to_string(),
                    context.request_id.to_owned(),
                    context.client_ip.to_owned(),
                ));
            }
        };
    let user_settings = match user_settings_opt {
        Some(s) => s,
        None => {
            yh_console_log::yhlog(
                "error",
                &format!("User settings not found for user: {}", user_id),
            );
            return Err(AppError::new(
                ErrorCode::UserNotFound,
                "User settings not found",
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            ));
        }
    };
    if let Err(e) = UserSettingsService::update_user_settings_patch(
        &service.db,
        user_settings.user_id.as_str(),
        &UserSettingsUpdatePatch {
            storage_used: Some(total_used),
            ..Default::default()
        },
    )
    .await
    {
        yh_console_log::yhlog("error", &format!("Failed to update user settings: {}", e));
        return Err(AppError::new(
            ErrorCode::FileManagerDataAccessFailed,
            e.to_string(),
            context.request_id.to_owned(),
            context.client_ip.to_owned(),
        ));
    }
    Ok((
        StatusCode::OK,
        Json(Resp::ok(
            context.request_id,
            context.client_ip,
            serde_json::json!({ "storage_used": total_used }),
        )),
    )
        .into_response())
}

#[utoipa::path(
    get,
    path = "/api/v1/file/admin/maintenance/locked-users",
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn get_locked_users(
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    if !context.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            context.request_id,
            context.client_ip,
        ));
    }
    let users = yh_filemanager_vfs_storage_hub::vfs::get_all_locked_users();
    Ok((
        StatusCode::OK,
        Json(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            users,
        )),
    )
        .into_response())
}
#[utoipa::path(
    get,
    path = "/api/v1/file/admin/storage-stats",
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn get_storage_stats(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    if !context.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            context.request_id,
            context.client_ip,
        ));
    }
    match UserSettingsService::list_all_settings(&service.db).await {
        Ok(users) => {
            let stats = serde_json::json!({
                "total_users": users.len(),
                "total_used": users.iter().map(|u| u.storage_used).sum::<i64>(),
                "total_quota": users.iter().map(|u| u.storage_quota).sum::<i64>(),
            });
            Ok((
                StatusCode::OK,
                Json(Resp::ok(context.request_id, context.client_ip, stats)),
            )
                .into_response())
        }
        Err(e) => Err(AppError::new(
            ErrorCode::FileManagerDataAccessFailed,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}
#[utoipa::path(
    get,
    path = "/api/v1/file/admin/user-settings/{user_id}",
    operation_id = "admin_get_user_file_settings",
    params(("user_id" = String, Path, description = "User ID")),
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn get_user_file_settings(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path(user_id): Path<String>,
) -> Result<Response, AppError> {
    if !context.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            context.request_id,
            context.client_ip,
        ));
    }
    match UserSettingsService::get_user_settings(&service.db, &user_id).await {
        Ok(Some(info)) => {
            let settings = UserFileSettings {
                user_id: info.user_id,
                pool_name: info.pool_name,
                base_dir: info.base_dir,
                storage_type: "vfs".to_string(),
                sftp_enable_password: info.sftp_enable_password,
                thumbnail_disable_text: info.thumbnail_disable_text,
                thumbnail_disable_markdown: info.thumbnail_disable_markdown,
                thumbnail_disable_pdf: info.thumbnail_disable_pdf,
                thumbnail_disable_image: info.thumbnail_disable_image,
                thumbnail_disable_video: info.thumbnail_disable_video,
                thumbnail_disable_audio: info.thumbnail_disable_audio,
                thumbnail_disable_office: info.thumbnail_disable_office,
                thumbnail_disable_tex: info.thumbnail_disable_tex,
                s3_access_key: info.s3_access_key,
                s3_secret_key: info.s3_secret_key,
                storage_quota: info.storage_quota,
                storage_used: info.storage_used,
            };
            Ok((
                StatusCode::OK,
                Json(Resp::ok_with_data(
                    context.request_id,
                    context.client_ip,
                    settings,
                )),
            )
                .into_response())
        }
        _ => Err(AppError::new(
            ErrorCode::UserNotFound,
            "Not found",
            context.request_id,
            context.client_ip,
        )),
    }
}
#[utoipa::path(
    get,
    path = "/api/v1/file/admin/user-dirs",
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn get_all_user_dirs(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    if !context.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            context.request_id,
            context.client_ip,
        ));
    }
    match UserSettingsService::list_all_settings(&service.db).await {
        Ok(infos) => {
            let settings: Vec<UserFileSettings> = infos
                .into_iter()
                .map(|info| UserFileSettings {
                    user_id: info.user_id,
                    pool_name: info.pool_name,
                    base_dir: info.base_dir,
                    storage_type: "vfs".to_string(),
                    sftp_enable_password: info.sftp_enable_password,
                    thumbnail_disable_text: info.thumbnail_disable_text,
                    thumbnail_disable_markdown: info.thumbnail_disable_markdown,
                    thumbnail_disable_pdf: info.thumbnail_disable_pdf,
                    thumbnail_disable_image: info.thumbnail_disable_image,
                    thumbnail_disable_video: info.thumbnail_disable_video,
                    thumbnail_disable_audio: info.thumbnail_disable_audio,
                    thumbnail_disable_office: info.thumbnail_disable_office,
                    thumbnail_disable_tex: info.thumbnail_disable_tex,
                    s3_access_key: info.s3_access_key,
                    s3_secret_key: info.s3_secret_key,
                    storage_quota: info.storage_quota,
                    storage_used: info.storage_used,
                })
                .collect();
            Ok((
                StatusCode::OK,
                Json(Resp::ok_with_data(
                    context.request_id,
                    context.client_ip,
                    settings,
                )),
            )
                .into_response())
        }
        Err(e) => Err(AppError::new(
            ErrorCode::FileManagerDataAccessFailed,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/file/admin/full-index-sync",
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn full_index_recalibration(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(task_manager): Extension<Arc<BackgroundTaskManager>>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, AppError> {
    if !context.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            context.request_id,
            context.client_ip,
        ));
    }
    let users = match UserSettingsService::list_all_settings(&service.db).await {
        Ok(u) => u,
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::FileManagerDataAccessFailed,
                e.to_string(),
                context.request_id,
                context.client_ip,
            ));
        }
    };
    let total_users = users.len();
    let task_id = task_manager
        .create_task(
            "admin",
            "admin_full_index_sync",
            serde_json::json!({ "total_users": total_users }),
        )
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::TaskExecutionFailed,
                e.to_string(),
                context.request_id.to_owned(),
                context.client_ip.to_owned(),
            )
        })?;
    let service_bg = service.to_owned();
    let task_manager_bg = task_manager.to_owned();
    spawn_admin_background_task("admin_full_index_sync", async move {
        let mut failed = 0usize;
        for (idx, user) in users.into_iter().enumerate() {
            let progress = (((idx + 1) as f64 / total_users.max(1) as f64) * 100.0) as i32;
            match service_bg.get_storage_by_id(&user.user_id, "0").await {
                Ok(storage) => {
                    if let Err(err) = storage.sync_index("/").await {
                        failed += 1;
                        yh_console_log::yhlog(
                            "warn",
                            &format!(
                                "[task_id={task_id}] Full index sync: sync_index failed for user_id={}: {}",
                                user.user_id, err
                            ),
                        );
                        if let Err(e) = task_manager_bg
                            .update_task_full(
                                task_id,
                                progress,
                                Some("running"),
                                Some(&format!(
                                    "sync_index failed for user {}: {}",
                                    user.user_id, err
                                )),
                            )
                            .await
                        {
                            yh_console_log::yhlog(
                                "warn",
                                &format!(
                                    "[task_id={task_id}] Full index sync: update_task_full failed: {e}"
                                ),
                            );
                        }
                    }
                }
                Err(err) => {
                    failed += 1;
                    yh_console_log::yhlog(
                        "warn",
                        &format!(
                            "[task_id={task_id}] Full index sync: build storage failed for user_id={}: {}",
                            user.user_id, err
                        ),
                    );
                    if let Err(e) = task_manager_bg
                        .update_task_full(
                            task_id,
                            progress,
                            Some("running"),
                            Some(&format!(
                                "failed to build storage for user {}: {}",
                                user.user_id, err
                            )),
                        )
                        .await
                    {
                        yh_console_log::yhlog(
                            "warn",
                            &format!(
                                "[task_id={task_id}] Full index sync: update_task_full failed: {e}"
                            ),
                        );
                    }
                }
            }
        }

        if failed > 0 {
            let message =
                format!("Full index sync completed with {failed} failures out of {total_users}");
            yh_console_log::yhlog(
                "error",
                &format!("[task_id={task_id}] Full index sync task failed: {message}"),
            );
            let _ = task_manager_bg.fail_task(task_id, &message).await;
        } else {
            let _ = task_manager_bg.success_task(task_id).await;
        }
    });
    let data = serde_json::json!({
        "task_id": task_id,
        "total_users": total_users
    });
    Ok((
        StatusCode::OK,
        Json(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            data,
        )),
    )
        .into_response())
}


#[utoipa::path(
    post,
    path = "/api/v1/file/admin/index-sync/{user_id}",
    params(("user_id" = String, Path, description = "User ID")),
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn admin_sync_index_for_user(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(task_manager): Extension<Arc<BackgroundTaskManager>>,
    Extension(context): Extension<RequestContext>,
    Path(user_id): Path<String>,
) -> Result<Response, AppError> {
    if !context.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            context.request_id,
            context.client_ip,
        ));
    }

    let actor_user_id = context
        .user_id
        .clone()
        .unwrap_or_else(|| Arc::<str>::from("admin"));
    let request_id = context.request_id.to_owned();
    let client_ip = context.client_ip.to_owned();

    let payload = serde_json::json!({
        "target_user_id": user_id,
        "path": "/"
    });
    let task_id = task_manager
        .create_task(&actor_user_id, "admin_user_index_sync", payload)
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::TaskExecutionFailed,
                e.to_string(),
                request_id.to_owned(),
                client_ip.to_owned(),
            )
        })?;

    let target_user_id_bg = user_id.clone();
    let service_bg = service.to_owned();
    let task_manager_bg = task_manager.to_owned();
    spawn_admin_background_task("admin_user_index_sync", async move {
        let _ = task_manager_bg
            .update_task_full(
                task_id,
                5,
                Some("running"),
                Some(&format!(
                    "Building storage engine for user {}",
                    target_user_id_bg
                )),
            )
            .await;
        let storage = match service_bg.get_storage_by_id(&target_user_id_bg, "0").await {
            Ok(storage) => storage,
            Err(e) => {
                let message = format!(
                    "failed to build storage for user {}: {}",
                    target_user_id_bg, e
                );
                let _ = task_manager_bg.fail_task(task_id, &message).await;
                return;
            }
        };
        let _ = task_manager_bg
            .update_task_full(task_id, 15, Some("running"), Some("Syncing index..."))
            .await;
        match storage.sync_index("/").await {
            Ok(_) => {
                let _ = task_manager_bg.success_task(task_id).await;
            }
            Err(e) => {
                let message = format!("sync_index failed: {}", e);
                let _ = task_manager_bg.fail_task(task_id, &message).await;
            }
        }
    });

    let data = serde_json::json!({
        "task_id": task_id,
        "user_id": user_id,
        "path": "/"
    });
    Ok((
        StatusCode::OK,
        Json(Resp::ok_with_data(request_id, client_ip, data)),
    )
        .into_response())
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct IndexRebuildRequest {

    #[schema(example = "/")]
    pub path: Option<String>,


    #[schema(example = 200000)]
    pub max_directories: Option<u32>,
}

fn should_skip_index_rebuild_dir(path: &str) -> bool {
    let normalized = path.trim_end_matches('/');
    if normalized == "/.recycle_bin" || normalized.starts_with("/.recycle_bin/") {
        return true;
    }
    if normalized.starts_with(yh_filemanager_vfs_storage_hub::vfs::LOGICAL_TEMP_PREFIX) {
        return true;
    }
    if normalized == "/.thumbs" || normalized == "/.thumbs_cache" {
        return true;
    }
    if normalized.contains("/.thumbs/") {
        return true;
    }
    normalized.starts_with("/.thumbs_cache/")
}


#[utoipa::path(
    post,
    path = "/api/v1/file/admin/index-rebuild/{user_id}",
    params(("user_id" = String, Path, description = "User ID")),
    request_body = IndexRebuildRequest,
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn admin_rebuild_index_for_user(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(task_manager): Extension<Arc<BackgroundTaskManager>>,
    Extension(context): Extension<RequestContext>,
    Path(user_id): Path<String>,
    Json(req): Json<IndexRebuildRequest>,
) -> Result<Response, AppError> {
    if !context.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            context.request_id,
            context.client_ip,
        ));
    }

    let actor_user_id = context
        .user_id
        .clone()
        .unwrap_or_else(|| Arc::<str>::from("admin"));
    let request_id = context.request_id.to_owned();
    let client_ip = context.client_ip.to_owned();

    let start_path = req
        .path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("/");
    let start_path = if start_path.starts_with('/') {
        start_path.to_string()
    } else {
        format!("/{}", start_path)
    };
    if should_skip_index_rebuild_dir(&start_path) {
        return Err(AppError::new(
            ErrorCode::BadRequest,
            format!(
                "Index rebuild not allowed for internal path: {}",
                start_path
            ),
            request_id,
            client_ip,
        ));
    }

    let max_directories = match req.max_directories {
        Some(0) => None,
        Some(v) => Some(v as u64),
        None => Some(200_000),
    };

    let payload = serde_json::json!({
        "target_user_id": user_id,
        "path": start_path,
        "max_directories": max_directories,
        "recursive": true
    });
    let task_id = task_manager
        .create_task(&actor_user_id, "admin_user_index_rebuild", payload)
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::TaskExecutionFailed,
                e.to_string(),
                request_id.to_owned(),
                client_ip.to_owned(),
            )
        })?;

    let target_user_id_bg = user_id.clone();
    let start_path_bg = start_path.clone();
    let max_dirs_bg = max_directories;
    let service_bg = service.to_owned();
    let task_manager_bg = task_manager.to_owned();
    spawn_admin_background_task("admin_user_index_rebuild", async move {
        let _ = task_manager_bg
            .update_task_full(
                task_id,
                1,
                Some("running"),
                Some(&format!(
                    "Locking user {} and rebuilding index from {}",
                    target_user_id_bg, start_path_bg
                )),
            )
            .await;

        let _guard =
            yh_filemanager_vfs_storage_hub::vfs::enter_user_maintenance(&target_user_id_bg);

        let storage = match service_bg.get_storage_by_id(&target_user_id_bg, "0").await {
            Ok(storage) => storage,
            Err(e) => {
                let message = format!(
                    "failed to build storage for user {}: {}",
                    target_user_id_bg, e
                );
                let _ = task_manager_bg.fail_task(task_id, &message).await;
                return;
            }
        };

        let start_info = match storage.stat(&start_path_bg).await {
            Ok(info) => info,
            Err(e) => {
                let message = format!("stat failed for {}: {}", start_path_bg, e);
                let _ = task_manager_bg.fail_task(task_id, &message).await;
                return;
            }
        };
        if !start_info.is_dir {
            let message = format!("start path is not a directory: {}", start_path_bg);
            let _ = task_manager_bg.fail_task(task_id, &message).await;
            return;
        }

        let mut queue = std::collections::VecDeque::new();
        let mut seen = std::collections::HashSet::new();
        queue.push_back(start_path_bg.clone());
        let _ = seen.insert(start_path_bg);
        let mut processed_dirs: u64 = 0;
        let mut errors: u64 = 0;
        let mut cancelled = false;
        let mut last_progress: i32 = 0;
        let mut last_update = std::time::Instant::now();

        while let Some(dir) = queue.pop_front() {
            if processed_dirs.is_multiple_of(25) {
                match task_manager_bg.get_task(task_id).await {
                    Ok(Some(task)) => {
                        if task.status != "running" && task.status != "pending" {
                            cancelled = true;
                            break;
                        }
                    }
                    Ok(None) => {
                        cancelled = true;
                        break;
                    }
                    Err(_) => {}
                }
            }

            if let Some(limit) = max_dirs_bg
                && processed_dirs >= limit
            {
                let message = format!(
                    "Index rebuild aborted: reached max_directories={} (processed={})",
                    limit, processed_dirs
                );
                let _ = task_manager_bg.fail_task(task_id, &message).await;
                return;
            }

            match storage.sync_index(&dir).await {
                Ok(children) => {
                    for child in children {
                        if !child.is_dir {
                            continue;
                        }
                        let child_path = child.path.as_ref();
                        if should_skip_index_rebuild_dir(child_path) {
                            continue;
                        }
                        if seen.insert(child_path.to_string()) {
                            queue.push_back(child_path.to_string());
                        }
                    }
                }
                Err(e) => {
                    errors = errors.saturating_add(1);
                    let _ = task_manager_bg
                        .update_task_full(
                            task_id,
                            last_progress,
                            None,
                            Some(&format!("sync_index failed at {}: {}", dir, e)),
                        )
                        .await;
                }
            }

            processed_dirs = processed_dirs.saturating_add(1);

            let should_update = processed_dirs.is_multiple_of(50)
                || last_update.elapsed() >= std::time::Duration::from_millis(700);
            if should_update {
                let queue_len = queue.len() as u64;
                let denom = processed_dirs.saturating_add(queue_len).max(1) as f64;
                let computed = ((processed_dirs as f64 / denom) * 100.0).floor() as i32;
                let progress = computed.clamp(0, 99).max(last_progress);
                last_progress = progress;
                last_update = std::time::Instant::now();

                let _ = task_manager_bg
                    .update_task_full(
                        task_id,
                        progress,
                        None,
                        Some(&format!(
                            "Rebuilding index: user={} processed_dirs={} queue={} current={}",
                            target_user_id_bg, processed_dirs, queue_len, dir
                        )),
                    )
                    .await;
            }
        }

        if cancelled {
            return;
        }
        if errors > 0 {
            let _ = task_manager_bg
                .update_task_full(
                    task_id,
                    99,
                    None,
                    Some(&format!(
                        "Index rebuild completed with warnings: processed_dirs={}, errors={}",
                        processed_dirs, errors
                    )),
                )
                .await;
        } else {
            let _ = task_manager_bg
                .update_task_full(
                    task_id,
                    99,
                    None,
                    Some(&format!(
                        "Index rebuild completed: processed_dirs={}",
                        processed_dirs
                    )),
                )
                .await;
        }
        let _ = task_manager_bg.success_task(task_id).await;
    });

    let data = serde_json::json!({
        "task_id": task_id,
        "user_id": user_id,
        "path": start_path,
        "max_directories": max_directories
    });
    Ok((
        StatusCode::OK,
        Json(Resp::ok_with_data(
            context.request_id,
            context.client_ip,
            data,
        )),
    )
        .into_response())
}


#[utoipa::path(
    put,
    path = "/api/v1/file/admin/user-settings/{user_id}",
    operation_id = "admin_update_user_file_settings",
    params(("user_id" = String, Path, description = "User ID")),
    request_body = UserFileSettings,
    responses((status = 200, body = Resp)),
    security(("jwt" = []))
)]
pub async fn update_user_file_settings(
    Extension(service): Extension<Arc<FileManagerService>>,
    Extension(context): Extension<RequestContext>,
    Path(user_id): Path<String>,
    Json(req): Json<UserFileSettings>,
) -> Result<Response, AppError> {
    if !context.is_admin() {
        return Err(AppError::new(
            ErrorCode::AdminAccessRequired,
            "Admin required",
            context.request_id,
            context.client_ip,
        ));
    }
    match UserSettingsService::get_user_settings(&service.db, &user_id).await {
        Ok(Some(_info)) => {
            UserSettingsService::update_user_settings_patch(
                &service.db,
                &user_id,
                &UserSettingsUpdatePatch {
                    pool_name: Some(req.pool_name),
                    base_dir: Some(req.base_dir),
                    storage_quota: Some(req.storage_quota),
                    thumbnail_disable_text: Some(req.thumbnail_disable_text),
                    thumbnail_disable_markdown: Some(req.thumbnail_disable_markdown),
                    thumbnail_disable_pdf: Some(req.thumbnail_disable_pdf),
                    thumbnail_disable_image: Some(req.thumbnail_disable_image),
                    thumbnail_disable_video: Some(req.thumbnail_disable_video),
                    thumbnail_disable_audio: Some(req.thumbnail_disable_audio),
                    thumbnail_disable_office: Some(req.thumbnail_disable_office),
                    thumbnail_disable_tex: Some(req.thumbnail_disable_tex),
                    sftp_enable_password: Some(req.sftp_enable_password),
                    s3_access_key: Some(req.s3_access_key),
                    s3_secret_key: Some(req.s3_secret_key),
                    ..Default::default()
                },
            )
            .await
            .map_err(|e| {
                yh_console_log::yhlog("error", &format!("Failed to update user settings: {}", e));
                AppError::new(
                    ErrorCode::FileManagerDataAccessFailed,
                    e.to_string(),
                    context.request_id.clone(),
                    context.client_ip.clone(),
                )
            })?;
            service.storage_hub.invalidate_user_settings_cache(&user_id);
            Ok((
                StatusCode::OK,
                Json(Resp::ok_empty(context.request_id, context.client_ip)),
            )
                .into_response())
        }
        _ => Err(AppError::new(
            ErrorCode::UserNotFound,
            "Not found",
            context.request_id,
            context.client_ip,
        )),
    }
}
