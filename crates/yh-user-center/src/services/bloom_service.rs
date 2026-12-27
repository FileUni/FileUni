use crate::models::users::Column as UserColumn;
use crate::models::users::Entity as UserEntity;
use sea_orm::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use yh_fast_kv_storage_hub::api::helpers::{bf_add, bf_mexists, bf_reserve};
pub const BF_KEY: &str = "yh:security:user_identifiers_bf";


const BF_CAPACITY: u32 = 1_000_000;
const BF_ERROR_RATE: f64 = 0.01;
static BLOOM_READY: AtomicBool = AtomicBool::new(false);
pub struct BloomService;

fn evaluate_bloom_match_result(ready: bool, query_result: Result<Vec<bool>, String>) -> bool {
    if !ready {
        return true;
    }
    match query_result {
        Ok(results) => results.into_iter().any(|matched| matched),
        Err(error) => {
            yh_console_log::yhlog(
                "error",
                &format!("BloomService: Check failed: {}, Defaulting to OPEN.", error),
            );
            true
        }
    }
}

impl BloomService {

    async fn check_keys(keys_to_check: Vec<String>) -> bool {
        if keys_to_check.is_empty() {
            return false;
        }
        evaluate_bloom_match_result(
            BLOOM_READY.load(Ordering::SeqCst),
            bf_mexists(BF_KEY, &keys_to_check)
                .await
                .map_err(|e| e.to_string()),
        )
    }

    pub fn normalize_identifier(identifier: &str) -> String {
        let trimmed = identifier.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        if trimmed.contains('@') {
            return crate::utils::normalize_email(trimmed);
        }
        let is_phone_char = |c: char| {
            c.is_ascii_digit() || c == '+' || c == ' ' || c == '-' || c == '(' || c == ')'
        };
        if trimmed.chars().all(is_phone_char)
            && trimmed.chars().filter(|c| c.is_ascii_digit()).count() >= 5
        {
            return crate::utils::normalize_phone(trimmed);
        }
        trimmed.to_string()
    }

    pub async fn check_username_maybe_exists(username: &str) -> bool {
        let normalized_username = username.trim();
        if normalized_username.is_empty() {
            return false;
        }
        Self::check_keys(vec![format!("u:{}", normalized_username)]).await
    }

    pub async fn check_email_maybe_exists(email: &str) -> bool {
        let normalized_email = crate::utils::normalize_email(email);
        if normalized_email.is_empty() {
            return false;
        }
        Self::check_keys(vec![format!("e:{}", normalized_email)]).await
    }

    pub async fn check_phone_maybe_exists(phone: &str) -> bool {
        let normalized_phone = crate::utils::normalize_phone(phone);
        if normalized_phone.is_empty() {
            return false;
        }
        Self::check_keys(vec![format!("p:{}", normalized_phone)]).await
    }

    pub async fn start_warmup_task(db: Arc<DatabaseConnection>) {
        Self::run_warmup(db, false).await;
    }

    pub async fn rebuild(db: Arc<DatabaseConnection>) {
        Self::run_warmup(db, true).await;
    }
    async fn run_warmup(db: Arc<DatabaseConnection>, clear_first: bool) {
        yh_console_log::yhlog(
            "info",
            &format!(
                "BloomService: Starting {} task...",
                if clear_first { "rebuild" } else { "warmup" }
            ),
        );
        if clear_first {

            let _ = yh_fast_kv_storage_hub::api::helpers::del(BF_KEY).await;
        }
        BLOOM_READY.store(false, Ordering::SeqCst);

        if let Err(e) = bf_reserve(BF_KEY, BF_ERROR_RATE, BF_CAPACITY).await {
            yh_console_log::yhlog(
                "error",
                &format!("BloomService: Failed to reserve BF: {}", e),
            );
        }

        let mut page = 0;
        let page_size = 1000;
        let mut total_added = 0;
        loop {


            let paginator = UserEntity::find().paginate(&*db, page_size);
            match paginator.fetch_page(page).await {
                Ok(users) => {
                    if users.is_empty() {
                        break;
                    }
                    for user in users {
                        let _ = Self::add_identifier_internal(&format!("id:{}", user.id)).await;

                        let _ =
                            Self::add_identifier_internal(&format!("u:{}", user.username)).await;

                        if user.email_verified
                            && let Some(email) = &user.email
                        {
                            let _ = Self::add_identifier_internal(&format!("e:{}", email)).await;
                        }

                        if user.phone_verified
                            && let Some(phone) = &user.phone
                        {
                            let _ = Self::add_identifier_internal(&format!("p:{}", phone)).await;
                        }
                        total_added += 1;
                    }
                    page += 1;
                }
                Err(e) => {
                    yh_console_log::yhlog("error", &format!("BloomService: DB Scan error: {}", e));
                    break;
                }
            }
            tokio::task::yield_now().await;
        }
        yh_console_log::yhlog(
            "info",
            &format!(
                "BloomService: Warmup finished. Processed {} user batches, total {} users added to BF.",
                page, total_added
            ),
        );
        BLOOM_READY.store(true, Ordering::SeqCst);
    }
    async fn add_identifier_internal(item: &str) -> bool {
        match bf_add(BF_KEY, item).await {
            Ok(b) => b,
            Err(e) => {
                yh_console_log::yhlog(
                    "error",
                    &format!("BloomService: Failed to add item {}: {}", item, e),
                );
                false
            }
        }
    }

