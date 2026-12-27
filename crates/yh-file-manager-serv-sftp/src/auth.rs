use crate::error::{Result, SftpError};
use sea_orm::DatabaseConnection;
use ssh_key::PublicKey;
use std::sync::Arc;
use yh_filemanager_vfs_storage_hub::VfsStorage;
use yh_filemanager_vfs_storage_hub::VfsStorageHub;
use yh_filemanager_vfs_storage_hub::business::services::SshKeyService;
use yh_user_center::check_user_by_password::CheckUserByPasswordService;
use yh_user_center::models::Model as UserModel;
use yh_user_center::services::UserBasicService;

#[derive(Clone)]
pub struct SftpAuthenticator {
    db: Arc<DatabaseConnection>,
    storage_hub: Arc<VfsStorageHub>,
    journal_logger: Arc<yh_journal_log::JournalLogger>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
    config_path: Arc<str>,
}
impl std::fmt::Debug for SftpAuthenticator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SftpAuthenticator")
            .field("db", &"DatabaseConnection")
            .field("storage_hub", &"VfsStorageHub")
            .field("config_path", &self.config_path)
            .finish()
    }
}
impl SftpAuthenticator {

    pub fn new(
        db: Arc<DatabaseConnection>,
        storage_hub: Arc<VfsStorageHub>,
        journal_logger: Arc<yh_journal_log::JournalLogger>,
        sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
        config_path: Arc<str>,
    ) -> Self {
        Self {
            db,
            storage_hub,
            journal_logger,
            sentinel,
            config_path,
        }
    }

    pub fn config_path(&self) -> Arc<str> {
        Arc::clone(&self.config_path)
    }

    fn verify_ssh_public_key(&self, stored_key: &str, provided_key: &str) -> Result<bool> {
        let stored_key = stored_key.trim();
        let provided_key = provided_key.trim();
        if !provided_key.starts_with("ssh-") {
            return Ok(false);
        }
        let parsed_stored =
            PublicKey::from_openssh(stored_key).map_err(|e| SftpError::Key(e.to_string()))?;
        let parsed_provided =
            PublicKey::from_openssh(provided_key).map_err(|e| SftpError::Key(e.to_string()))?;
        let stored_bytes = parsed_stored
            .to_bytes()
            .map_err(|e| SftpError::Key(format!("Failed to serialize stored key: {}", e)))?;
        let provided_bytes = parsed_provided
            .to_bytes()
            .map_err(|e| SftpError::Key(format!("Failed to serialize provided key: {}", e)))?;
        Ok(stored_bytes == provided_bytes)
    }
    pub async fn authenticate_and_get_dir(
        &self,
        username: &str,
        password: &str,
        remote_ip: &str,
    ) -> Result<AuthResult> {

        let assessment = self
            .sentinel
            .pre_auth_check(remote_ip, username, "SFTP_PASS")
            .await;
        if assessment.recommendation != yh_safeaccess_guard::AuthRecommendation::Allow {
            return Err(SftpError::AuthFailed);
        }
        let res =
            CheckUserByPasswordService::check_user_by_password(&self.db, username, password).await;

        let is_success = matches!(res, Ok(Some(_)));
        self.sentinel
            .report_auth_result(remote_ip, username, "SFTP_PASS", is_success)
            .await;
        match res {
            Ok(Some(user_model)) => {
                let user_id_str = user_model.id.to_string();
                let role_id_str = user_model.role_id.to_string();
                let user_settings = self
                    .storage_hub
                    .ensure_user_settings(self.db.as_ref(), &user_id_str, &role_id_str)
                    .await
                    .map_err(|e| {
                        yh_console_log::yhlog(
                            "error",
                            &format!(
                                "SFTP: Failed to ensure user settings for {}: {}",
                                user_id_str, e
                            ),
                        );
                        SftpError::Database(
                            "Failed to initialize user storage settings".to_string(),
                        )
                    })?;
                if !user_settings.sftp_enable_password {
                    yh_console_log::yhlog(
                        "warn",
                        &format!("SFTP password auth denied for user {}", user_id_str),
                    );
                    return Err(SftpError::AuthFailed);
                }
                let journal_logger = Arc::clone(&self.journal_logger);
                let journal_recorder: Arc<
                    dyn yh_filemanager_vfs_storage_hub::vfs::VfsJournalRecorder,
                > = journal_logger;
                let engine = self
                    .storage_hub
                    .create_user_storage(
                        Arc::clone(&self.db),
                        &user_id_str,
                        &role_id_str,
                        Some(journal_recorder),
                    )
                    .await
                    .map_err(|e| {
                        yh_console_log::yhlog(
                            "error",
                            &format!(
                                "Failed to create scoped engine for SFTP user {}: {}",
                                user_id_str, e
                            ),
                        );
                        SftpError::AuthFailed
                    })?;
                Ok(AuthResult {
                    user_info: user_model,
                    engine,
                })
            }
            _ => Err(SftpError::AuthFailed),
        }
    }
    pub async fn verify_public_key(
        &self,
        username: &str,
        public_key_str: &str,
        remote_ip: &str,
    ) -> Result<AuthResult> {

        let assessment = self
            .sentinel
            .pre_auth_check(remote_ip, username, "SFTP_KEY")
            .await;
        if assessment.recommendation != yh_safeaccess_guard::AuthRecommendation::Allow {
            return Err(SftpError::AuthFailed);
        }
        let user_model_res = UserBasicService::get_user_by_username(&self.db, username).await;
        let user_model = match user_model_res {
            Ok(Some(u)) => u,
            _ => {
                self.sentinel
                    .report_auth_result(remote_ip, username, "SFTP_KEY", false)
                    .await;
                return Err(SftpError::AuthFailed);
            }
        };
        let user_id_str = user_model.id.to_string();
        let role_id_str = user_model.role_id.to_string();
        let keys = SshKeyService::list_keys(&self.db, &user_id_str).await?;
        let mut matched = false;
        for key in keys {
            match self.verify_ssh_public_key(&key.public_key, public_key_str) {
                Ok(true) => {
                    matched = true;
                    break;
                }
                Ok(false) => {}
                Err(e) => {
                    yh_console_log::yhlog(
                        "warn",
                        &format!("SFTP public key verify failed for user {}: {}", username, e),
                    );
                }
            }
        }

        self.sentinel
            .report_auth_result(remote_ip, username, "SFTP_KEY", matched)
            .await;
        if !matched {
            return Err(SftpError::AuthFailed);
        }
        let journal_logger = Arc::clone(&self.journal_logger);
        let journal_recorder: Arc<dyn yh_filemanager_vfs_storage_hub::vfs::VfsJournalRecorder> =
            journal_logger;
        let engine = self
            .storage_hub
            .create_user_storage(
                Arc::clone(&self.db),
                &user_id_str,
                &role_id_str,
                Some(journal_recorder),
            )
            .await
            .map_err(|e| {
                yh_console_log::yhlog(
                    "error",
                    &format!(
                        "Failed to create scoped engine for SFTP user {}: {}",
                        user_id_str, e
                    ),
                );
                SftpError::AuthFailed
            })?;
        Ok(AuthResult {
            user_info: user_model,
            engine,
        })
    }
}

