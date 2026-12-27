use sea_orm::DatabaseConnection;
use std::net::IpAddr;
use std::sync::Arc;
use yh_user_center::check_user_by_password::CheckUserByPasswordService;
pub struct AuthenticatedUser {
    pub user_id: String,
    pub role_id: String,
}
#[derive(Clone)]
pub struct FtpAuthenticator {
    db: Arc<DatabaseConnection>,
    sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
}
impl FtpAuthenticator {
    pub fn new(
        db: Arc<DatabaseConnection>,
        sentinel: Arc<yh_safeaccess_guard::SafeAccessGuardService>,
    ) -> Self {
        Self { db, sentinel }
    }
    pub async fn authenticate(
        &self,
        client_ip: IpAddr,
        username: &str,
        password: &str,
    ) -> Option<AuthenticatedUser> {

        if username.eq_ignore_ascii_case("anonymous") || username.eq_ignore_ascii_case("ftp") {
            yh_console_log::yhlog(
                "warn",
                &format!("Anonymous FTP access denied for username: {}", username),
            );
            return None;
        }
        let client_ip_str = client_ip.to_string();
        let assessment = self
            .sentinel
            .pre_auth_check(&client_ip_str, username, "FTP")
            .await;
        if assessment.recommendation != yh_safeaccess_guard::AuthRecommendation::Allow {
            return None;
        }
        let res =
            CheckUserByPasswordService::check_user_by_password(&self.db, username, password).await;
        let is_success = matches!(&res, Ok(Some(_)));
        self.sentinel
            .report_auth_result(&client_ip_str, username, "FTP", is_success)
            .await;
        match res {
            Ok(Some(user_model)) => Some(AuthenticatedUser {
                user_id: user_model.id.to_string(),
                role_id: user_model.role_id.to_string(),
            }),
            _ => None,
        }
    }
}
