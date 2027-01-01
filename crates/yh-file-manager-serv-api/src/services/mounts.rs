use super::types::{FileInfo, FileManagerService};
use anyhow::anyhow;
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder, QuerySelect};
use std::collections::HashMap;
use std::sync::Arc;
use yh_filemanager_vfs_storage_hub::business::{
    NewRemoteMount, RemoteMountService, RemoteMountSnapshot, RemoteMountUpdatePatch,
};
use yh_filemanager_vfs_storage_hub::vfs::{ManualSyncMode, VfsStorageHub};
use yh_filemanager_vfs_storage_hub::VfsStorage;

#[derive(Debug, Clone)]
pub struct StorageBackendInfo {
    pub name: String,
    pub driver: String,
    pub enable_recycle_bin: bool,
}

#[derive(Debug, Clone)]
pub struct RemoteMountPolicySnapshot {
    pub max_mounts: usize,
    pub current_mounts: usize,
    pub default_quota_bytes: i64,
    pub available_backends: Vec<StorageBackendInfo>,
    pub user_local_mount_bases: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct PrivateRemoteMountInput {
    pub name: String,
    pub kind: String,
    pub backend_name: Option<String>,
    pub local_path: Option<String>,
    pub mount_dir: String,
    pub quota_bytes: i64,
    pub enable: bool,
}

#[derive(Debug, Clone)]
pub struct MountListResult {
    pub mounts: Vec<RemoteMountSnapshot>,
    pub policy: RemoteMountPolicySnapshot,
}

#[derive(Debug, Clone)]
pub struct AdminRemoteMountUserSummary {
    pub user_id: String,
    pub username: String,
    pub role_id: i16,
}

#[derive(Debug, Clone)]
pub struct AdminRemoteMountRecord {
    pub user: AdminRemoteMountUserSummary,
    pub mount: RemoteMountSnapshot,
    pub policy: RemoteMountPolicySnapshot,
}

#[derive(Debug, Clone)]
pub struct AdminRemoteMountUserRecord {
    pub user: AdminRemoteMountUserSummary,
    pub policy: RemoteMountPolicySnapshot,
}

#[derive(Debug, Clone)]
pub struct AdminRemoteMountListResult {
    pub items: Vec<AdminRemoteMountRecord>,
    pub users: Vec<AdminRemoteMountUserRecord>,
}

fn path_belongs_to_mount(path: &str, mount_dir: &str) -> bool {
    path == mount_dir
        || path
            .strip_prefix(mount_dir)
            .is_some_and(|rest| rest.starts_with('/'))
}

pub async fn annotate_file_infos_for_user(
    db: &DatabaseConnection,
    user_id: &str,
    files: &mut [FileInfo],
) -> anyhow::Result<()> {
    if files.is_empty() {
        return Ok(());
    }
    let mounts = RemoteMountService::list_user_mounts(db, user_id).await?;
    let cfg = yh_filemanager_vfs_storage_hub::get_vfs_hub_config().await;
    for file in files {
        let mount = mounts
            .iter()
            .filter(|mount| path_belongs_to_mount(&file.path, &mount.model.mount_dir))
            .max_by_key(|mount| mount.model.mount_dir.len());
        match mount {
            Some(mount) => {
                file.mount_id = Some(mount.model.id.clone());
                file.mount_name = Some(mount.model.name.clone());
                file.mount_driver = Some(
                    mount
                        .model
                        .backend_name
                        .clone()
                        .unwrap_or_else(|| mount.model.kind.clone()),
                );
                file.mount_dir = Some(mount.model.mount_dir.clone());
                file.is_mount_root = file.path == mount.model.mount_dir;
                file.mount_sync_status = mount.model.last_sync_status.clone();
                file.mount_last_sync_at = mount.model.last_sync_at.map(|value| value.to_rfc3339());
                file.mount_next_sync_at = None;
                file.mount_last_error = mount.model.last_error.clone();
                let recycle_enabled = mount
                    .model
                    .backend_name
                    .as_deref()
                    .and_then(|name| cfg.storage_backend_by_name(name))
                    .and_then(|backend| backend.enable_recycle_bin)
                    .unwrap_or(true);
                file.delete_behavior = if recycle_enabled {
                    "trash".to_string()
                } else {
                    "remote_direct".to_string()
                };
            }
            None => {
                file.delete_behavior = "remote_direct".to_string();
            }
        }
    }
    Ok(())
}

async fn policy_snapshot(
    role_id: i16,
    current_mounts: usize,
) -> RemoteMountPolicySnapshot {
    policy_snapshot_for(role_id, current_mounts, false).await
}

async fn policy_snapshot_for(
    role_id: i16,
    current_mounts: usize,
    admin_view: bool,
) -> RemoteMountPolicySnapshot {
    let cfg = yh_filemanager_vfs_storage_hub::get_vfs_hub_config().await;
    let group = cfg.group_storage_backend(&role_id.to_string());
    let allowed: Vec<String> = group
        .and_then(|group| group.backend_names.clone())
        .unwrap_or_default()
        .into_iter()
        .map(|name| name.to_string())
        .collect();
    let available_backends = cfg
        .get_storage_backends()
        .iter()
        .filter(|backend| backend.enable == Some(true) && (admin_view || allowed.iter().any(|name| name == backend.get_name())))
        .map(|backend| StorageBackendInfo {
            name: backend.get_name().to_string(),
            driver: backend.get_driver().to_string(),
            enable_recycle_bin: backend.enable_recycle_bin.unwrap_or(true),
        })
        .collect();
    RemoteMountPolicySnapshot {
        max_mounts: group.and_then(|group| group.max_mounts).unwrap_or(0),
        current_mounts,
        default_quota_bytes: group.and_then(|group| group.default_quota_bytes).unwrap_or(0),
        available_backends,
        user_local_mount_bases: cfg
            .get_user_local_mount_bases()
            .iter()
            .map(|base| base.to_string())
            .collect(),
    }
}

async fn current_role_id(db: &DatabaseConnection, user_id: &str) -> anyhow::Result<i16> {
    let parsed_user_id = yh_user_center::utils::parse_user_id(user_id)
        .map_err(|e| anyhow!("invalid user id: {}", e))?;
    let role_id = yh_user_center::models::users::Entity::find_by_id(parsed_user_id)
        .select_only()
        .column(yh_user_center::models::users::Column::RoleId)
        .into_tuple::<(i16,)>()
        .one(db)
        .await?
        .ok_or_else(|| anyhow!("User not found: {}", user_id))?
        .0;
    Ok(role_id)
}

async fn username_of(db: &DatabaseConnection, user_id: &str) -> anyhow::Result<String> {
    let parsed_user_id = yh_user_center::utils::parse_user_id(user_id)
        .map_err(|e| anyhow!("invalid user id: {}", e))?;
    let username = yh_user_center::models::users::Entity::find_by_id(parsed_user_id)
        .select_only()
        .column(yh_user_center::models::users::Column::Username)
        .into_tuple::<(String,)>()
        .one(db)
        .await?
        .ok_or_else(|| anyhow!("User not found: {}", user_id))?
        .0;
    Ok(username)
}

fn context_user_and_role(
    context: &yh_api_middlewares::request_context::RequestContext,
) -> anyhow::Result<(&str, i16)> {
    let user_id = context
        .user_id
        .as_deref()
        .ok_or_else(|| anyhow!("User not authenticated"))?;
    let role_id = context
        .user_info
        .as_ref()
        .ok_or_else(|| anyhow!("User info missing"))?
        .role_id;
    Ok((user_id, role_id))
}

fn normalize_mount_dir(raw: &str) -> anyhow::Result<String> {
    let normalized = crate::utils::normalize_logical_path(raw);
    let segments: Vec<&str> = normalized
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    if segments.len() != 1 {
        return Err(anyhow!(
            "Mount directory must be a single first-level name, for example /disk"
        ));
    }
    let name = segments[0];
    if name.starts_with('.') || name.contains('\\') {
        return Err(anyhow!("Mount directory name is reserved"));
    }
    Ok(format!("/{}", name))
}

async fn validate_mount_input(
    db: &Arc<DatabaseConnection>,
    storage_hub: &Arc<VfsStorageHub>,
    user_id: &str,
    role_id: i16,
    current_mount_id: Option<&str>,
    is_admin_action: bool,
    input: &mut PrivateRemoteMountInput,
) -> anyhow::Result<()> {
    let cfg = yh_filemanager_vfs_storage_hub::get_vfs_hub_config().await;
    let group = cfg.group_storage_backend(&role_id.to_string());
    let max_mounts = group.and_then(|group| group.max_mounts).unwrap_or(0);
    let existing = RemoteMountService::list_user_mounts(db.as_ref(), user_id).await?;
    if current_mount_id.is_none() && !is_admin_action {
        if max_mounts == 0 {
            return Err(anyhow!("Your user group does not allow mounts."));
        }
        if existing.len() >= max_mounts {
            return Err(anyhow!("Mount limit reached for your user group."));
        }
    }
    input.name = input.name.trim().to_string();
    if input.name.is_empty() {
        return Err(anyhow!("Mount name is required"));
    }
    input.mount_dir = normalize_mount_dir(&input.mount_dir)?;
    if existing.iter().any(|mount| {
        mount.model.mount_dir == input.mount_dir
            && Some(mount.model.id.as_str()) != current_mount_id
    }) {
        return Err(anyhow!("Mount directory already exists: {}", input.mount_dir));
    }
    if input.quota_bytes < 0 {
        return Err(anyhow!("Quota cannot be negative"));
    }
    match input.kind.as_str() {
        "backend" => {
            let backend_name = input
                .backend_name
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| anyhow!("Storage backend is required"))?
                .to_string();
            let backend = cfg
                .storage_backend_by_name(&backend_name)
                .ok_or_else(|| anyhow!("Storage backend not found: {}", backend_name))?;
            if backend.enable != Some(true) {
                return Err(anyhow!("Storage backend is disabled: {}", backend_name));
            }
            if !is_admin_action {
                let allowed = group
                    .and_then(|group| group.backend_names.clone())
                    .unwrap_or_default();
                if !allowed.iter().any(|name| name.as_ref() == backend_name) {
                    return Err(anyhow!(
                        "Your user group cannot use storage backend: {}",
                        backend_name
                    ));
                }
            }
            input.backend_name = Some(backend_name);
            input.local_path = None;
        }
        "local" => {
            let local_path = input
                .local_path
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| anyhow!("Local path is required"))?
                .to_string();
            if !cfg.is_local_path_whitelisted(&local_path) {
                return Err(anyhow!(
                    "Local path is not in the whitelist: {}",
                    local_path
                ));
            }
            if !is_admin_action {
                let username = username_of(db.as_ref(), user_id).await?;
                let candidate = yh_filemanager_vfs_storage_hub::config::normalize_local_path(
                    &yh_filemanager_vfs_storage_hub::config::VfsStorageHubConfig::expand_runtime_dir(&local_path),
                );
                let allowed = cfg.get_user_local_mount_bases().iter().any(|base| {
                    let base_expanded = yh_filemanager_vfs_storage_hub::config::normalize_local_path(
                        &yh_filemanager_vfs_storage_hub::config::VfsStorageHubConfig::expand_runtime_dir(base),
                    );
                    candidate == format!("{}/{}", base_expanded.trim_end_matches('/'), username)
                });
                if !allowed {
                    return Err(anyhow!(
                        "Normal users may only mount the subdirectory named after their username under an allowed base directory"
                    ));
                }
            }
            if is_admin_action {
                if let Some(backend_name) = input.backend_name.as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                {
                    let backend = cfg
                        .storage_backend_by_name(backend_name)
                        .ok_or_else(|| anyhow!("Storage backend not found: {}", backend_name))?;
                    if backend.get_driver() != "fs" {
                        return Err(anyhow!(
                            "Local mounts must reference a local storage backend for the recycle bin setting: {}",
                            backend_name
                        ));
                    }
                    input.backend_name = Some(backend_name.to_string());
                } else {
                    input.backend_name = None;
                }
            } else {
                let allowed = group
                    .and_then(|group| group.backend_names.clone())
                    .unwrap_or_default();
                input.backend_name = cfg
                    .get_storage_backends()
                    .iter()
                    .find(|backend| {
                        backend.enable == Some(true)
                            && backend.get_driver() == "fs"
                            && allowed.iter().any(|name| name.as_ref() == backend.get_name())
                    })
                    .map(|backend| backend.get_name().to_string());
            }
            input.local_path = Some(local_path);
        }
        other => return Err(anyhow!("Unsupported mount kind: {}", other)),
    }
    let _ = storage_hub;
    Ok(())
}

