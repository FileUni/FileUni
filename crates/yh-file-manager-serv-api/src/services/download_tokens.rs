use crate::FileManagerService;
use crate::file_download_token_service::generate_file_download_token;

impl FileManagerService {
    pub async fn issue_download_token_for_path(
        &self,
        user_id: &str,
        role_id: &str,
        file_path: &str,
        expire_minutes: u64,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let normalized_path = crate::utils::normalize_logical_path(file_path);
        let relative_path = normalized_path.trim_start_matches('/');
        let token_key = self
            .get_binary_download_token_key()
            .await
            .map_err(std::io::Error::other)?;
        let user_settings = self
            .get_user_file_settings_snapshot(user_id, role_id)
            .await
            .map_err(std::io::Error::other)?;
        generate_file_download_token(
            user_id,
            role_id,
            user_settings.pool_name.as_str(),
            relative_path,
            &token_key,
            expire_minutes,
        )
        .map_err(|err| std::io::Error::other(format!("Failed to generate token: {err}")).into())
    }
}
