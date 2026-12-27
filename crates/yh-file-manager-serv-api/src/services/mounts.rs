use super::types::{FileInfo, FileManagerService};
use anyhow::{Context, anyhow};
use chrono::{Duration, Utc};
use once_cell::sync::Lazy;
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder, QuerySelect};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex};
use tokio::sync::Mutex as AsyncMutex;
use yh_filemanager_vfs_storage_hub::VfsStorage;
use yh_filemanager_vfs_storage_hub::business::{
    NewRemoteMount, RemoteMountService, RemoteMountSnapshot, RemoteMountSyncMode,
    RemoteMountUpdatePatch,
};
use yh_filemanager_vfs_storage_hub::vfs::{VfsStorageHub, build_remote_storage};

const SUPPORTED_REMOTE_DRIVERS: &[&str] = &["s3", "webdav", "dropbox", "onedrive", "gdrive"];

static MOUNT_SYNC_LOCKS: Lazy<Mutex<HashMap<String, Arc<AsyncMutex<()>>>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

#[derive(Debug, Clone)]
pub struct RoleMountPolicy {
    pub max_private_mounts: usize,
    pub min_sync_interval_minutes: u64,
    pub max_sync_timeout_secs: u64,
}

#[derive(Debug, Clone)]
pub struct RemoteMountPolicySnapshot {
    pub max_private_mounts: usize,
    pub min_sync_interval_minutes: u64,
    pub max_sync_timeout_secs: u64,
    pub current_mounts: usize,
}

#[derive(Debug, Clone)]
pub struct PrivateRemoteMountInput {
    pub name: String,
    pub driver: String,
    pub root: String,
    pub mount_dir: String,
    pub sync_peer_dir: Option<String>,
    pub sync_mode: i16,
    pub sync_interval_minutes: i64,
    pub sync_timeout_secs: i64,
    pub enable: bool,
    pub options: HashMap<String, String>,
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
pub struct AdminRemoteMountListResult {
    pub items: Vec<AdminRemoteMountRecord>,
}

fn lock_for_mount(mount_id: &str) -> Arc<AsyncMutex<()>> {
    let mut map = MOUNT_SYNC_LOCKS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    Arc::clone(
        map.entry(mount_id.to_string())
            .or_insert_with(|| Arc::new(AsyncMutex::new(()))),
    )
}

fn normalize_remote_root(root: &str) -> String {
    if root.trim().is_empty() {
        "/".to_string()
    } else {
        crate::utils::normalize_logical_path(root.trim())
    }
}

fn normalize_optional_dir(path: Option<String>) -> Option<String> {
    path.and_then(|value| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(crate::utils::normalize_logical_path(trimmed))
        }
    })
}

fn sanitize_options(options: HashMap<String, String>) -> HashMap<String, String> {
    options
        .into_iter()
        .filter_map(|(key, value)| {
            let trimmed_key = key.trim();
            if trimmed_key.is_empty() {
                None
            } else {
                Some((trimmed_key.to_string(), value))
            }
        })
        .collect()
}

fn path_depth(path: &str) -> usize {
    path.split('/')
        .filter(|segment| !segment.is_empty())
        .count()
}

fn relative_path(root: &str, path: &str) -> String {
    if root == "/" {
        path.trim_start_matches('/').to_string()
    } else {
        path.strip_prefix(root)
            .unwrap_or(path)
            .trim_start_matches('/')
            .to_string()
    }
}

fn parent_dir(path: &str) -> String {
    Path::new(path)
        .parent()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| "/".to_string())
}

fn join_root(root: &str, child: &str) -> String {
    if child.is_empty() {
        return root.to_string();
    }
    if root == "/" {
        format!("/{}", child.trim_start_matches('/'))
    } else {
        format!(
            "{}/{}",
            root.trim_end_matches('/'),
            child.trim_start_matches('/')
        )
    }
}

