use crate::check_user_by_password::CheckUserByPasswordService;
use crate::models::client_passwords::{
    ActiveModel as ClientPasswordActiveModel, Column as ClientPasswordColumn,
    Entity as ClientPasswordEntity, Model as ClientPasswordModel,
};
use crate::models::users::Model as UserModel;
use crate::services::totp::TotpService;
use rand::RngCore;
use sea_orm::prelude::DateTimeWithTimeZone;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, PaginatorTrait,
    QueryFilter, QueryOrder, Set,
};
use uuid::Uuid;

const MAX_CLIENT_PASSWORDS_PER_USER: u64 = 50;
const MAX_NAME_CHARS: usize = 64;
const PASSWORD_GROUPS: usize = 5;
const GROUP_CHARS: usize = 5;
const PASSWORD_CHARS: usize = PASSWORD_GROUPS * GROUP_CHARS;
const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
const LAST_USED_UPDATE_INTERVAL_SECONDS: i64 = 3600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientPasswordError {
    InvalidName,
    NotFound,
    LimitReached,
    InvalidPassword,
    Internal(String),
}
impl std::fmt::Display for ClientPasswordError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClientPasswordError::InvalidName => write!(f, "Invalid client password name"),
            ClientPasswordError::NotFound => write!(f, "Client password not found"),
            ClientPasswordError::LimitReached => write!(f, "Client password limit reached"),
            ClientPasswordError::InvalidPassword => write!(f, "Invalid password"),
            ClientPasswordError::Internal(message) => write!(f, "{}", message),
        }
    }
}
impl std::error::Error for ClientPasswordError {}

pub struct CreatedClientPassword {
    pub id: String,
    pub name: String,
    pub password: String,
    pub created_at: DateTimeWithTimeZone,
}

fn validate_name(name: &str) -> Result<String, ClientPasswordError> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > MAX_NAME_CHARS
        || name.chars().any(|ch| ch.is_control())
    {
        return Err(ClientPasswordError::InvalidName);
    }
    Ok(name.to_string())
}

fn generate_client_password() -> String {
    let mut bytes = [0u8; PASSWORD_CHARS];
    rand::thread_rng().fill_bytes(&mut bytes);
    let mut out = String::with_capacity(PASSWORD_CHARS + PASSWORD_GROUPS - 1);
    for (index, byte) in bytes.iter().enumerate() {
        if index > 0 && index % GROUP_CHARS == 0 {
            out.push('-');
        }
        out.push(ALPHABET[usize::from(byte % 32)] as char);
    }
    out
}

fn normalize_client_password(password: &str) -> Option<String> {
    let normalized: String = password
        .trim()
        .chars()
        .filter(|ch| *ch != '-' && !ch.is_whitespace())
        .map(|ch| ch.to_ascii_lowercase())
        .collect();
    if normalized.len() != PASSWORD_CHARS
        || !normalized.bytes().all(|byte| ALPHABET.contains(&byte))
    {
        return None;
    }
    Some(normalized)
}

fn client_password_hash(normalized: &str) -> String {
    let mut input = Vec::with_capacity(28 + normalized.len());
    input.extend_from_slice(b"fileuni/client-password/v1\0");
    input.extend_from_slice(normalized.as_bytes());
    let digest = yh_rust_crypto::crypto::sha256(&input);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{:02x}", byte));
    }
    out
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..left.len() {
        diff |= left[i] ^ right[i];
    }
    diff == 0
}

pub struct ClientPasswordService;
impl ClientPasswordService {
    pub async fn create(
        db: &DatabaseConnection,
        user: &UserModel,
        name: &str,
        account_password: &str,
    ) -> Result<CreatedClientPassword, ClientPasswordError> {
        let name = validate_name(name)?;
        let verification = crate::password_policy::verify_frontend_password_digest(
            account_password,
            user.password_type,
            &user.password_hash,
        )
        .await
        .map_err(ClientPasswordError::Internal)?;
        if !verification.valid {
            return Err(ClientPasswordError::InvalidPassword);
        }
        Self::insert_new(db, user.id, &name).await
    }

