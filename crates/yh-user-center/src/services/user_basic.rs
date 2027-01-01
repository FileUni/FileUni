use crate::models::*;
use crate::password_policy;
use crate::registration::RegistrationMethod;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, DatabaseConnection, EntityTrait, QueryFilter, Set, TransactionTrait,
};
use yh_console_log::yhlog;
use yh_database::DbResult;
pub struct UserBasicService;
impl UserBasicService {

    async fn prepare_security_answer(
        security_answer: Option<String>,
    ) -> Result<(Option<String>, Option<i16>), sea_orm::DbErr> {
        let Some(answer) = security_answer.map(|value| value.trim().to_string()) else {
            return Ok((None, None));
        };
        if answer.is_empty() {
            return Ok((None, None));
        }
        let answer_record = password_policy::hash_security_answer(&answer)
            .await
            .map_err(|e| {
                sea_orm::DbErr::Custom(format!("Security answer encryption failed: {}", e))
            })?;
        Ok((
            Some(answer_record.password_hash),
            Some(answer_record.password_type.storage_value()),
        ))
    }

    fn normalize_registration_username(username: &str) -> Result<String, sea_orm::DbErr> {
        let normalized = username.trim();
        if normalized.len() < 3 || normalized.len() > 20 {
            return Err(sea_orm::DbErr::Custom(
                "Username must be between 3 and 20 characters".to_string(),
            ));
        }
        Ok(normalized.to_string())
    }

    fn truncate_username_base(base: &str, reserved_suffix_len: usize) -> String {
        let max_len = 20usize.saturating_sub(reserved_suffix_len).max(3);
        let mut candidate = base.chars().take(max_len).collect::<String>();
        if candidate.len() < 3 {
            candidate.push_str("user");
            candidate = candidate.chars().take(max_len.max(3)).collect();
        }
        candidate
    }

    async fn resolve_unique_contact_username(
        db: &DatabaseConnection,
        base: &str,
    ) -> DbResult<String> {
        let sanitized = if base.trim().is_empty() {
            "user".to_string()
        } else {
            base.trim().to_string()
        };
        for suffix in
            std::iter::once(String::new()).chain((1..10_000).map(|value| value.to_string()))
        {
            let prefix = Self::truncate_username_base(&sanitized, suffix.len());
            let candidate = format!("{}{}", prefix, suffix);
            if !Self::check_username_exists(db, &candidate).await? {
                return Ok(candidate);
            }
        }
        Err(sea_orm::DbErr::Custom(
            "Failed to derive a unique username for registration".to_string(),
        ))
    }

    pub async fn create_user(
        db: &DatabaseConnection,
        request: CreateUserRequest,
        role_id: Option<i16>,
    ) -> DbResult<Model> {
        Self::create_user_with_verified_contacts(db, request, role_id, false, false).await
    }