pub async fn list_user_private_mounts(
    db: Arc<DatabaseConnection>,
    user_id: &str,
    role_id: i16,
) -> anyhow::Result<MountListResult> {
    let mounts = RemoteMountService::list_user_mounts(db.as_ref(), user_id).await?;
    let policy = policy_snapshot(role_id, mounts.len()).await;
    Ok(MountListResult { mounts, policy })
}

pub async fn list_all_private_mounts(
    db: Arc<DatabaseConnection>,
) -> anyhow::Result<AdminRemoteMountListResult> {
    let users = yh_user_center::models::users::Entity::find()
        .filter(yh_user_center::models::users::Column::DeletedAt.is_null())
        .order_by_asc(yh_user_center::models::users::Column::Username)
        .all(db.as_ref())
        .await?;
    let user_map: HashMap<String, AdminRemoteMountUserSummary> = users
        .into_iter()
        .map(|user| {
            (
                user.id.to_string(),
                AdminRemoteMountUserSummary {
                    user_id: user.id.to_string(),
                    username: user.username,
                    role_id: user.role_id,
                },
            )
        })
        .collect();
    let mounts = RemoteMountService::list_all_mounts(db.as_ref()).await?;
    let mut counts = HashMap::<String, usize>::new();
    for mount in &mounts {
        *counts.entry(mount.model.user_id.clone()).or_default() += 1;
    }
    let mut items = Vec::new();
    for mount in mounts {
        let Some(user) = user_map.get(&mount.model.user_id).cloned() else {
            continue;
        };
        let current_mounts = counts.get(&user.user_id).copied().unwrap_or(0);
        let policy = policy_snapshot_for(user.role_id, current_mounts, true).await;
        items.push(AdminRemoteMountRecord { user, policy, mount });
    }
    let mut user_list: Vec<AdminRemoteMountUserSummary> = user_map.into_values().collect();
    user_list.sort_by(|a, b| a.username.cmp(&b.username));
    let mut user_records = Vec::new();
    for user in user_list {
        let current_mounts = counts.get(&user.user_id).copied().unwrap_or(0);
        let policy = policy_snapshot_for(user.role_id, current_mounts, true).await;
        user_records.push(AdminRemoteMountUserRecord { user, policy });
    }
    Ok(AdminRemoteMountListResult {
        items,
        users: user_records,
    })
}