#[derive(Clone)]
pub struct AuthResult {
    pub user_info: UserModel,
    pub engine: Arc<dyn VfsStorage>,
}
impl std::fmt::Debug for AuthResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthResult")
            .field("user_info", &self.user_info)
            .field("engine", &"VfsStorage")
            .finish()
    }
}

#[derive(Clone)]
pub struct SftpSessionState {
    pub auth_result: Option<AuthResult>,
    pub authenticated: bool,
    pub config_path: Arc<str>,
}
impl SftpSessionState {
    pub fn new(config_path: Arc<str>) -> Self {
        Self {
            auth_result: None,
            authenticated: false,
            config_path,
        }
    }
    pub fn set_auth_result(&mut self, auth_result: AuthResult) {
        self.auth_result = Some(auth_result);
        self.authenticated = true;
    }
    pub fn get_engine(&self) -> Option<Arc<dyn VfsStorage>> {
        self.auth_result.as_ref().map(|r| Arc::clone(&r.engine))
    }
    pub fn get_user(&self) -> Option<&UserModel> {
        self.auth_result.as_ref().map(|r| &r.user_info)
    }
    pub fn is_authenticated(&self) -> bool {
        self.authenticated
    }

    pub fn get_full_path(&self, path: &str) -> Option<std::path::PathBuf> {
        if !self.authenticated {
            return None;
        }

        let normalized = self.normalize_path(path);
        Some(normalized)
    }

    fn normalize_path(&self, path: &str) -> std::path::PathBuf {
        let path = path.trim_start_matches('/');
        if path.is_empty() {
            return std::path::PathBuf::from("/");
        }

        let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        let mut result = Vec::new();
        for part in parts {
            match part {
                "." => continue,
                ".." => {

                    if !result.is_empty() {
                        result.pop();
                    }
                }
                _ => {

                    if part.contains('\\') || part.contains(':') {
                        continue;
                    }
                    result.push(part);
                }
            }
        }
        if result.is_empty() {
            std::path::PathBuf::from("/")
        } else {
            std::path::PathBuf::from(format!("/{}", result.join("/")))
        }
    }
}
impl Default for SftpSessionState {
    fn default() -> Self {
        Self::new(Arc::from(""))
    }
}