    pub async fn create_user_with_verified_contacts(
        db: &DatabaseConnection,
        request: CreateUserRequest,
        role_id: Option<i16>,
        email_verified: bool,
        phone_verified: bool,
    ) -> DbResult<Model> {
        yhlog("info", &format!("Creating new user: {}", request.username));
        if Entity::find()
            .filter(Expr::col(Column::Username).eq(&request.username))
            .filter(Expr::col(Column::DeletedAt).is_null())
            .one(db)
            .await?
            .is_some()
        {
            return Err(sea_orm::DbErr::Custom(
                "Username already exists".to_string(),
            ));
        }

        let normalized_email = request.email.as_deref().and_then(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(crate::utils::normalize_email(trimmed))
            }
        });
        let normalized_phone = match request.phone.as_deref() {
            None => None,
            Some(raw) => {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(
                        crate::utils::normalize_phone_strict(trimmed)
                            .map_err(sea_orm::DbErr::Custom)?,
                    )
                }
            }
        };

        if let Some(email) = normalized_email.as_ref()
            && Entity::find()
                .filter(Expr::col(Column::Email).eq(email))
                .filter(Expr::col(Column::DeletedAt).is_null())
                .one(db)
                .await?
                .is_some()
        {
            return Err(sea_orm::DbErr::Custom(
                "Email is already used by another user".to_string(),
            ));
        }
        if let Some(phone) = normalized_phone.as_ref()
            && Entity::find()
                .filter(Expr::col(Column::Phone).eq(phone))
                .filter(Expr::col(Column::DeletedAt).is_null())
                .one(db)
                .await?
                .is_some()
        {
            return Err(sea_orm::DbErr::Custom(
                "Phone number is already used by another user".to_string(),
            ));
        }

        let password_record = password_policy::hash_frontend_password_digest(&request.password)
            .await
            .map_err(|e| sea_orm::DbErr::Custom(format!("Password encryption failed: {}", e)))?;

        let config_default_role_id = {
            let config_manager = yh_config_infra::config_require_manager!(
                crate::config::get_user_center_config_manager(),
                "user_center"
            );
            let config_arc = config_manager.get_config_arc();
            let config_read = config_arc.read().await;
            config_read.user_center.get_default_role_id()
        };
        let final_role_id = match role_id {
            Some(v) => v,
            None => config_default_role_id,
        };

        let other_phones_json = if let Some(phones) = request.other_phones {
            let normalized_other_phones = crate::utils::normalize_phone_list_strict(&phones)
                .map_err(sea_orm::DbErr::Custom)?;
            match serde_json::to_string(&normalized_other_phones) {
                Ok(json) => Some(json),
                Err(_) => {
                    return Err(sea_orm::DbErr::Custom(
                        "Failed to serialize phone list".to_string(),
                    ));
                }
            }
        } else {
            None
        };
        use crate::utils::sanitize_html;
        let sanitized_full_name = sanitize_html(&request.full_name);
        let sanitized_nickname = request.nickname.map(|s| sanitize_html(&s));
        let sanitized_bio = request.bio.map(|s| sanitize_html(&s));
        let (security_answer_hash, security_answer_type) =
            Self::prepare_security_answer(request.security_answer).await?;
        let username = request.username;
        let security_question = request.security_question;
        let password_hash = password_record.password_hash;
        let password_type = password_record.password_type.storage_value();

        let result = db
            .transaction::<_, Model, sea_orm::DbErr>(move |txn| {
                let username = username.clone();
                let normalized_email = normalized_email.clone();
                let normalized_phone = normalized_phone.clone();
                let other_phones_json = other_phones_json.clone();
                let sanitized_full_name = sanitized_full_name.clone();
                let sanitized_nickname = sanitized_nickname.clone();
                let sanitized_bio = sanitized_bio.clone();
                let security_question = security_question.clone();
                let password_hash = password_hash.clone();
                let security_answer_hash = security_answer_hash.clone();
                Box::pin(async move {
                    let user_id =
                        crate::services::UserIdService::allocate_next_user_id(txn).await?;
                    let now: sea_orm::prelude::DateTimeWithTimeZone = chrono::Utc::now().into();
                    let user = ActiveModel {
                        id: Set(user_id),
                        username: Set(username),
                        email: Set(normalized_email),
                        password_hash: Set(password_hash),
                        password_type: Set(password_type),
                        full_name: Set(sanitized_full_name),
                        nickname: Set(sanitized_nickname),
                        bio: Set(sanitized_bio),
                        phone: Set(normalized_phone),
                        other_phones: Set(other_phones_json),
                        email_verified: Set(email_verified),
                        email_verified_at: Set(email_verified.then_some(now)),
                        phone_verified: Set(phone_verified),
                        phone_verified_at: Set(phone_verified.then_some(now)),
                        security_question: Set(security_question),
                        security_answer: Set(security_answer_hash),
                        security_answer_type: Set(security_answer_type),
                        role_id: Set(final_role_id),
                        status: Set(UserStatus::Active("active".to_string()).to_string()),
                        created_at: Set(now),
                        updated_at: Set(now),
                        last_login_at: Set(None),
                        deleted_at: Set(None),
                    };
                    user.insert(txn).await
                })
            })
            .await
            .map_err(|e| match e {
                sea_orm::TransactionError::Connection(err) => err,
                sea_orm::TransactionError::Transaction(err) => err,
            })?;
        yhlog(
            "info",
            &format!("User created successfully, ID: {}", result.id),
        );

        crate::services::BloomService::add_user_id(result.id).await;
        crate::services::BloomService::add_username(&result.username).await;
        if email_verified && let Some(email) = result.email.as_deref() {
            crate::services::BloomService::add_email(email).await;
        }
        if phone_verified && let Some(phone) = result.phone.as_deref() {
            crate::services::BloomService::add_phone(phone).await;
        }
        Ok(result)
    }
    pub async fn register_user(
        db: &DatabaseConnection,
        request: RegisterUserRequest,
    ) -> DbResult<Model> {
        let method = RegistrationMethod::from_register_request(
            request
                .method
                .as_deref()
                .filter(|value| !value.trim().is_empty()),
            request.username.as_deref(),
            request.email.as_deref(),
            request.phone.as_deref(),
        )
        .map_err(sea_orm::DbErr::Custom)?;
        if request.password.len() < 6 {
            return Err(sea_orm::DbErr::Custom(
                "Password must be at least 6 characters long".to_string(),
            ));
        }

        let config_role_id = {
            let config_manager = yh_config_infra::config_require_manager!(
                crate::config::get_user_center_config_manager(),
                "user_center"
            );
            let config_arc = config_manager.get_config_arc();
            let config_read = config_arc.read().await;
            config_read.user_center.get_default_role_id()
        };

        if config_role_id <= 0 {
            return Err(sea_orm::DbErr::Custom(format!(
                "Invalid default_role_id in config: {}. It must be greater than 0 for user registration",
                config_role_id
            )));
        }
        let default_role_id = config_role_id;
        yhlog(
            "info",
            &format!(
                "New user registration assigned role_id: {}",
                default_role_id
            ),
        );
        let password = request.password;
        let (username, email, phone, email_verified, phone_verified) = match method {
            RegistrationMethod::Username => {
                let username = Self::normalize_registration_username(
                    request.username.as_deref().ok_or_else(|| {
                        sea_orm::DbErr::Custom(
                            "Username is required for username registration".to_string(),
                        )
                    })?,
                )?;
                yhlog(
                    "info",
                    &format!("Registering user with username: {}", username),
                );
                (username, None, None, false, false)
            }
            RegistrationMethod::Email => {
                let email = request.email.as_deref().ok_or_else(|| {
                    sea_orm::DbErr::Custom("Email is required for email registration".to_string())
                })?;
                let normalized_email = crate::utils::normalize_email(email);
                let username = Self::resolve_unique_contact_username(
                    db,
                    &crate::utils::derive_username_candidate_from_email(&normalized_email),
                )
                .await?;
                yhlog(
                    "info",
                    &format!("Registering user with verified email: {}", normalized_email),
                );
                (username, Some(normalized_email), None, true, false)
            }
            RegistrationMethod::Phone => {
                let phone = request.phone.as_deref().ok_or_else(|| {
                    sea_orm::DbErr::Custom(
                        "Phone number is required for phone registration".to_string(),
                    )
                })?;
                let normalized_phone =
                    crate::utils::normalize_phone_strict(phone).map_err(sea_orm::DbErr::Custom)?;
                let username = Self::resolve_unique_contact_username(
                    db,
                    &crate::utils::derive_username_candidate_from_phone(&normalized_phone)
                        .map_err(sea_orm::DbErr::Custom)?,
                )
                .await?;
                yhlog(
                    "info",
                    &format!("Registering user with verified phone: {}", normalized_phone),
                );
                (username, None, Some(normalized_phone), false, true)
            }
        };
        let create_request = CreateUserRequest {
            full_name: username.to_owned(),
            username: username.to_owned(),
            email,
            password,
            nickname: None,
            bio: None,
            phone,
            other_phones: None,
            security_question: None,
            security_answer: None,
        };
        Self::create_user_with_verified_contacts(
            db,
            create_request,
            Some(default_role_id),
            email_verified,
            phone_verified,
        )
        .await
    }

    pub async fn get_user_by_id(db: &DatabaseConnection, id: i64) -> DbResult<Option<Model>> {
        yhlog("info", &format!("Fetching user by ID: {}", id));
        let user = Entity::find_by_id(id)
            .filter(Expr::col(Column::DeletedAt).is_null())
            .one(db)
            .await?;
        if user.is_some() {
            yhlog("info", "User fetch successful");
        } else {
            yhlog("warn", "User not found or has been soft-deleted");
        }
        Ok(user)
    }
    pub async fn get_user_by_username(
        db: &DatabaseConnection,
        username: &str,
    ) -> DbResult<Option<Model>> {
        yhlog("info", &format!("Fetching user by username: {}", username));
        let user = Entity::find()
            .filter(Expr::col(Column::Username).eq(username))
            .filter(Expr::col(Column::DeletedAt).is_null())
            .one(db)
            .await?;
        Ok(user)
    }


    pub async fn get_user_by_id_or_username(
        db: &DatabaseConnection,
        identifier: &str,
    ) -> DbResult<Option<Model>> {
        yhlog(
            "info",
            &format!("Fetching user by ID or username: {}", identifier),
        );
        if let Ok(user_id) = crate::utils::parse_user_id(identifier) {
            return Self::get_user_by_id(db, user_id).await;
        }
        Self::get_user_by_username(db, identifier).await
    }
    pub async fn get_user_by_email(
        db: &DatabaseConnection,
        email: &str,
    ) -> DbResult<Option<Model>> {
        yhlog("info", &format!("Query user by email: {}", email));
        let user = Entity::find()
            .filter(Expr::col(Column::Email).eq(email))
            .filter(Expr::col(Column::DeletedAt).is_null())
            .one(db)
            .await?;
        Ok(user)
    }
    pub async fn get_user_by_phone(
        db: &DatabaseConnection,
        phone: &str,
    ) -> DbResult<Option<Model>> {
        yhlog("info", &format!("Query user by phone: {}", phone));
        let user = Entity::find()
            .filter(Expr::col(Column::Phone).eq(phone))
            .filter(Expr::col(Column::DeletedAt).is_null())
            .one(db)
            .await?;
        Ok(user)
    }

    pub async fn get_users_by_identifiers(
        db: &DatabaseConnection,
        identifiers: Vec<&str>,
    ) -> DbResult<Vec<Option<Model>>> {
        yhlog(
            "info",
            &format!(
                "Batch query users by identifiers: {} items",
                identifiers.len()
            ),
        );
        if identifiers.is_empty() {
            return Ok(Vec::new());
        }

        let mut condition = sea_orm::Condition::any();
        for identifier in &identifiers {
            condition = condition
                .add(Expr::col(Column::Username).eq(*identifier))
                .add(Expr::col(Column::Email).eq(*identifier))
                .add(Expr::col(Column::Phone).eq(*identifier))
                .add(Expr::col(Column::Id).eq(*identifier));
        }
        let users = Entity::find()
            .filter(Expr::col(Column::DeletedAt).is_null())
            .filter(condition)
            .all(db)
            .await?;

        let mut results = Vec::with_capacity(identifiers.len());
        for identifier in identifiers {
            let user = users
                .iter()
                .find(|u| {
                    u.username == identifier
                        || u.email.as_ref().is_some_and(|e| e == identifier)
                        || u.phone.as_ref().is_some_and(|p| p == identifier)
                        || u.id.to_string() == identifier
                })
                .cloned();
            results.push(user);
        }
        Ok(results)
    }

    pub async fn login(
        db: &DatabaseConnection,
        request: LoginRequest,
        client_id: Option<&str>,
        ip_address: Option<&str>,
        user_agent: Option<&str>,
    ) -> DbResult<Option<(Model, super::JwtTokens)>> {
        yhlog(
            "info",
            &format!(
                "User login attempt: {}",
                request.username_or_email_or_phone_or_uid
            ),
        );
        let user =
            crate::check_user_by_password::CheckUserByPasswordService::check_user_by_password(
                db,
                &request.username_or_email_or_phone_or_uid,
                &request.password,
            )
            .await?;
        let Some(user) = user else {
            yhlog("warn", "User not found or password incorrect");
            return Ok(None);
        };
        if user.status == "inactive" || user.status == "banned" {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "User account is {} for user: {}",
                    user.status, user.username
                ),
            );
            return Ok(None);
        }
        let totp_consumption = match super::totp::TotpService::verify_login(
            db,
            user.id,
            request.totp_code.as_deref(),
        )
        .await
        {
            Ok(consumption) => consumption,
            Err(super::totp::TotpError::Required) => {
                return Err(sea_orm::DbErr::Custom(
                    crate::consts::ERR_TOTP_REQUIRED.to_string(),
                ));
            }
            Err(super::totp::TotpError::Invalid) => {
                return Err(sea_orm::DbErr::Custom(
                    crate::consts::ERR_TOTP_INVALID.to_string(),
                ));
            }
            Err(super::totp::TotpError::TooManyAttempts) => {
                return Err(sea_orm::DbErr::Custom(
                    crate::consts::ERR_TOTP_TOO_MANY_ATTEMPTS.to_string(),
                ));
            }
            Err(error) => return Err(sea_orm::DbErr::Custom(error.to_string())),
        };
        let final_client_id = client_id.unwrap_or("web");
        let (tokens, _session_id) = match Self::generate_login_session(
            db,
            &user,
            final_client_id,
            ip_address,
            user_agent,
        )
        .await
        {
            Ok(result) => result,
            Err(error) => {
                if error
                    .to_string()
                    .contains(crate::consts::ERR_MAX_DEVICES_EXCEEDED)
                {
                    if let Some(consumption) = totp_consumption {
                        let _ = super::totp::TotpService::restore_consumption(db, consumption)
                            .await;
                    }
                }
                return Err(error);
            }
        };
        yhlog("info", "User login successful");
        Ok(Some((user, tokens)))
    }
    async fn generate_login_session(
        db: &DatabaseConnection,
        user: &Model,
        client_id: &str,
        ip_address: Option<&str>,
        user_agent: Option<&str>,
    ) -> DbResult<(super::JwtTokens, String)> {

        let (at_exp, rt_exp, max_devices) = {
            let config_manager = yh_config_infra::config_require_manager!(
                crate::config::get_user_center_config_manager(),
                "user_center"
            );
            let config_arc = config_manager.get_config_arc();
            let config_read = config_arc.read().await;
            (
                config_read.user_center.get_access_token_expires_in() as usize,
                config_read.user_center.get_refresh_token_expires_in() as usize,
                config_read.user_center.get_max_devices(),
            )
        };
        let session_id = uuid::Uuid::now_v7().to_string();
        let user_id_str = user.id.to_string();
        let tokens = super::jwt_utils::JwtUtils::get_two_token(
            db,
            user,
            client_id,
            &session_id,
            at_exp,
            rt_exp,
        )
        .await
        .map_err(|e| sea_orm::DbErr::Custom(format!("Token generation failed: {}", e)))?;
        let metadata = super::session::SessionMetadata {
            client_id,
            ip_address,
            user_agent,
        };
        if let Err(e) = super::session::SessionService::create_session(
            db,
            &user_id_str,
            &session_id,
            metadata,
            max_devices,
            rt_exp as u64,
        )
        .await
        {
            if e.to_string()
                .contains(crate::consts::ERR_MAX_DEVICES_EXCEEDED)
            {
                return Err(sea_orm::DbErr::Custom(format!(
                    "{}:{}",
                    crate::consts::ERR_MAX_DEVICES_EXCEEDED,
                    e
                )));
            }
            yhlog("warn", &format!("Failed to create session: {}", e));
        }
        Ok((tokens, session_id))
    }

    pub async fn check_username_exists(db: &DatabaseConnection, username: &str) -> DbResult<bool> {
        yhlog("info", &format!("check username exists: {}", username));

        if !crate::services::BloomService::check_username_maybe_exists(username).await {
            return Ok(false);
        }

        let user = Entity::find()
            .filter(Expr::col(Column::Username).eq(username))
            .filter(Expr::col(Column::DeletedAt).is_null())
            .one(db)
            .await?;
        Ok(user.is_some())
    }

    pub async fn check_email_exists(db: &DatabaseConnection, email: &str) -> DbResult<bool> {
        yhlog("info", &format!("check email exists: {}", email));

        if !crate::services::BloomService::check_email_maybe_exists(email).await {
            return Ok(false);
        }
        let normalized_email = crate::utils::normalize_email(email);

        let user = Entity::find()
            .filter(Expr::col(Column::Email).eq(normalized_email))
            .filter(Expr::col(Column::EmailVerified).eq(true))
            .filter(Expr::col(Column::DeletedAt).is_null())
            .one(db)
            .await?;
        Ok(user.is_some())
    }

    pub async fn check_phone_exists(db: &DatabaseConnection, phone: &str) -> DbResult<bool> {
        yhlog("info", &format!("check phone exists: {}", phone));

        if !crate::services::BloomService::check_phone_maybe_exists(phone).await {
            return Ok(false);
        }
        let normalized_phone =
            crate::utils::normalize_phone_strict(phone).map_err(sea_orm::DbErr::Custom)?;

        let user = Entity::find()
            .filter(Expr::col(Column::Phone).eq(normalized_phone))
            .filter(Expr::col(Column::PhoneVerified).eq(true))
            .filter(Expr::col(Column::DeletedAt).is_null())
            .one(db)
            .await?;
        Ok(user.is_some())
    }
    pub async fn check_multiple_identifiers_exist(
        db: &DatabaseConnection,
        identifiers: Vec<&str>,
    ) -> DbResult<Vec<bool>> {
        yhlog(
            "info",
            &format!("Batch check identifiers exist: {} items", identifiers.len()),
        );
        let users = Self::get_users_by_identifiers(db, identifiers).await?;
        Ok(users.into_iter().map(|u| u.is_some()).collect())
    }

    pub async fn find_user_for_password_reset(
        db: &DatabaseConnection,
        username_or_email_or_phone_or_uid: &str,
    ) -> DbResult<Option<Model>> {
        let normalized_identifier =
            crate::services::BloomService::normalize_identifier(username_or_email_or_phone_or_uid);
        let identifier = normalized_identifier.trim();
        if identifier.is_empty() {
            return Ok(None);
        }

        if !crate::services::BloomService::check_identifier(identifier).await {
            return Ok(None);
        }

        let user = if identifier.contains('@') {
            let normalized_email = crate::utils::normalize_email(identifier);
            Entity::find()
                .filter(Expr::col(Column::Email).eq(normalized_email))
                .filter(Expr::col(Column::DeletedAt).is_null())
                .one(db)
                .await?
        } else {

            let normalized_phone = crate::utils::normalize_phone(identifier);

            let mut condition =
                sea_orm::Condition::any().add(Expr::col(Column::Username).eq(identifier));

            if !normalized_phone.is_empty() {
                condition = condition
                    .add(Expr::col(Column::Phone).eq(identifier))
                    .add(Expr::col(Column::Phone).eq(&normalized_phone));
            }
            if let Ok(user_id) = crate::utils::parse_user_id(identifier) {
                condition = condition.add(Expr::col(Column::Id).eq(user_id));
            }
            Entity::find()
                .filter(condition)
                .filter(Expr::col(Column::DeletedAt).is_null())
                .one(db)
                .await?
        };
        Ok(user)
    }
    pub fn is_admin(role_id: i16) -> bool {
        role_id == 0
    }

    pub fn is_super_admin(role_id: i16) -> bool {
        role_id == 0
    }
}