fn rewrite_mount_prefix(path: &str, old_dir: &str, new_dir: &str) -> Option<String> {
    if path == old_dir {
        return Some(new_dir.to_string());
    }
    path.strip_prefix(old_dir)
        .filter(|rest| rest.starts_with('/'))
        .map(|rest| format!("{}{}", new_dir, rest))
}

async fn sync_mount_dir_rename(
    db: &DatabaseConnection,
    user_id: &str,
    mount_id: &str,
    old_dir: &str,
    new_dir: &str,
) -> anyhow::Result<()> {
    use sea_orm::{ActiveModelTrait, Set};
    use yh_filemanager_vfs_storage_hub::business::entities::{file_index, file_share, user_settings};
    let entries = file_index::Entity::find()
        .filter(file_index::Column::UserId.eq(user_id))
        .filter(file_index::Column::MountId.eq(mount_id))
        .all(db)
        .await?;
    for entry in entries {
        let mut active: file_index::ActiveModel = entry.clone().into();
        let mut changed = false;
        if let Some(path) = rewrite_mount_prefix(&entry.path, old_dir, new_dir) {
            active.path = Set(path);
            changed = true;
        }
        if let Some(parent) = rewrite_mount_prefix(&entry.parent_path, old_dir, new_dir) {
            active.parent_path = Set(parent);
            changed = true;
        }
        if let Some(original) = entry
            .original_path
            .as_deref()
            .and_then(|path| rewrite_mount_prefix(path, old_dir, new_dir))
        {
            active.original_path = Set(Some(original));
            changed = true;
        }
        if changed {
            active.update(db).await?;
        }
    }
    let share_rows = file_share::Entity::find()
        .filter(file_share::Column::UserId.eq(user_id))
        .all(db)
        .await?;
    for row in share_rows {
        if let Some(path) = row
            .snapshot_path
            .as_deref()
            .and_then(|path| rewrite_mount_prefix(path, old_dir, new_dir))
        {
            let mut active: file_share::ActiveModel = row.into();
            active.snapshot_path = Set(Some(path));
            active.update(db).await?;
        }
    }
    if let Some(settings) = user_settings::Entity::find()
        .filter(user_settings::Column::UserId.eq(user_id))
        .one(db)
        .await?
        && let Some(root) = settings
            .protected_root
            .as_deref()
            .and_then(|path| rewrite_mount_prefix(path, old_dir, new_dir))
    {
        let mut active: user_settings::ActiveModel = settings.into();
        active.protected_root = Set(Some(root));
        active.update(db).await?;
    }
    Ok(())
}