fn compare_modified(
    left: Option<chrono::DateTime<chrono::Utc>>,
    right: Option<chrono::DateTime<chrono::Utc>>,
) -> std::cmp::Ordering {
    match (left, right) {
        (Some(l), Some(r)) => l.cmp(&r),
        (Some(_), None) => std::cmp::Ordering::Greater,
        (None, Some(_)) => std::cmp::Ordering::Less,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

fn debug_tree_entries(
    tree: &HashMap<String, yh_filemanager_vfs_storage_hub::VfsFileInfo>,
) -> Vec<String> {
    let mut entries: Vec<String> = tree
        .iter()
        .map(|(relative, info)| {
            let kind = if info.is_dir { "dir" } else { "file" };
            format!("{} => {} [{}]", relative, info.path, kind)
        })
        .collect();
    entries.sort();
    entries
}

fn validate_sync_mode(mode: i16) -> anyhow::Result<RemoteMountSyncMode> {
    RemoteMountSyncMode::from_i16(mode).ok_or_else(|| anyhow!("Unsupported sync mode: {}", mode))
}

fn is_path_overlap(left: &str, right: &str) -> bool {
    if left == "/" || right == "/" {
        return true;
    }
    left == right
        || left
            .strip_prefix(right)
            .is_some_and(|rest| rest.starts_with('/'))
        || right
            .strip_prefix(left)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn path_belongs_to_mount(path: &str, mount_dir: &str) -> bool {
    if mount_dir == "/" {
        return true;
    }
    path == mount_dir
        || path
            .strip_prefix(mount_dir)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn find_mount_for_path<'a>(
    mounts: &'a [RemoteMountSnapshot],
    path: &str,
) -> Option<&'a RemoteMountSnapshot> {
    mounts
        .iter()
        .filter(|mount| path_belongs_to_mount(path, &mount.model.mount_dir))
        .max_by_key(|mount| mount.model.mount_dir.len())
}

fn annotate_file_info_with_mount(file: &mut FileInfo, mounts: &[RemoteMountSnapshot]) {
    let Some(mount) = find_mount_for_path(mounts, &file.path) else {
        file.delete_behavior = "trash".to_string();
        return;
    };

    file.mount_id = Some(mount.model.id.clone());
    file.mount_name = Some(mount.model.name.clone());
    file.mount_driver = Some(mount.model.driver.clone());
    file.mount_dir = Some(mount.model.mount_dir.clone());
    file.is_mount_root = file.path == mount.model.mount_dir;
    file.mount_sync_status = mount.model.last_sync_status.clone();
    file.mount_last_sync_at = mount.model.last_sync_at.map(|value| value.to_rfc3339());
    file.mount_next_sync_at = mount.model.next_sync_at.map(|value| value.to_rfc3339());
    file.mount_last_error = mount.model.last_error.clone();
    file.delete_behavior = "remote_direct".to_string();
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
    if mounts.is_empty() {
        for file in files {
            file.delete_behavior = "trash".to_string();
        }
        return Ok(());
    }

    for file in files {
        annotate_file_info_with_mount(file, &mounts);
    }

    Ok(())
}

fn ensure_mount_dir_safe(path: &str) -> anyhow::Result<()> {
    if path.starts_with("/.recycle_bin")
        || path.starts_with("/.thumbs")
        || path.starts_with("/.virtual")
    {
        return Err(anyhow!("Mount directory cannot use reserved system paths."));
    }
    Ok(())
}

async fn ensure_directory_exists(storage: &Arc<dyn VfsStorage>, path: &str) -> anyhow::Result<()> {
    if path != "/" && !storage.exists(path).await? {
        let _ = storage.create_dir_all(path).await?;
    }
    Ok(())
}

async fn collect_tree(
    storage: &Arc<dyn VfsStorage>,
    root: &str,
) -> anyhow::Result<HashMap<String, yh_filemanager_vfs_storage_hub::VfsFileInfo>> {
    if root != "/" && !storage.exists(root).await? {
        return Ok(HashMap::new());
    }
    let entries = storage.list_recursive(root).await?;
    Ok(entries
        .into_iter()
        .map(|entry| (relative_path(root, entry.path.as_ref()), entry))
        .collect())
}

async fn copy_file_between(
    src_storage: &Arc<dyn VfsStorage>,
    src_path: &str,
    dst_storage: &Arc<dyn VfsStorage>,
    dst_path: &str,
) -> anyhow::Result<()> {
    let parent = parent_dir(dst_path);
    ensure_directory_exists(dst_storage, &parent).await?;
    let (stream, _info) = src_storage.read_stream(src_path).await?;
    let _ = dst_storage.write_stream(dst_path, Box::pin(stream)).await?;
    Ok(())
}

fn delete_path_recursive(
    storage: Arc<dyn VfsStorage>,
    path: String,
) -> futures::future::BoxFuture<'static, anyhow::Result<()>> {
    Box::pin(async move {
        let info = storage.stat(&path).await?;
        if info.is_dir {
            let entries = storage.list(&path).await?;
            for entry in entries {
                delete_path_recursive(Arc::clone(&storage), entry.path.to_string()).await?;
            }
        }
        let _ = storage.delete(&path).await?;
        Ok(())
    })
}

async fn delete_extra_paths(
    dst_storage: &Arc<dyn VfsStorage>,
    dst_root: &str,
    source_map: &HashMap<String, yh_filemanager_vfs_storage_hub::VfsFileInfo>,
    dst_map: &HashMap<String, yh_filemanager_vfs_storage_hub::VfsFileInfo>,
) -> anyhow::Result<()> {
    let dst_root_normalized = dst_root.trim_end_matches('/');
    let dst_root_depth = path_depth(dst_root_normalized);
    let mut extra_paths: Vec<String> = dst_map
        .keys()
        .filter_map(|key| {
            if key.is_empty() || *key == "." || *key == "./" || source_map.contains_key(key) {
                return None;
            }
            let joined = join_root(dst_root, key);
            let joined_normalized = joined.trim_end_matches('/');
            if joined_normalized == dst_root_normalized
                || joined_normalized == format!("{}/.", dst_root_normalized)
            {
                return None;
            }
            if path_depth(joined_normalized) <= dst_root_depth {
                return None;
            }
            Some(joined)
        })
        .collect();
    extra_paths.sort_by_key(|path| std::cmp::Reverse(path_depth(path)));
    for path in extra_paths {
        delete_path_recursive(Arc::clone(dst_storage), path.clone())
            .await
            .with_context(|| format!("Failed to delete mirror extra path '{}'", path))?;
    }
    Ok(())
}

async fn sync_unidirectional(
    src_storage: &Arc<dyn VfsStorage>,
    src_root: &str,
    dst_storage: &Arc<dyn VfsStorage>,
    dst_root: &str,
    delete_extras: bool,
) -> anyhow::Result<()> {
    if src_root != "/" && !src_storage.exists(src_root).await? {
        return Err(anyhow!("Source directory '{}' does not exist", src_root));
    }
    ensure_directory_exists(dst_storage, dst_root).await?;
    let source_map = collect_tree(src_storage, src_root).await?;
    let dst_map = collect_tree(dst_storage, dst_root).await?;
    let source_debug = debug_tree_entries(&source_map);
    let dst_debug = debug_tree_entries(&dst_map);

    let mut dir_entries: Vec<_> = source_map
        .iter()
        .filter(|(_, info)| info.is_dir)
        .map(|(relative, _)| relative.clone())
        .collect();
    dir_entries.sort_by_key(|path| path_depth(path));
    for relative in dir_entries {
        dst_storage
            .create_dir_all(&join_root(dst_root, &relative))
            .await
            .with_context(|| {
                format!(
                    "Mirror sync create_dir failed src_root='{}' dst_root='{}' relative='{}' src={:?} dst={:?}",
                    src_root, dst_root, relative, source_debug, dst_debug
                )
            })?;
    }

    let mut file_entries: Vec<_> = source_map.iter().filter(|(_, info)| !info.is_dir).collect();
    file_entries.sort_by_key(|(relative, _)| path_depth(relative));
    for (relative, src_info) in file_entries {
        let dst_info = dst_map.get(relative.as_str());
        let should_copy = match dst_info {
            None => true,
            Some(info) if info.is_dir => true,
            Some(info) => {
                compare_modified(src_info.modified, info.modified) == std::cmp::Ordering::Greater
                    || src_info.size != info.size
            }
        };
        if should_copy {
            copy_file_between(
                src_storage,
                src_info.path.as_ref(),
                dst_storage,
                &join_root(dst_root, relative),
            )
            .await
            .with_context(|| {
                format!(
                    "Mirror sync copy_file failed src_root='{}' dst_root='{}' relative='{}' src={:?} dst={:?}",
                    src_root, dst_root, relative, source_debug, dst_debug
                )
            })?;
        }
    }

    if delete_extras {
        delete_extra_paths(dst_storage, dst_root, &source_map, &dst_map)
            .await
            .with_context(|| {
                format!(
                    "Mirror sync delete_extras failed src_root='{}' dst_root='{}' src={:?} dst={:?}",
                    src_root, dst_root, source_debug, dst_debug
                )
            })?;
    }
    Ok(())
}

async fn sync_bidirectional_keep(
    left_storage: &Arc<dyn VfsStorage>,
    left_root: &str,
    right_storage: &Arc<dyn VfsStorage>,
    right_root: &str,
) -> anyhow::Result<()> {
    let left_exists = left_storage.exists(left_root).await?;
    let right_exists = right_storage.exists(right_root).await?;
    if left_exists {
        ensure_directory_exists(right_storage, right_root).await?;
    }
    if right_exists {
        ensure_directory_exists(left_storage, left_root).await?;
    }
    let left_map = collect_tree(left_storage, left_root).await?;
    let right_map = collect_tree(right_storage, right_root).await?;
    let mut all_paths = BTreeSet::new();
    all_paths.extend(left_map.keys().cloned());
    all_paths.extend(right_map.keys().cloned());

    for relative in &all_paths {
        let left_info = left_map.get(relative.as_str());
        let right_info = right_map.get(relative.as_str());
        match (left_info, right_info) {
            (Some(info), None) if info.is_dir => {
                let _ = right_storage
                    .create_dir_all(&join_root(right_root, relative))
                    .await?;
            }
            (None, Some(info)) if info.is_dir => {
                let _ = left_storage
                    .create_dir_all(&join_root(left_root, relative))
                    .await?;
            }
            (Some(info), None) => {
                copy_file_between(
                    left_storage,
                    info.path.as_ref(),
                    right_storage,
                    &join_root(right_root, relative),
                )
                .await?;
            }
            (None, Some(info)) => {
                copy_file_between(
                    right_storage,
                    info.path.as_ref(),
                    left_storage,
                    &join_root(left_root, relative),
                )
                .await?;
            }
            (Some(left_info), Some(right_info)) if left_info.is_dir && right_info.is_dir => {}
            (Some(left_info), Some(right_info)) if left_info.is_dir || right_info.is_dir => {
                return Err(anyhow!(
                    "Path '{}' conflicts between file and directory across sync targets",
                    relative
                ));
            }
            (Some(left_info), Some(right_info)) => {
                match compare_modified(left_info.modified, right_info.modified) {
                    std::cmp::Ordering::Greater => {
                        copy_file_between(
                            left_storage,
                            left_info.path.as_ref(),
                            right_storage,
                            &join_root(right_root, relative),
                        )
                        .await?;
                    }
                    std::cmp::Ordering::Less => {
                        copy_file_between(
                            right_storage,
                            right_info.path.as_ref(),
                            left_storage,
                            &join_root(left_root, relative),
                        )
                        .await?;
                    }
                    std::cmp::Ordering::Equal => {
                        if left_info.size != right_info.size {
                            copy_file_between(
                                left_storage,
                                left_info.path.as_ref(),
                                right_storage,
                                &join_root(right_root, relative),
                            )
                            .await?;
                        }
                    }
                }
            }
            (None, None) => {}
        }
    }
    Ok(())
}

async fn role_mount_policy(role_id: i16) -> RoleMountPolicy {
    let cfg = yh_filemanager_vfs_storage_hub::get_vfs_hub_config().await;
    let role_id = role_id.to_string();
    cfg.get_policies()
        .iter()
        .find(|policy| policy.role_id.as_deref() == Some(role_id.as_str()))
        .map(|policy| RoleMountPolicy {
            max_private_mounts: policy.max_private_mounts.unwrap_or(0),
            min_sync_interval_minutes: policy.min_mount_sync_interval_minutes.unwrap_or(5),
            max_sync_timeout_secs: policy.max_mount_sync_timeout_secs.unwrap_or(900),
        })
        .unwrap_or(RoleMountPolicy {
            max_private_mounts: 0,
            min_sync_interval_minutes: 5,
            max_sync_timeout_secs: 900,
        })
}

fn build_policy_snapshot(
    policy: &RoleMountPolicy,
    current_mounts: usize,
) -> RemoteMountPolicySnapshot {
    RemoteMountPolicySnapshot {
        max_private_mounts: policy.max_private_mounts,
        min_sync_interval_minutes: policy.min_sync_interval_minutes,
        max_sync_timeout_secs: policy.max_sync_timeout_secs,
        current_mounts,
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

async fn validate_mount_input(
    db: &Arc<DatabaseConnection>,
    storage_hub: &Arc<VfsStorageHub>,
    user_id: &str,
    role_id: i16,
    current_mount_id: Option<&str>,
    allow_admin_override_limits: bool,
    input: &mut PrivateRemoteMountInput,
) -> anyhow::Result<RoleMountPolicy> {
    let policy = role_mount_policy(role_id).await;
    let role_id_str = role_id.to_string();
    if policy.max_private_mounts == 0 && current_mount_id.is_none() && !allow_admin_override_limits
    {
        return Err(anyhow!(
            "Your user group does not allow private remote mounts."
        ));
    }
    if !SUPPORTED_REMOTE_DRIVERS.contains(&input.driver.as_str()) {
        return Err(anyhow!(
            "Unsupported remote storage driver: {}",
            input.driver
        ));
    }
    input.root = normalize_remote_root(&input.root);
    input.mount_dir = crate::utils::normalize_logical_path(&input.mount_dir);
    input.sync_peer_dir = normalize_optional_dir(std::mem::take(&mut input.sync_peer_dir));
    ensure_mount_dir_safe(&input.mount_dir)?;
    validate_sync_mode(input.sync_mode)?;
    if input.sync_interval_minutes < policy.min_sync_interval_minutes as i64 {
        return Err(anyhow!(
            "Sync interval must be at least {} minutes for your user group.",
            policy.min_sync_interval_minutes
        ));
    }
    if input.sync_timeout_secs <= 0 || input.sync_timeout_secs > policy.max_sync_timeout_secs as i64
    {
        return Err(anyhow!(
            "Sync timeout must be between 1 and {} seconds for your user group.",
            policy.max_sync_timeout_secs
        ));
    }
    input.options = sanitize_options(std::mem::take(&mut input.options));

    let user_settings = storage_hub
        .ensure_user_settings(db.as_ref(), user_id, &role_id_str)
        .await?;
    if let Some(protected_root) = user_settings
        .protected_root
        .as_deref()
        .map(str::trim)
        .map(str::to_string)
        .filter(|value| !value.is_empty())
        && is_path_overlap(&input.mount_dir, &protected_root)
    {
        return Err(anyhow!(
            "Phase 1 does not support mount directories that overlap with the protected root."
        ));
    }

    let base_engine = storage_hub
        .create_scoped_engine(Arc::clone(db), user_id, &role_id_str, None)
        .await?;
    let base_storage: Arc<dyn VfsStorage> = base_engine;

    let parent_dir = parent_dir(&input.mount_dir);
    if parent_dir != "/" {
        let parent_info = base_storage
            .stat(&parent_dir)
            .await
            .with_context(|| format!("Mount parent directory '{}' does not exist", parent_dir))?;
        if !parent_info.is_dir {
            return Err(anyhow!(
                "Mount parent '{}' must be a directory.",
                parent_dir
            ));
        }
    }
    if current_mount_id.is_none()
        && input.mount_dir != "/"
        && base_storage.exists(&input.mount_dir).await?
    {
        return Err(anyhow!(
            "Mount directory '{}' already exists in VFS. Please choose an empty target path.",
            input.mount_dir
        ));
    }
    if let Some(peer_dir) = &input.sync_peer_dir {
        let peer_info = base_storage
            .stat(peer_dir)
            .await
            .with_context(|| format!("Sync peer directory '{}' does not exist", peer_dir))?;
        if !peer_info.is_dir {
            return Err(anyhow!("Sync peer '{}' must be a directory.", peer_dir));
        }
        if is_path_overlap(&input.mount_dir, peer_dir) {
            return Err(anyhow!(
                "Mount directory and sync peer directory cannot overlap."
            ));
        }
    }

    let existing_mounts = RemoteMountService::list_user_mounts(db.as_ref(), user_id).await?;
    let mount_count = existing_mounts
        .iter()
        .filter(|item| current_mount_id != Some(item.model.id.as_str()))
        .count();
    if current_mount_id.is_none()
        && mount_count >= policy.max_private_mounts
        && !allow_admin_override_limits
    {
        return Err(anyhow!(
            "Your user group allows at most {} private remote mounts.",
            policy.max_private_mounts
        ));
    }
    for mount in &existing_mounts {
        if current_mount_id == Some(mount.model.id.as_str()) {
            continue;
        }
        if is_path_overlap(&input.mount_dir, &mount.model.mount_dir) {
            return Err(anyhow!(
                "Mount directory '{}' overlaps with existing mount '{}'.",
                input.mount_dir,
                mount.model.mount_dir
            ));
        }
        if let Some(peer_dir) = &input.sync_peer_dir
            && is_path_overlap(peer_dir, &mount.model.mount_dir)
        {
            return Err(anyhow!(
                "Sync peer directory '{}' overlaps with mount '{}'.",
                peer_dir,
                mount.model.mount_dir
            ));
        }
    }

    let test_snapshot = RemoteMountSnapshot {
        model: yh_filemanager_vfs_storage_hub::business::entities::remote_mount::Model {
            id: current_mount_id.unwrap_or("preview").to_string(),
            user_id: user_id.to_string(),
            name: input.name.clone(),
            driver: input.driver.clone(),
            root: input.root.clone(),
            mount_dir: input.mount_dir.clone(),
            sync_peer_dir: input.sync_peer_dir.clone(),
            sync_mode: input.sync_mode,
            sync_interval_minutes: input.sync_interval_minutes,
            sync_timeout_secs: input.sync_timeout_secs,
            enable: input.enable,
            options_json: "{}".to_string(),
            last_sync_at: None,
            next_sync_at: None,
            last_sync_status: None,
            last_error: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        },
        options: input.options.clone(),
    };
    let remote_storage = build_remote_storage(&test_snapshot).await?;
    let _ = remote_storage.list("/").await?;

    Ok(policy)
}

pub async fn list_user_private_mounts(
    db: Arc<DatabaseConnection>,
    user_id: &str,
    role_id: i16,
) -> anyhow::Result<MountListResult> {
    let mounts = RemoteMountService::list_user_mounts(db.as_ref(), user_id).await?;
    let policy = role_mount_policy(role_id).await;
    Ok(MountListResult {
        policy: build_policy_snapshot(&policy, mounts.len()),
        mounts,
    })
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
        let policy = role_mount_policy(user.role_id).await;
        let current_mounts = counts.get(&user.user_id).copied().unwrap_or(0);
        items.push(AdminRemoteMountRecord {
            user,
            policy: build_policy_snapshot(&policy, current_mounts),
            mount,
        });
    }

    Ok(AdminRemoteMountListResult { items })
}

pub async fn create_user_private_mount(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    user_id: &str,
    role_id: i16,
    allow_admin_override_limits: bool,
    mut input: PrivateRemoteMountInput,
) -> anyhow::Result<RemoteMountSnapshot> {
    let _policy = validate_mount_input(
        &db,
        &storage_hub,
        user_id,
        role_id,
        None,
        allow_admin_override_limits,
        &mut input,
    )
    .await?;
    let model = RemoteMountService::create_mount(
        db.as_ref(),
        NewRemoteMount {
            id: uuid::Uuid::now_v7().to_string(),
            user_id: user_id.to_string(),
            name: input.name,
            driver: input.driver,
            root: input.root,
            mount_dir: input.mount_dir,
            sync_peer_dir: input.sync_peer_dir,
            sync_mode: input.sync_mode,
            sync_interval_minutes: input.sync_interval_minutes,
            sync_timeout_secs: input.sync_timeout_secs,
            enable: input.enable,
            options: input.options.clone(),
        },
    )
    .await?;
    Ok(RemoteMountSnapshot {
        model,
        options: input.options,
    })
}

pub async fn update_user_private_mount(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    user_id: &str,
    role_id: i16,
    mount_id: &str,
    allow_admin_override_limits: bool,
    mut input: PrivateRemoteMountInput,
) -> anyhow::Result<RemoteMountSnapshot> {
    let _policy = validate_mount_input(
        &db,
        &storage_hub,
        user_id,
        role_id,
        Some(mount_id),
        allow_admin_override_limits,
        &mut input,
    )
    .await?;
    let updated = RemoteMountService::update_mount(
        db.as_ref(),
        user_id,
        mount_id,
        RemoteMountUpdatePatch {
            name: Some(input.name),
            driver: Some(input.driver),
            root: Some(input.root),
            mount_dir: Some(input.mount_dir),
            sync_peer_dir: Some(input.sync_peer_dir),
            sync_mode: Some(input.sync_mode),
            sync_interval_minutes: Some(input.sync_interval_minutes),
            sync_timeout_secs: Some(input.sync_timeout_secs),
            enable: Some(input.enable),
            options: Some(input.options.clone()),
            reset_schedule: true,
        },
    )
    .await?
    .ok_or_else(|| anyhow!("Mount not found: {}", mount_id))?;
    Ok(RemoteMountSnapshot {
        model: updated,
        options: input.options,
    })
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

async fn execute_mount_sync(
    mount: &RemoteMountSnapshot,
    local_storage: Arc<dyn VfsStorage>,
    remote_storage: Arc<dyn VfsStorage>,
    effective_interval_minutes: i64,
    effective_timeout_secs: i64,
) -> anyhow::Result<Option<chrono::DateTime<chrono::Utc>>> {
    let peer_dir = mount.model.sync_peer_dir.as_deref().ok_or_else(|| {
        anyhow!(
            "Mount '{}' does not have a sync peer directory",
            mount.model.id
        )
    })?;
    let sync_mode = validate_sync_mode(mount.model.sync_mode)?;
    let sync_future = async {
        match sync_mode {
            RemoteMountSyncMode::PeerToMountKeep => {
                sync_unidirectional(&local_storage, peer_dir, &remote_storage, "/", false).await
            }
            RemoteMountSyncMode::PeerToMountMirror => {
                sync_unidirectional(&local_storage, peer_dir, &remote_storage, "/", true).await
            }
            RemoteMountSyncMode::MountToPeerKeep => {
                sync_unidirectional(&remote_storage, "/", &local_storage, peer_dir, false).await
            }
            RemoteMountSyncMode::MountToPeerMirror => {
                sync_unidirectional(&remote_storage, "/", &local_storage, peer_dir, true).await
            }
            RemoteMountSyncMode::BidirectionalKeep => {
                sync_bidirectional_keep(&remote_storage, "/", &local_storage, peer_dir).await
            }
        }
    };
    tokio::time::timeout(
        std::time::Duration::from_secs(effective_timeout_secs.max(1) as u64),
        sync_future,
    )
    .await
    .map_err(|_| {
        anyhow!(
            "Mount sync timed out after {} seconds",
            effective_timeout_secs
        )
    })??;
    Ok(Some(
        Utc::now() + Duration::minutes(effective_interval_minutes.max(1)),
    ))
}

pub async fn sync_user_private_mount(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    user_id: &str,
    role_id: i16,
    mount_id: &str,
) -> anyhow::Result<RemoteMountSnapshot> {
    let lock = lock_for_mount(mount_id);
    let _guard = lock.lock().await;
    let role_id_str = role_id.to_string();

    let mount = RemoteMountService::get_user_mount(db.as_ref(), user_id, mount_id)
        .await?
        .ok_or_else(|| anyhow!("Mount not found: {}", mount_id))?;
    let policy = role_mount_policy(role_id).await;
    let effective_interval = mount
        .model
        .sync_interval_minutes
        .max(policy.min_sync_interval_minutes as i64);
    let effective_timeout = mount
        .model
        .sync_timeout_secs
        .min(policy.max_sync_timeout_secs as i64)
        .max(1);

    RemoteMountService::mark_sync_running(db.as_ref(), mount_id).await?;
    let local_engine = storage_hub
        .create_scoped_engine(Arc::clone(&db), user_id, &role_id_str, None)
        .await?;
    let local_storage: Arc<dyn VfsStorage> = local_engine;
    let remote_storage = build_remote_storage(&mount).await?;

    let result = execute_mount_sync(
        &mount,
        local_storage,
        remote_storage,
        effective_interval,
        effective_timeout,
    )
    .await;

    match result {
        Ok(next_sync_at) => {
            RemoteMountService::mark_sync_finished(
                db.as_ref(),
                mount_id,
                "success",
                None,
                next_sync_at,
            )
            .await?;
        }
        Err(error) => {
            RemoteMountService::mark_sync_finished(
                db.as_ref(),
                mount_id,
                "failed",
                Some(error.to_string()),
                Some(Utc::now() + Duration::minutes(effective_interval.max(1))),
            )
            .await?;
            return Err(error);
        }
    }

    RemoteMountService::get_user_mount(db.as_ref(), user_id, mount_id)
        .await?
        .ok_or_else(|| anyhow!("Mount not found after sync: {}", mount_id))
}

pub async fn run_due_private_mount_syncs(
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
) -> anyhow::Result<()> {
    let mounts = RemoteMountService::list_due_mounts(db.as_ref(), Utc::now()).await?;
    for mount in mounts {
        let mount_id = mount.model.id.clone();
        let role_id = match current_role_id(db.as_ref(), &mount.model.user_id).await {
            Ok(role_id) => role_id,
            Err(error) => {
                yh_console_log::yhlog(
                    "warn",
                    &format!(
                        "Skip remote mount '{}' due to role lookup error: {}",
                        mount_id, error
                    ),
                );
                continue;
            }
        };
        if let Err(error) = sync_user_private_mount(
            Arc::clone(&db),
            Arc::clone(&storage_hub),
            &mount.model.user_id,
            role_id,
            &mount_id,
        )
        .await
        {
            yh_console_log::yhlog(
                "warn",
                &format!("Remote mount sync '{}' failed: {}", mount_id, error),
            );
        }
    }
    Ok(())
}

impl FileManagerService {
    pub async fn list_private_remote_mounts(
        &self,
        context: &yh_api_middlewares::request_context::RequestContext,
    ) -> anyhow::Result<MountListResult> {
        let (user_id, role_id) = context_user_and_role(context)?;
        list_user_private_mounts(Arc::clone(&self.db), user_id, role_id).await
    }

    pub async fn create_private_remote_mount(
        &self,
        context: &yh_api_middlewares::request_context::RequestContext,
        input: PrivateRemoteMountInput,
    ) -> anyhow::Result<RemoteMountSnapshot> {
        let (user_id, role_id) = context_user_and_role(context)?;
        create_user_private_mount(
            Arc::clone(&self.db),
            Arc::clone(&self.storage_hub),
            user_id,
            role_id,
            false,
            input,
        )
        .await
    }

    pub async fn update_private_remote_mount(
        &self,
        context: &yh_api_middlewares::request_context::RequestContext,
        mount_id: &str,
        input: PrivateRemoteMountInput,
    ) -> anyhow::Result<RemoteMountSnapshot> {
        let (user_id, role_id) = context_user_and_role(context)?;
        update_user_private_mount(
            Arc::clone(&self.db),
            Arc::clone(&self.storage_hub),
            user_id,
            role_id,
            mount_id,
            false,
            input,
        )
        .await
    }

    pub async fn delete_private_remote_mount(
        &self,
        context: &yh_api_middlewares::request_context::RequestContext,
        mount_id: &str,
    ) -> anyhow::Result<()> {
        let user_id = context
            .user_id
            .as_ref()
            .ok_or_else(|| anyhow!("User not authenticated"))?;
        delete_user_private_mount(Arc::clone(&self.db), user_id, mount_id).await
    }

    pub async fn sync_private_remote_mount(
        &self,
        context: &yh_api_middlewares::request_context::RequestContext,
        mount_id: &str,
    ) -> anyhow::Result<RemoteMountSnapshot> {
        let (user_id, role_id) = context_user_and_role(context)?;
        sync_user_private_mount(
            Arc::clone(&self.db),
            Arc::clone(&self.storage_hub),
            user_id,
            role_id,
            mount_id,
        )
        .await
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
        create_user_private_mount(
            Arc::clone(&self.db),
            Arc::clone(&self.storage_hub),
            user_id,
            role_id,
            true,
            input,
        )
        .await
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
        update_user_private_mount(
            Arc::clone(&self.db),
            Arc::clone(&self.storage_hub),
            user_id,
            role_id,
            mount_id,
            true,
            input,
        )
        .await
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

    pub async fn sync_private_remote_mount_for_user(
        &self,
        context: &yh_api_middlewares::request_context::RequestContext,
        user_id: &str,
        mount_id: &str,
    ) -> anyhow::Result<RemoteMountSnapshot> {
        if !context.is_admin() {
            return Err(anyhow!("Admin required"));
        }
        let role_id = current_role_id(self.db.as_ref(), user_id).await?;
        sync_user_private_mount(
            Arc::clone(&self.db),
            Arc::clone(&self.storage_hub),
            user_id,
            role_id,
            mount_id,
        )
        .await
    }
}