    async fn insert_new(
        db: &DatabaseConnection,
        user_id: i64,
        name: &str,
    ) -> Result<CreatedClientPassword, ClientPasswordError> {
        let name = validate_name(name)?;
        let count = ClientPasswordEntity::find()
            .filter(ClientPasswordColumn::UserId.eq(user_id))
            .count(db)
            .await
            .map_err(|error| ClientPasswordError::Internal(error.to_string()))?;
        if count >= MAX_CLIENT_PASSWORDS_PER_USER {
            return Err(ClientPasswordError::LimitReached);
        }
        let password = generate_client_password();
        let normalized = normalize_client_password(&password).ok_or_else(|| {
            ClientPasswordError::Internal("Client password generation failed".to_string())
        })?;
        let created_at: DateTimeWithTimeZone = chrono::Utc::now().into();
        let active = ClientPasswordActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            user_id: Set(user_id),
            name: Set(name),
            password_hash: Set(client_password_hash(&normalized)),
            created_at: Set(created_at),
            last_used_at: Set(None),
        };
        let inserted = active
            .insert(db)
            .await
            .map_err(|error| ClientPasswordError::Internal(error.to_string()))?;
        Ok(CreatedClientPassword {
            id: inserted.id,
            name: inserted.name,
            password,
            created_at: inserted.created_at,
        })
    }

    pub async fn list(
        db: &DatabaseConnection,
        user_id: i64,
    ) -> Result<Vec<ClientPasswordModel>, ClientPasswordError> {
        ClientPasswordEntity::find()
            .filter(ClientPasswordColumn::UserId.eq(user_id))
            .order_by_asc(ClientPasswordColumn::CreatedAt)
            .all(db)
            .await
            .map_err(|error| ClientPasswordError::Internal(error.to_string()))
    }

    pub async fn revoke(
        db: &DatabaseConnection,
        user_id: i64,
        id: &str,
    ) -> Result<(), ClientPasswordError> {
        let result = ClientPasswordEntity::delete_many()
            .filter(ClientPasswordColumn::Id.eq(id))
            .filter(ClientPasswordColumn::UserId.eq(user_id))
            .exec(db)
            .await
            .map_err(|error| ClientPasswordError::Internal(error.to_string()))?;
        if result.rows_affected == 0 {
            return Err(ClientPasswordError::NotFound);
        }
        Ok(())
    }

    async fn find_matching(
        db: &DatabaseConnection,
        user_id: i64,
        password: &str,
    ) -> Result<Option<ClientPasswordModel>, ClientPasswordError> {
        let Some(normalized) = normalize_client_password(password) else {
            return Ok(None);
        };
        let target = client_password_hash(&normalized);
        let rows = Self::list(db, user_id).await?;
        let mut matched = None;
        for row in rows {
            if constant_time_eq(row.password_hash.as_bytes(), target.as_bytes()) {
                matched = Some(row);
            }
        }
        Ok(matched)
    }

    async fn touch_last_used(db: &DatabaseConnection, row: ClientPasswordModel) {
        let now = chrono::Utc::now().timestamp();
        let stale = match row.last_used_at {
            Some(last_used_at) => {
                now - last_used_at.timestamp() >= LAST_USED_UPDATE_INTERVAL_SECONDS
            }
            None => true,
        };
        if !stale {
            return;
        }
        let row_id = row.id.clone();
        let mut active: ClientPasswordActiveModel = row.into();
        active.last_used_at = Set(Some(chrono::Utc::now().into()));
        if let Err(error) = active.update(db).await {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "Client password last used update failed for {}: {}",
                    row_id, error
                ),
            );
        }
    }

    pub async fn authenticate_protocol_user(
        db: &DatabaseConnection,
        identifier: &str,
        password: &str,
    ) -> Result<Option<UserModel>, DbErr> {
        let user = CheckUserByPasswordService::find_user_by_identifier(db, identifier).await?;
        let Some(user) = user else {
            return Ok(None);
        };
        if user.role_id == -1 {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "User {} has role_id -1, protocol authentication denied",
                    user.username
                ),
            );
            return Ok(None);
        }
        let matched = Self::find_matching(db, user.id, password)
            .await
            .map_err(|error| DbErr::Custom(error.to_string()))?;
        if let Some(row) = matched {
            Self::touch_last_used(db, row).await;
            return Ok(Some(user));
        }
        let totp_enabled = TotpService::is_enabled(db, user.id)
            .await
            .map_err(|error| DbErr::Custom(error.to_string()))?;
        if totp_enabled {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "Protocol authentication rejected for user {} with authenticator enabled",
                    user.username
                ),
            );
            return Ok(None);
        }
        CheckUserByPasswordService::verify_account_password_protocol(db, &user, password).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::account_totp;
    use crate::models::users;
    use crate::services::database::DatabaseService;
    use sea_orm::{Database, DatabaseConnection};

    static TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    async fn setup_db() -> Result<DatabaseConnection, Box<dyn std::error::Error>> {
        let db = Database::connect("sqlite::memory:").await?;
        DatabaseService::create_users_table(&db).await?;
        Ok(db)
    }

    async fn insert_user(
        db: &DatabaseConnection,
        id: i64,
        username: &str,
    ) -> Result<UserModel, Box<dyn std::error::Error>> {
        let now = chrono::Utc::now();
        let user = users::ActiveModel {
            id: Set(id),
            username: Set(username.to_string()),
            email: Set(None),
            password_hash: Set("unused".to_string()),
            password_type: Set(2),
            full_name: Set(username.to_string()),
            nickname: Set(None),
            bio: Set(None),
            phone: Set(None),
            other_phones: Set(None),
            email_verified: Set(false),
            email_verified_at: Set(None),
            phone_verified: Set(false),
            phone_verified_at: Set(None),
            security_question: Set(None),
            security_answer: Set(None),
            security_answer_type: Set(None),
            role_id: Set(1),
            status: Set("active".to_string()),
            created_at: Set(now.into()),
            updated_at: Set(now.into()),
            last_login_at: Set(None),
            deleted_at: Set(None),
        };
        Ok(user.insert(db).await?)
    }

    async fn insert_totp(
        db: &DatabaseConnection,
        user_id: i64,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let now: DateTimeWithTimeZone = chrono::Utc::now().into();
        let row = account_totp::ActiveModel {
            user_id: Set(user_id),
            secret_enc: Set("unused".to_string()),
            backup_hashes: Set(String::new()),
            last_step: Set(0),
            created_at: Set(now),
            updated_at: Set(now),
        };
        row.insert(db).await?;
        Ok(())
    }

    #[test]
    fn generated_password_format_and_hash() -> Result<(), Box<dyn std::error::Error>> {
        let password = generate_client_password();
        let groups: Vec<&str> = password.split('-').collect();
        assert_eq!(groups.len(), PASSWORD_GROUPS);
        for group in &groups {
            assert_eq!(group.len(), GROUP_CHARS);
            assert!(group.bytes().all(|byte| ALPHABET.contains(&byte)));
        }
        let normalized =
            normalize_client_password(&password).ok_or("generated password did not normalize")?;
        let spaced = password.replace('-', " ").to_uppercase();
        assert_eq!(normalize_client_password(&spaced), Some(normalized.clone()));
        assert_eq!(client_password_hash(&normalized).len(), 64);
        assert_ne!(client_password_hash(&normalized), normalized);
        assert_eq!(normalize_client_password("short"), None);
        assert_eq!(
            normalize_client_password("abcde-fghij-klmno-pqrst-uvwx1"),
            None
        );
        Ok(())
    }

    #[test]
    fn name_validation() {
        assert_eq!(
            validate_name("  WebDAV phone  "),
            Ok("WebDAV phone".to_string())
        );
        assert_eq!(validate_name("   "), Err(ClientPasswordError::InvalidName));
        assert_eq!(
            validate_name(&"a".repeat(MAX_NAME_CHARS + 1)),
            Err(ClientPasswordError::InvalidName)
        );
        assert_eq!(
            validate_name("bad\nname"),
            Err(ClientPasswordError::InvalidName)
        );
    }

    #[tokio::test]
    async fn create_list_and_revoke() -> Result<(), Box<dyn std::error::Error>> {
        let _guard = TEST_LOCK.lock().await;
        let db = setup_db().await?;
        insert_user(&db, 1, "alice").await?;
        insert_user(&db, 2, "bob").await?;
        let first = ClientPasswordService::insert_new(&db, 1, "phone").await?;
        let second = ClientPasswordService::insert_new(&db, 1, "laptop").await?;
        assert_ne!(first.password, second.password);
        let items = ClientPasswordService::list(&db, 1).await?;
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "phone");
        assert_eq!(items[1].name, "laptop");
        for item in &items {
            assert_eq!(item.password_hash.len(), 64);
            assert_ne!(item.password_hash, first.password);
            assert_ne!(item.password_hash, second.password);
            assert!(item.last_used_at.is_none());
        }
        assert_eq!(
            ClientPasswordService::revoke(&db, 2, &first.id).await,
            Err(ClientPasswordError::NotFound)
        );
        ClientPasswordService::revoke(&db, 1, &first.id).await?;
        let items = ClientPasswordService::list(&db, 1).await?;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, second.id);
        assert_eq!(
            ClientPasswordService::revoke(&db, 1, &first.id).await,
            Err(ClientPasswordError::NotFound)
        );
        Ok(())
    }

    #[tokio::test]
    async fn limit_is_enforced() -> Result<(), Box<dyn std::error::Error>> {
        let _guard = TEST_LOCK.lock().await;
        let db = setup_db().await?;
        insert_user(&db, 1, "alice").await?;
        let now: DateTimeWithTimeZone = chrono::Utc::now().into();
        for index in 0..MAX_CLIENT_PASSWORDS_PER_USER {
            let row = ClientPasswordActiveModel {
                id: Set(format!("id-{}", index)),
                user_id: Set(1),
                name: Set(format!("client-{}", index)),
                password_hash: Set(format!("{:064}", index)),
                created_at: Set(now),
                last_used_at: Set(None),
            };
            row.insert(&db).await?;
        }
        assert_eq!(
            ClientPasswordService::insert_new(&db, 1, "one more")
                .await
                .err(),
            Some(ClientPasswordError::LimitReached)
        );
        Ok(())
    }

    #[tokio::test]
    async fn protocol_auth_with_totp_enabled() -> Result<(), Box<dyn std::error::Error>> {
        let _guard = TEST_LOCK.lock().await;
        let db = setup_db().await?;
        insert_user(&db, 1, "alice").await?;
        insert_totp(&db, 1).await?;
        let created = ClientPasswordService::insert_new(&db, 1, "webdav").await?;
        let other = ClientPasswordService::insert_new(&db, 1, "ftp").await?;
        let account_attempt =
            ClientPasswordService::authenticate_protocol_user(&db, "alice", "account-password")
                .await?;
        assert!(account_attempt.is_none());
        let wrong_attempt = ClientPasswordService::authenticate_protocol_user(
            &db,
            "alice",
            "abcde-fghij-klmno-pqrst-uvwxy",
        )
        .await?;
        assert!(wrong_attempt.is_none());
        let spaced = created.password.replace('-', " ").to_uppercase();
        let client_attempt =
            ClientPasswordService::authenticate_protocol_user(&db, "alice", &spaced).await?;
        assert_eq!(client_attempt.map(|user| user.id), Some(1));
        let items = ClientPasswordService::list(&db, 1).await?;
        let used = items
            .iter()
            .find(|item| item.id == created.id)
            .ok_or("created client password missing")?;
        assert!(used.last_used_at.is_some());
        ClientPasswordService::revoke(&db, 1, &created.id).await?;
        let revoked_attempt =
            ClientPasswordService::authenticate_protocol_user(&db, "alice", &created.password)
                .await?;
        assert!(revoked_attempt.is_none());
        let other_attempt =
            ClientPasswordService::authenticate_protocol_user(&db, "alice", &other.password)
                .await?;
        assert_eq!(other_attempt.map(|user| user.id), Some(1));
        Ok(())
    }

    #[tokio::test]
    async fn protocol_auth_client_password_without_totp() -> Result<(), Box<dyn std::error::Error>>
    {
        let _guard = TEST_LOCK.lock().await;
        let db = setup_db().await?;
        insert_user(&db, 1, "alice").await?;
        let created = ClientPasswordService::insert_new(&db, 1, "sftp").await?;
        let attempt =
            ClientPasswordService::authenticate_protocol_user(&db, "alice", &created.password)
                .await?;
        assert_eq!(attempt.map(|user| user.id), Some(1));
        let unknown =
            ClientPasswordService::authenticate_protocol_user(&db, "nobody", &created.password)
                .await?;
        assert!(unknown.is_none());
        Ok(())
    }
}