pub async fn create_user_private_mount(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    user_id: &str,
    role_id: i16,
    is_admin_action: bool,
    mut input: PrivateRemoteMountInput,
) -> anyhow::Result<RemoteMountSnapshot> {
    validate_mount_input(&db, &storage_hub, user_id, role_id, None, is_admin_action, &mut input).await?;
    let model = RemoteMountService::create_mount(
        db.as_ref(),
        NewRemoteMount {
            id: uuid::Uuid::now_v7().to_string(),
            user_id: user_id.to_string(),
            name: input.name,
            kind: input.kind,
            backend_name: input.backend_name,
            local_path: input.local_path,
            mount_dir: input.mount_dir,
            quota_bytes: input.quota_bytes,
            enable: input.enable,
        },
    )
    .await?;
    let snapshot = RemoteMountSnapshot { model };
    let init_result = async {
        let storage = storage_hub
            .create_mount_engine(Arc::clone(&db), user_id, &snapshot.model, None)
            .await
            .map_err(|e| anyhow!(e.to_string()))?;
        storage
            .create_dir_all(&snapshot.model.mount_dir)
            .await
            .map_err(|e| anyhow!(e.to_string()))?;
        Ok::<(), anyhow::Error>(())
    }
    .await;
    if let Err(error) = init_result {
        let _ = RemoteMountService::delete_mount(db.as_ref(), user_id, &snapshot.model.id).await;
        return Err(error);
    }
    Ok(snapshot)
}