    pub async fn add_user_identifiers(
        user_id: i64,
        username: &str,
        email: Option<&str>,
        phone: Option<&str>,
    ) {
        let _ = Self::add_identifier_internal(&format!("id:{}", user_id)).await;
        let normalized_username = username.trim();
        if !normalized_username.is_empty() {
            let _ = Self::add_identifier_internal(&format!("u:{}", normalized_username)).await;
        }
        if let Some(e) = email {
            let normalized_email = crate::utils::normalize_email(e);
            let _ = Self::add_identifier_internal(&format!("e:{}", normalized_email)).await;
        }
        if let Some(p) = phone {
            let normalized_phone = crate::utils::normalize_phone(p);
            let _ = Self::add_identifier_internal(&format!("p:{}", normalized_phone)).await;
        }
    }
    pub async fn add_user_id(user_id: i64) {
        let _ = Self::add_identifier_internal(&format!("id:{}", user_id)).await;
    }
    pub async fn add_email(email: &str) {
        let normalized_email = crate::utils::normalize_email(email);
        let _ = Self::add_identifier_internal(&format!("e:{}", normalized_email)).await;
    }
    pub async fn add_phone(phone: &str) {
        let normalized_phone = crate::utils::normalize_phone(phone);
        let _ = Self::add_identifier_internal(&format!("p:{}", normalized_phone)).await;
    }
    pub async fn add_username(username: &str) {
        let normalized_username = username.trim();
        if !normalized_username.is_empty() {
            let _ = Self::add_identifier_internal(&format!("u:{}", normalized_username)).await;
        }
    }


    pub async fn check_identifier(identifier: &str) -> bool {
        let normalized_identifier = Self::normalize_identifier(identifier);
        let identifier = normalized_identifier.trim();
        if identifier.is_empty() {
            return false;
        }
        let mut keys_to_check = Vec::new();
        let is_email = identifier.contains('@');
        let parsed_user_id = crate::utils::parse_user_id(identifier).ok();
        let is_phone_char = |c: char| c.is_ascii_digit() || c == '+';
        let is_phone = !is_email && identifier.chars().all(is_phone_char) && identifier.len() > 5;
        if is_email {
            keys_to_check.push(format!("e:{}", identifier));
        } else {
            keys_to_check.push(format!("u:{}", identifier));
            if is_phone {
                keys_to_check.push(format!("p:{}", identifier));
            }
            if let Some(user_id) = parsed_user_id {
                keys_to_check.push(format!("id:{}", user_id));
            }
        }

        Self::check_keys(keys_to_check).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn check_identifier_fails_open_before_bloom_is_ready() {
        BLOOM_READY.store(false, Ordering::SeqCst);

        let username_result = BloomService::check_identifier("admin").await;
        let email_result = BloomService::check_identifier("admin@example.com").await;
        let phone_result = BloomService::check_identifier("+1 555 123 4567").await;

        assert!(username_result);
        assert!(email_result);
        assert!(phone_result);
    }

    #[test]
    fn bloom_match_result_rejects_missing_identifier_after_ready() {
        let username_result = evaluate_bloom_match_result(true, Ok(vec![false]));
        let email_result = evaluate_bloom_match_result(true, Ok(vec![false, false]));
        let phone_result = evaluate_bloom_match_result(true, Ok(vec![false]));

        assert!(!username_result);
        assert!(!email_result);
        assert!(!phone_result);
    }
}