#[cfg(test)]
mod tests {
    use super::SftpSessionState;
    use std::sync::Arc;

    #[test]
    fn get_full_path_returns_none_when_not_authenticated() {
        let state = SftpSessionState::new(Arc::from("cfg.toml"));
        assert!(state.get_full_path("/a/b").is_none());
    }

    #[test]
    fn get_full_path_normalizes_parent_segments() {
        let mut state = SftpSessionState::new(Arc::from("cfg.toml"));
        state.authenticated = true;

        let full_opt = state.get_full_path("/foo/../bar/./baz");
        assert!(full_opt.is_some(), "expected normalized path");
        let full = if let Some(v) = full_opt {
            v
        } else {
            return;
        };
        assert_eq!(full.to_string_lossy(), "/bar/baz");
    }

    #[tokio::test]
    async fn get_full_path_blocks_windows_style_segments() {
        let mut state = SftpSessionState::new(Arc::from("cfg.toml"));
        state.authenticated = true;

        let full_opt = state.get_full_path("/safe/c:tmp/ok\\bad/name");
        assert!(full_opt.is_some(), "expected normalized path");
        let full = if let Some(v) = full_opt {
            v
        } else {
            return;
        };
        assert_eq!(full.to_string_lossy(), "/safe/name");
    }

    #[test]
    fn sftp_session_state_default() {
        let state = SftpSessionState::default();
        assert!(!state.is_authenticated());
        assert!(state.get_user().is_none());
        assert!(state.get_engine().is_none());
    }

    #[test]
    fn sftp_session_state_new() {
        let state = SftpSessionState::new(Arc::from("/path/to/config.toml"));
        assert!(!state.is_authenticated());
        assert_eq!(state.config_path.as_ref(), "/path/to/config.toml");
    }

    #[test]
    fn normalize_path_empty() {
        let state = SftpSessionState::new(Arc::from("cfg.toml"));
        let normalized = state.normalize_path("");
        assert_eq!(normalized.to_string_lossy(), "/");
    }

    #[test]
    fn normalize_path_root() {
        let state = SftpSessionState::new(Arc::from("cfg.toml"));
        let normalized = state.normalize_path("/");
        assert_eq!(normalized.to_string_lossy(), "/");
    }

    #[test]
    fn normalize_path_simple() {
        let state = SftpSessionState::new(Arc::from("cfg.toml"));
        let normalized = state.normalize_path("/home/user/file.txt");
        assert_eq!(normalized.to_string_lossy(), "/home/user/file.txt");
    }

    #[test]
    fn normalize_path_traversal_beyond_root() {
        let state = SftpSessionState::new(Arc::from("cfg.toml"));

        let normalized = state.normalize_path("/../../../etc/passwd");
        assert_eq!(normalized.to_string_lossy(), "/etc/passwd");
    }

    #[test]
    fn normalize_path_multiple_slashes() {
        let state = SftpSessionState::new(Arc::from("cfg.toml"));
        let normalized = state.normalize_path("//home///user//file.txt");
        assert_eq!(normalized.to_string_lossy(), "/home/user/file.txt");
    }

    #[test]
    fn normalize_path_current_dir() {
        let state = SftpSessionState::new(Arc::from("cfg.toml"));
        let normalized = state.normalize_path("/home/./user/./file.txt");
        assert_eq!(normalized.to_string_lossy(), "/home/user/file.txt");
    }

    #[test]
    fn normalize_path_complex() {
        let state = SftpSessionState::new(Arc::from("cfg.toml"));
        let normalized = state.normalize_path("/a/b/../c/./d/e/../../f");


        assert_eq!(normalized.to_string_lossy(), "/a/c/f");
    }

    #[tokio::test]
    async fn normalize_path_backslash_filtered() {

        let state = SftpSessionState::new(Arc::from("cfg.toml"));
        let normalized = state.normalize_path("/home/user\\name/file");
        assert_eq!(normalized.to_string_lossy(), "/home/file");
    }

    #[tokio::test]
    async fn normalize_path_colon_filtered() {
        let state = SftpSessionState::new(Arc::from("cfg.toml"));

        let normalized = state.normalize_path("/home/user:c:/file");

        assert_eq!(normalized.to_string_lossy(), "/home/file");
    }

    #[test]
    fn sftp_session_state_clone() {
        let state = SftpSessionState::new(Arc::from("cfg.toml"));
        let SftpSessionState {
            auth_result,
            authenticated,
            config_path,
        } = state;
        assert!(auth_result.is_none());
        assert_eq!(config_path.as_ref(), "cfg.toml");
        assert!(!authenticated);
    }
}