pub async fn update_user_private_mount(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    user_id: &str,
    role_id: i16,
    mount_id: &str,
    is_admin_action: bool,
    mut input: PrivateRemoteMountInput,
) -> anyhow::Result<RemoteMountSnapshot> {
    validate_mount_input(&db, &storage_hub, user_id, role_id, Some(mount_id), is_admin_action, &mut input).await?;
    let existing = RemoteMountService::get_user_mount(db.as_ref(), user_id, mount_id)
        .await?
        .ok_or_else(|| anyhow!("Mount not found: {}", mount_id))?;
    if existing.model.kind != input.kind
        || existing.model.backend_name != input.backend_name
        || existing.model.local_path != input.local_path
    {
        return Err(anyhow!(
            "Mount target cannot be changed; delete the mount and create a new one"
        ));
    }
    let old_mount_dir = existing.model.mount_dir.clone();
    let new_mount_dir = input.mount_dir.clone();
    let updated = RemoteMountService::update_mount(
        db.as_ref(),
        user_id,
        mount_id,
        RemoteMountUpdatePatch {
            name: Some(input.name),
            mount_dir: Some(input.mount_dir),
            quota_bytes: Some(input.quota_bytes),
            enable: Some(input.enable),
        },
    )
    .await?
    .ok_or_else(|| anyhow!("Mount not found: {}", mount_id))?;
    if old_mount_dir != new_mount_dir {
        sync_mount_dir_rename(db.as_ref(), user_id, mount_id, &old_mount_dir, &new_mount_dir)
            .await?;
    }
    Ok(RemoteMountSnapshot { model: updated })
}

pub async fn delete_user_private_mount(
    db: Arc<DatabaseConnection>,
    user_id: &str,
    mount_id: &str,
) -> anyhow::Result<()> {
    let deleted = RemoteMountService::delete_mount(db.as_ref(), user_id, mount_id).await?;
    if !deleted {
        return Err(anyhow!("Mount not found: {}", mount_id));
    }
    Ok(())
}

pub async fn sync_between_user_mounts(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    user_id: &str,
    source_mount_id: &str,
    target_mount_id: &str,
    mode: &str,
) -> anyhow::Result<()> {
    let mode = match mode {
        "source_to_target" => ManualSyncMode::SourceToTarget,
        "target_to_source" => ManualSyncMode::TargetToSource,
        "merge_latest" => ManualSyncMode::MergeLatest,
        other => return Err(anyhow!("Unsupported sync mode: {}", other)),
    };
    yh_filemanager_vfs_storage_hub::sync_between_mounts(
        db,
        storage_hub,
        user_id,
        source_mount_id,
        target_mount_id,
        mode,
    )
    .await
    .map_err(|e| anyhow!(e.to_string()))
}

impl FileManagerService {
    pub async fn list_private_remote_mounts(
        &self,
        context: &yh_api_middlewares::request_context::RequestContext,
    ) -> anyhow::Result<MountListResult> {
        let (user_id, role_id) = context_user_and_role(context)?;
        self.storage_hub
            .ensure_user_settings(self.db.as_ref(), user_id, &role_id.to_string())
            .await
            .map_err(|e| anyhow!(e.to_string()))?;
        list_user_private_mounts(Arc::clone(&self.db), user_id, role_id).await
    }

