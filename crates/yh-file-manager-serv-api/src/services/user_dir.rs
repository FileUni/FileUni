use crate::services::types::FileManagerService;
use rand::RngCore;
use sea_orm::{EntityTrait, QuerySelect};
use std::sync::Arc;
use yh_api_middlewares::request_context::RequestContext;
use yh_filemanager_vfs_storage_hub::VfsStorage;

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

pub(crate) fn path_matches_protected_root(path: &str, protected_root: &str) -> bool {
    let normalized_path = crate::utils::normalize_logical_path_without_trailing_slash(path);
    let normalized_root =
        crate::utils::normalize_logical_path_without_trailing_slash(protected_root);
    if normalized_root == "/" {
        return true;
    }
    normalized_path == normalized_root || normalized_path.starts_with(&(normalized_root + "/"))
}

fn is_reserved_protected_root(path: &str) -> bool {
    matches!(
        path,
        "/.recycle_bin" | "/.thumbs" | "/.virtual" | "/.protected"
    ) || path.starts_with("/.recycle_bin/")
        || path.starts_with("/.thumbs/")
        || path.starts_with("/.virtual/")
        || path.starts_with("/.protected/")
}

impl FileManagerService {
    async fn load_user_protected_root(
        &self,
        user_id: &str,
        role_id: &str,
    ) -> anyhow::Result<Option<String>> {
        let settings = self
            .storage_hub
            .ensure_user_settings(&self.db, user_id, role_id)
            .await?;
        Ok(settings
            .protected_root
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string))
    }

    pub(crate) async fn protected_subdir_root_for_user(
        &self,
        user_id: &str,
        role_id: &str,
    ) -> anyhow::Result<Option<String>> {
        let protected_root = self.load_user_protected_root(user_id, role_id).await?;
        Ok(protected_root.filter(|root| root != "/"))
    }

    pub(crate) async fn protected_subdir_root_for_context(
        &self,
        context: &RequestContext,
    ) -> anyhow::Result<Option<String>> {
        let user_id = context
            .user_id
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("User not logged in"))?;
        let user_info = context
            .user_info
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("User info not found"))?;
        self.protected_subdir_root_for_user(user_id, &user_info.role_id.to_string())
            .await
    }

    pub(crate) async fn is_path_in_protected_subdir_for_user(
        &self,
        user_id: &str,
        role_id: &str,
        path: &str,
    ) -> anyhow::Result<bool> {
        let Some(root) = self
            .protected_subdir_root_for_user(user_id, role_id)
            .await?
        else {
            return Ok(false);
        };
        Ok(path_matches_protected_root(path, &root))
    }

    pub(crate) async fn is_path_in_protected_subdir(
        &self,
        context: &RequestContext,
        path: &str,
    ) -> anyhow::Result<bool> {
        let Some(root) = self.protected_subdir_root_for_context(context).await? else {
            return Ok(false);
        };
        Ok(path_matches_protected_root(path, &root))
    }

    pub(crate) async fn ensure_thumbnail_allowed_for_user_path(
        &self,
        user_id: &str,
        role_id: &str,
        path: &str,
    ) -> anyhow::Result<()> {
        if self
            .is_path_in_protected_subdir_for_user(user_id, role_id, path)
            .await?
        {
            return Err(anyhow::anyhow!(
                "Thumbnail is disabled for protected subdirectory storage"
            ));
        }
        Ok(())
    }

    pub(crate) async fn ensure_thumbnail_allowed_for_context_path(
        &self,
        context: &RequestContext,
        path: &str,
    ) -> anyhow::Result<()> {
        let user_id = context
            .user_id
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("User not logged in"))?;
        let user_info = context
            .user_info
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("User info not found"))?;
        self.ensure_thumbnail_allowed_for_user_path(user_id, &user_info.role_id.to_string(), path)
            .await
    }


    pub async fn get_storage_for_user(
        &self,
        context: &RequestContext,
    ) -> anyhow::Result<Arc<dyn VfsStorage>> {
        let user_info = context
            .user_info
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("User info not found"))?;
        let role_id_str = user_info.role_id.to_string();
        let journal_logger = Arc::clone(&self.journal_logger);
        let journal_recorder: Arc<dyn yh_filemanager_vfs_storage_hub::vfs::VfsJournalRecorder> =
            journal_logger;
        self.storage_hub
            .create_user_storage(
                Arc::clone(&self.db),
                &user_info.user_id,
                &role_id_str,
                Some(journal_recorder),
            )
            .await
            .map_err(|e| anyhow::anyhow!(e.to_string()))
    }

    pub async fn get_storage_by_id(
        &self,
        user_id: &str,
        role_id: &str,
    ) -> anyhow::Result<Arc<dyn VfsStorage>> {
        let journal_logger = Arc::clone(&self.journal_logger);
        let journal_recorder: Arc<dyn yh_filemanager_vfs_storage_hub::vfs::VfsJournalRecorder> =
            journal_logger;
        self.storage_hub
            .create_user_storage(
                Arc::clone(&self.db),
                user_id,
                role_id,
                Some(journal_recorder),
            )
            .await
            .map_err(|e| anyhow::anyhow!(e.to_string()))
    }

    pub async fn get_storage_by_user_id(
        &self,
        user_id: &str,
    ) -> anyhow::Result<Arc<dyn VfsStorage>> {
        use yh_user_center::models::users;
        let parsed_user_id = yh_user_center::utils::parse_user_id(user_id)
            .map_err(|e| anyhow::anyhow!("Invalid user ID format: {}", e))?;
        let role_id = users::Entity::find_by_id(parsed_user_id)
            .select_only()
            .column(users::Column::RoleId)
            .into_tuple::<(i16,)>()
            .one(&*self.db)
            .await?
            .ok_or_else(|| anyhow::anyhow!("User not found: {}", user_id))?
            .0;
        self.get_storage_by_id(user_id, &role_id.to_string()).await
    }

    pub async fn get_s3_keys_for_user(
        &self,
        context: &RequestContext,
        target_user_id: Option<&str>,
    ) -> anyhow::Result<(Option<String>, Option<String>)> {
        use yh_user_center::models::users;
        let user_id = if let Some(target) = target_user_id {
            if !context.is_admin() {
                return Err(anyhow::anyhow!("Access denied: Admin privileges required"));
            }
            target
        } else {
            context
                .user_id
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("User not logged in"))?
        };

        let role_id = if let Some(info) = &context.user_info
            && info.user_id.as_ref() == user_id
        {
            info.role_id.to_string()
        } else {
            let parsed_user_id =
                yh_user_center::utils::parse_user_id(user_id).map_err(anyhow::Error::msg)?;
            users::Entity::find_by_id(parsed_user_id)
                .select_only()
                .column(users::Column::RoleId)
                .into_tuple::<(i16,)>()
                .one(&*self.db)
                .await?
                .ok_or_else(|| anyhow::anyhow!("User not found"))?
                .0
                .to_string()
        };
        let settings = self
            .storage_hub
            .ensure_user_settings(&self.db, user_id, &role_id)
            .await?;
        Ok((
            settings
                .s3_access_key
                .as_ref()
                .map(std::borrow::ToOwned::to_owned),
            settings
                .s3_secret_key
                .as_ref()
                .map(std::borrow::ToOwned::to_owned),
        ))
    }

    pub async fn regenerate_s3_keys_for_user(
        &self,
        context: &RequestContext,
        target_user_id: Option<&str>,
    ) -> anyhow::Result<(String, String)> {
        use rand::Rng;
        use yh_user_center::models::users;
        let user_id = if let Some(target) = target_user_id {
            if !context.is_admin() {
                return Err(anyhow::anyhow!("Access denied: Admin privileges required"));
            }
            target
        } else {
            context
                .user_id
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("User not logged in"))?
        };

        let role_id = if let Some(info) = &context.user_info
            && info.user_id.as_ref() == user_id
        {
            info.role_id.to_string()
        } else {
            let parsed_user_id =
                yh_user_center::utils::parse_user_id(user_id).map_err(anyhow::Error::msg)?;
            users::Entity::find_by_id(parsed_user_id)
                .select_only()
                .column(users::Column::RoleId)
                .into_tuple::<(i16,)>()
                .one(&*self.db)
                .await?
                .ok_or_else(|| anyhow::anyhow!("User not found"))?
                .0
                .to_string()
        };
        let settings = self
            .storage_hub
            .ensure_user_settings(&self.db, user_id, &role_id)
            .await?;
        let access_key: String = rand::thread_rng()
            .sample_iter(&rand::distributions::Alphanumeric)
            .take(20)
            .map(char::from)
            .collect();
        let secret_key: String = rand::thread_rng()
            .sample_iter(&rand::distributions::Alphanumeric)
            .take(40)
            .map(char::from)
            .collect();
        yh_filemanager_vfs_storage_hub::business::services::UserSettingsService::update_user_settings_patch(
            &self.db,
            settings.user_id.as_str(),
            &yh_filemanager_vfs_storage_hub::business::services::UserSettingsUpdatePatch {
                s3_access_key: Some(Some(access_key.clone())),
                s3_secret_key: Some(Some(secret_key.clone())),
                ..Default::default()
            },
        )
        .await?;
        self.storage_hub
            .invalidate_user_settings_cache(settings.user_id.as_str());
        Ok((access_key, secret_key))
    }

    pub async fn get_user_file_settings_snapshot(
        &self,
        user_id: &str,
        role_id: &str,
    ) -> anyhow::Result<Arc<yh_filemanager_vfs_storage_hub::business::services::UserSettingsSnapshot>>
    {
        let info = self
            .storage_hub
            .ensure_user_settings(&self.db, user_id, role_id)
            .await?;
        Ok(Arc::new(
            yh_filemanager_vfs_storage_hub::business::services::UserSettingsSnapshot::from(
                info.as_ref(),
            ),
        ))
    }
    pub async fn get_user_file_settings(
        &self,
        context: &RequestContext,
    ) -> anyhow::Result<serde_json::Value> {
        let user_id = context
            .user_id
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("User not logged in"))?;
        let user_info = context
            .user_info
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("User info not found"))?;
        let info = self
            .storage_hub
            .ensure_user_settings(&self.db, user_id, &user_info.role_id.to_string())
            .await?;
        Ok(serde_json::json!({
            "user_id": info.user_id.as_str(),
            "pool_name": info.pool_name.as_str(),
            "base_dir": info.base_dir.as_str(),
            "storage_type": "vfs",
            "sftp_enable_password": info.sftp_enable_password,
            "s3_access_key": info.s3_access_key.clone(),
            "s3_secret_key": info.s3_secret_key.clone(),
            "storage_quota": info.storage_quota,
            "storage_used": info.storage_used,
            "thumbnail_disable_text": info.thumbnail_disable_text,
            "thumbnail_disable_markdown": info.thumbnail_disable_markdown,
            "thumbnail_disable_pdf": info.thumbnail_disable_pdf,
            "thumbnail_disable_image": info.thumbnail_disable_image,
            "thumbnail_disable_video": info.thumbnail_disable_video,
            "thumbnail_disable_audio": info.thumbnail_disable_audio,
            "thumbnail_disable_office": info.thumbnail_disable_office,
            "thumbnail_disable_tex": info.thumbnail_disable_tex,
            "thumbnail_directory_mode": info.thumbnail_directory_mode.clone(),
            "show_thumbnail_directories": info.show_thumbnail_directories,
        }))
    }
    pub async fn get_user_protected_storage_status(
        &self,
        context: &RequestContext,
    ) -> anyhow::Result<serde_json::Value> {
        let user_id = context
            .user_id
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("User not logged in"))?;
        let user_info = context
            .user_info
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("User info not found"))?;
        let vfs_cfg = yh_filemanager_vfs_storage_hub::config::get_vfs_hub_config().await;
        let protected = vfs_cfg.get_protected_storage();
        let info = self
            .storage_hub
            .ensure_user_settings(&self.db, user_id, &user_info.role_id.to_string())
            .await?;
        Ok(serde_json::json!({
            "enabled": info.protected_root.as_deref().is_some_and(|value| !value.trim().is_empty()),
            "protected_root": info.protected_root.clone(),
            "protected_mode": info.protected_mode.clone(),
            "protected_key_slot_id": info.protected_key_slot_id.clone(),
            "protected_enabled_at": info.protected_enabled_at.map(|value| value.to_rfc3339()),
            "protected_updated_at": info.protected_updated_at.map(|value| value.to_rfc3339()),
            "global_mode": protected.get_global_mode(),
            "subdir_trash_disabled": true,
            "subdir_thumbnail_disabled": true,
        }))
    }
    pub async fn enable_user_protected_storage(
        &self,
        context: &RequestContext,
        root: &str,
    ) -> anyhow::Result<serde_json::Value> {
        let user_id = context
            .user_id
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("User not logged in"))?;
        let user_info = context
            .user_info
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("User info not found"))?;
        let normalized_root = crate::utils::normalize_logical_path_without_trailing_slash(root);
        if is_reserved_protected_root(&normalized_root) {
            return Err(anyhow::anyhow!(
                "Protected storage cannot be enabled on reserved system directories"
            ));
        }

        let vfs_cfg = yh_filemanager_vfs_storage_hub::config::get_vfs_hub_config().await;
        let protected_cfg = vfs_cfg.get_protected_storage();
        let global_mode = protected_cfg.get_global_mode().to_string();
        if global_mode == "disabled" {
            return Err(anyhow::anyhow!(
                "Protected storage is disabled by the administrator"
            ));
        }

        let mounts = yh_filemanager_vfs_storage_hub::business::services::RemoteMountService::list_user_mounts(
            self.db.as_ref(),
            user_id,
        )
        .await?;
        if mounts
            .iter()
            .any(|mount| is_path_overlap(&normalized_root, &mount.model.mount_dir))
        {
            return Err(anyhow::anyhow!(
                "Protected storage does not support mount directories in phase 1"
            ));
        }

        let storage = self.get_storage_for_user(context).await?;
        if normalized_root == "/" && !storage.exists("/").await? {
            let _ = storage.create_dir("/").await?;
        }
        let info = storage.stat(&normalized_root).await?;
        if !info.is_dir {
            return Err(anyhow::anyhow!("Protected root must be a directory"));
        }
        let entries = storage.list(&normalized_root).await?;
        let has_visible_entries = if normalized_root == "/" {
            entries.into_iter().any(|entry| {
                let path = entry.path.as_ref();
                path != "/" && !path.starts_with("/.thumbs") && !path.starts_with("/.protected")
            })
        } else {
            !entries.is_empty()
        };
        if has_visible_entries {
            return Err(anyhow::anyhow!(
                "Phase 1 only allows enabling protected storage on an empty directory"
            ));
        }

        let settings = self
            .storage_hub
            .ensure_user_settings(&self.db, user_id, &user_info.role_id.to_string())
            .await?;
        if let Some(existing_root) = settings
            .protected_root
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            let existing_mode = settings
                .protected_mode
                .as_deref()
                .map(str::trim)
                .unwrap_or("");
            if existing_root == normalized_root && existing_mode == global_mode {
                return Ok(serde_json::json!({
                    "enabled": true,
                    "protected_root": normalized_root,
                    "protected_mode": global_mode,
                    "protected_key_slot_id": settings.protected_key_slot_id.clone(),
                    "protected_enabled_at": settings.protected_enabled_at.map(|value| value.to_rfc3339()),
                    "protected_updated_at": settings.protected_updated_at.map(|value| value.to_rfc3339()),
                    "global_mode": protected_cfg.get_global_mode(),
                    "subdir_trash_disabled": true,
                    "subdir_thumbnail_disabled": true,
                }));
            }
            return Err(anyhow::anyhow!(
                "This user already has a protected directory. Phase 1 does not support switching roots"
            ));
        }

        let key_slot_id = uuid::Uuid::now_v7().to_string();
        let now = chrono::Utc::now();
        let protected_wrapped_key = if global_mode == "encrypt" {
            let mut raw_key = [0u8; 32];
            rand::thread_rng().fill_bytes(&mut raw_key);
            let plaintext = hex::encode(raw_key);
            let wrap_key = protected_cfg.get_encrypt().get_binary_wrap_key();
            Some(
                yh_config_infra::aead::encrypt_to_string_v1(&plaintext, &wrap_key)
                    .map_err(anyhow::Error::msg)?,
            )
        } else {
            None
        };
        yh_filemanager_vfs_storage_hub::business::services::UserSettingsService::update_user_settings_patch(
            &self.db,
            user_id.as_ref(),
            &yh_filemanager_vfs_storage_hub::business::services::UserSettingsUpdatePatch {
                protected_root: Some(Some(normalized_root.clone())),
                protected_mode: Some(Some(global_mode.clone())),
                protected_key_slot_id: Some(Some(key_slot_id.clone())),
                protected_wrapped_key: Some(protected_wrapped_key),
                protected_enabled_at: Some(Some(now)),
                protected_updated_at: Some(Some(now)),
                ..Default::default()
            },
        )
        .await?;
        self.storage_hub
            .invalidate_user_settings_cache(user_id.as_ref());

        Ok(serde_json::json!({
            "enabled": true,
            "protected_root": normalized_root,
            "protected_mode": global_mode,
            "protected_key_slot_id": key_slot_id,
            "protected_enabled_at": Some(now.to_rfc3339()),
            "protected_updated_at": Some(now.to_rfc3339()),
            "global_mode": protected_cfg.get_global_mode(),
            "subdir_trash_disabled": true,
            "subdir_thumbnail_disabled": true,
        }))
    }

    pub async fn update_user_file_settings(
        &self,
        context: &RequestContext,
        settings: serde_json::Value,
    ) -> anyhow::Result<()> {
        let user_id = context
            .user_id
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("User not logged in"))?;
        let user_info = context
            .user_info
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("User info not found"))?;
        self.storage_hub
            .ensure_user_settings(&self.db, user_id, &user_info.role_id.to_string())
            .await?;
        let patch = yh_filemanager_vfs_storage_hub::business::services::UserSettingsUpdatePatch {
            pool_name: settings
                .get("pool_name")
                .and_then(|v| v.as_str())
                .map(std::borrow::ToOwned::to_owned),
            storage_quota: settings.get("storage_quota").and_then(|v| v.as_i64()),
            thumbnail_disable_text: settings
                .get("thumbnail_disable_text")
                .and_then(|v| v.as_bool()),
            thumbnail_disable_markdown: settings
                .get("thumbnail_disable_markdown")
                .and_then(|v| v.as_bool()),
            thumbnail_disable_pdf: settings
                .get("thumbnail_disable_pdf")
                .and_then(|v| v.as_bool()),
            thumbnail_disable_image: settings
                .get("thumbnail_disable_image")
                .and_then(|v| v.as_bool()),
            thumbnail_disable_video: settings
                .get("thumbnail_disable_video")
                .and_then(|v| v.as_bool()),
            thumbnail_disable_audio: settings
                .get("thumbnail_disable_audio")
                .and_then(|v| v.as_bool()),
            thumbnail_disable_office: settings
                .get("thumbnail_disable_office")
                .and_then(|v| v.as_bool()),
            thumbnail_disable_tex: settings
                .get("thumbnail_disable_tex")
                .and_then(|v| v.as_bool()),
            thumbnail_directory_mode: settings
                .get("thumbnail_directory_mode")
                .and_then(|v| v.as_str())
                .map(|value| Some(value.to_string())),
            show_thumbnail_directories: settings
                .get("show_thumbnail_directories")
                .and_then(|v| v.as_bool()),
            ..Default::default()
        };
        yh_filemanager_vfs_storage_hub::business::services::UserSettingsService::update_user_settings_patch(
            &self.db,
            user_id.as_ref(),
            &patch,
        )
        .await?;
        self.storage_hub
            .invalidate_user_settings_cache(user_id.as_ref());
        Ok(())
    }
}