    pub async fn create_private_remote_mount(
        &self,
        context: &yh_api_middlewares::request_context::RequestContext,
        input: PrivateRemoteMountInput,
    ) -> anyhow::Result<RemoteMountSnapshot> {
        let (user_id, role_id) = context_user_and_role(context)?;
        create_user_private_mount(Arc::clone(&self.db), Arc::clone(&self.storage_hub), user_id, role_id, context.is_admin(), input).await
    }

    pub async fn update_private_remote_mount(
        &self,
        context: &yh_api_middlewares::request_context::RequestContext,
        mount_id: &str,
        input: PrivateRemoteMountInput,
    ) -> anyhow::Result<RemoteMountSnapshot> {
        let (user_id, role_id) = context_user_and_role(context)?;
        update_user_private_mount(Arc::clone(&self.db), Arc::clone(&self.storage_hub), user_id, role_id, mount_id, context.is_admin(), input).await
    }

    pub async fn delete_private_remote_mount(
        &self,
        context: &yh_api_middlewares::request_context::RequestContext,
        mount_id: &str,
    ) -> anyhow::Result<()> {
        let user_id = context.user_id.as_ref().ok_or_else(|| anyhow!("User not authenticated"))?;
        delete_user_private_mount(Arc::clone(&self.db), user_id, mount_id).await
    }

    pub async fn sync_between_mounts(
        &self,
        context: &yh_api_middlewares::request_context::RequestContext,
        source_mount_id: &str,
        target_mount_id: &str,
        mode: &str,
    ) -> anyhow::Result<()> {
        let (user_id, _role_id) = context_user_and_role(context)?;
        sync_between_user_mounts(Arc::clone(&self.db), Arc::clone(&self.storage_hub), user_id, source_mount_id, target_mount_id, mode).await
    }

    pub async fn list_all_private_remote_mounts(
        &self,
        context: &yh_api_middlewares::request_context::RequestContext,
    ) -> anyhow::Result<AdminRemoteMountListResult> {
        if !context.is_admin() {
            return Err(anyhow!("Admin required"));
        }
        list_all_private_mounts(Arc::clone(&self.db)).await
    }

    pub async fn create_private_remote_mount_for_user(
        &self,
        context: &yh_api_middlewares::request_context::RequestContext,
        user_id: &str,
        input: PrivateRemoteMountInput,
    ) -> anyhow::Result<RemoteMountSnapshot> {
        if !context.is_admin() {
            return Err(anyhow!("Admin required"));
        }
        let role_id = current_role_id(self.db.as_ref(), user_id).await?;
        create_user_private_mount(Arc::clone(&self.db), Arc::clone(&self.storage_hub), user_id, role_id, true, input).await
    }

    pub async fn update_private_remote_mount_for_user(
        &self,
        context: &yh_api_middlewares::request_context::RequestContext,
        user_id: &str,
        mount_id: &str,
        input: PrivateRemoteMountInput,
    ) -> anyhow::Result<RemoteMountSnapshot> {
        if !context.is_admin() {
            return Err(anyhow!("Admin required"));
        }
        let role_id = current_role_id(self.db.as_ref(), user_id).await?;
        update_user_private_mount(Arc::clone(&self.db), Arc::clone(&self.storage_hub), user_id, role_id, mount_id, true, input).await
    }

    pub async fn delete_private_remote_mount_for_user(
        &self,
        context: &yh_api_middlewares::request_context::RequestContext,
        user_id: &str,
        mount_id: &str,
    ) -> anyhow::Result<()> {
        if !context.is_admin() {
            return Err(anyhow!("Admin required"));
        }
        delete_user_private_mount(Arc::clone(&self.db), user_id, mount_id).await
    }

    pub async fn sync_between_mounts_for_user(
        &self,
        context: &yh_api_middlewares::request_context::RequestContext,
        user_id: &str,
        source_mount_id: &str,
        target_mount_id: &str,
        mode: &str,
    ) -> anyhow::Result<()> {
        if !context.is_admin() {
            return Err(anyhow!("Admin required"));
        }
        sync_between_user_mounts(Arc::clone(&self.db), Arc::clone(&self.storage_hub), user_id, source_mount_id, target_mount_id, mode).await
    }
}
