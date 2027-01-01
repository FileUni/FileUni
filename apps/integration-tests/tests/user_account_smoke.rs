mod common;

use common::{TestServer, expect_error, frontend_password_digest};
use fileuni_lib::apply_settings_center;
use reqwest::StatusCode;
use sea_orm::{ConnectionTrait, Database, Statement};
use serde_json::{Value, json};

const INITIAL_PASSWORD: &str = "User12345!";
const CHANGED_PASSWORD: &str = "User12345!changed";
const RESET_PASSWORD: &str = "User12345!reset";
const SECURITY_QUESTION: &str = "Favorite color?";
const SECURITY_ANSWER: &str = "blue";

#[derive(Debug)]
struct UserHashRow {
    password_hash: String,
    password_type: i16,
    security_answer: Option<String>,
    security_answer_type: Option<i16>,
}


async fn load_user_hash_row(server: &TestServer, username: &str) -> Result<UserHashRow, String> {
    let db_backend = std::env::var("FILEUNI_TEST_DB_BACKEND").unwrap_or_else(|_| "sqlite".into());
    let (dsn, target) = if db_backend == "postgres" {
        let postgres_dsn = server
            .postgres_dsn()
            .ok_or_else(|| "effective postgres dsn is required for postgres tests".to_string())?;
        (
            postgres_dsn.to_string(),
            "postgres test database".to_string(),
        )
    } else {
        let db_path = server.runtime_dir().join("integration-test.db");
        (
            format!("sqlite://{}", db_path.to_string_lossy()),
            format!("sqlite database '{}'", db_path.display()),
        )
    };
    let db = Database::connect(&dsn)
        .await
        .map_err(|e| format!("failed to connect to {target}: {e}"))?;
    let stmt = Statement::from_string(
        db.get_database_backend(),
        format!(
            "SELECT password_hash, password_type, security_answer, security_answer_type FROM yh_users WHERE username = '{}'",
            username.replace('\'', "''")
        ),
    );
    let row = db
        .query_one(stmt)
        .await
        .map_err(|e| format!("failed to query user hash row: {e}"))?
        .ok_or_else(|| format!("user row not found for username {username}"))?;
    Ok(UserHashRow {
        password_hash: row
            .try_get("", "password_hash")
            .map_err(|e| format!("failed to read password_hash column: {e}"))?,
        password_type: row
            .try_get("", "password_type")
            .map_err(|e| format!("failed to read password_type column: {e}"))?,
        security_answer: row
            .try_get("", "security_answer")
            .map_err(|e| format!("failed to read security_answer column: {e}"))?,
        security_answer_type: row
            .try_get("", "security_answer_type")
            .map_err(|e| format!("failed to read security_answer_type column: {e}"))?,
    })
}


async fn update_runtime_hash_policy(
    server: &TestServer,
    update: impl FnOnce(&mut serde_json::Value),
) -> Result<(), String> {
    let config_path = server.runtime_dir().join("config.yml");
    let config_text = tokio::fs::read_to_string(&config_path).await.map_err(|e| {
        format!(
            "failed to read runtime config '{}': {e}",
            config_path.display()
        )
    })?;
    let mut doc = yh_config_infra::format::parse_config_content(
        &config_text,
        yh_config_infra::format::ConfigFormat::Yaml,
    )
    .map_err(|e| format!("failed to parse runtime config for test update: {e}"))?;
    update(&mut doc);
    let updated = yh_config_infra::format::serialize_yaml(&doc)?;
    let config_path_str = config_path.to_string_lossy().to_string();
    apply_settings_center(&config_path_str, &updated, common::INITIAL_ADMIN_PASSWORD)
        .await
        .map_err(|e| format!("failed to re-apply runtime config: {e:?}"))?;
    Ok(())
}


async fn switch_runtime_policy_to_pbkdf2(server: &TestServer) -> Result<(), String> {
    update_runtime_hash_policy(server, |doc| {
        doc["user_center"]["passwd_type"] = serde_json::json!(1);
        doc["user_center"]["passwd_sha256_iterations"] = serde_json::json!(50_000);
        doc["user_center"]["passwd_auto_upgrade"] = serde_json::json!(true);
    })
    .await
}


async fn switch_runtime_policy_to_bcrypt_cost(
    server: &TestServer,
    bcrypt_cost: i64,
) -> Result<(), String> {
    update_runtime_hash_policy(server, |doc| {
        doc["user_center"]["passwd_type"] = serde_json::json!(2);
        doc["user_center"]["passwd_bcrypt_cost"] = serde_json::json!(bcrypt_cost);
        doc["user_center"]["passwd_auto_upgrade"] = serde_json::json!(true);
    })
    .await
}


async fn switch_runtime_policy_to_pbkdf2_iterations(
    server: &TestServer,
    iterations: i64,
) -> Result<(), String> {
    update_runtime_hash_policy(server, |doc| {
        doc["user_center"]["passwd_type"] = serde_json::json!(1);
        doc["user_center"]["passwd_sha256_iterations"] = serde_json::json!(iterations);
        doc["user_center"]["passwd_auto_upgrade"] = serde_json::json!(true);
    })
    .await
}


async fn switch_runtime_policy_to_argon2_params(
    server: &TestServer,
    mem_kib: i64,
    time_cost: i64,
    parallelism: i64,
) -> Result<(), String> {
    update_runtime_hash_policy(server, |doc| {
        doc["user_center"]["passwd_type"] = serde_json::json!(3);
        doc["user_center"]["passwd_argon2_mem"] = serde_json::json!(mem_kib);
        doc["user_center"]["passwd_argon2_t"] = serde_json::json!(time_cost);
        doc["user_center"]["passwd_argon2_p"] = serde_json::json!(parallelism);
        doc["user_center"]["passwd_auto_upgrade"] = serde_json::json!(true);
    })
    .await
}


async fn switch_runtime_policy_to_bcrypt_cost_with_auto_upgrade(
    server: &TestServer,
    bcrypt_cost: i64,
    auto_upgrade: bool,
) -> Result<(), String> {
    update_runtime_hash_policy(server, |doc| {
        doc["user_center"]["passwd_type"] = serde_json::json!(2);
        doc["user_center"]["passwd_bcrypt_cost"] = serde_json::json!(bcrypt_cost);
        doc["user_center"]["passwd_auto_upgrade"] = serde_json::json!(auto_upgrade);
    })
    .await
}

fn expect_bcrypt_cost(hash: &str, cost: &str) -> bool {
    hash.starts_with(&format!("$2b${cost}$"))
        || hash.starts_with(&format!("$2y${cost}$"))
        || hash.starts_with(&format!("$2a${cost}$"))
}

fn expect_pbkdf2_iterations(hash: &str, iterations: &str) -> bool {
    hash.starts_with(&format!("$pbkdf2-sha256$i={iterations}$"))
}

fn parse_argon2_params(hash: &str) -> Option<(u32, u32, u32)> {
    let parts: Vec<&str> = hash.split('$').collect();
    if parts.len() < 5 || parts.get(1) != Some(&"argon2id") {
        return None;
    }

    let params_part = if parts.get(2).is_some_and(|part| part.starts_with("v=")) {
        *parts.get(3)?
    } else {
        *parts.get(2)?
    };

    let mut mem_kib = None;
    let mut time_cost = None;
    let mut parallelism = None;
    for part in params_part.split(',') {
        if let Some(value) = part.strip_prefix("m=") {
            mem_kib = value.parse::<u32>().ok();
        } else if let Some(value) = part.strip_prefix("t=") {
            time_cost = value.parse::<u32>().ok();
        } else if let Some(value) = part.strip_prefix("p=") {
            parallelism = value.parse::<u32>().ok();
        }
    }

    Some((mem_kib?, time_cost?, parallelism?))
}

fn expect_argon2_params(hash: &str, mem_kib: u32, time_cost: u32, parallelism: u32) -> bool {
    parse_argon2_params(hash) == Some((mem_kib, time_cost, parallelism))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_account_smoke_covers_registration_identity_and_recovery() -> Result<(), String> {
    let mut server = TestServer::start_user_lifecycle().await?;
    let admin = server.login(common::INITIAL_ADMIN_PASSWORD).await?;

    let original_username = "smoke_user_alpha";
    let renamed_username = "smoke_user_beta";

    let registered = match server
        .register_user_raw_simple(original_username, INITIAL_PASSWORD)
        .await?
    {
        response if response.status().is_success() => common::expect_success_data(response).await?,
        response if response.status() == StatusCode::FORBIDDEN => {
            let status = response.status();
            let body = response
                .text()
                .await
                .map_err(|e| format!("failed to read register fallback body: {e}"))?;
            let payload: Value = serde_json::from_str(&body)
                .map_err(|e| format!("failed to parse register fallback body: {e}; body={body}"))?;
            if payload["biz_code"].as_str() != Some("REGISTRATION_DISABLED") {
                return Err(format!("unexpected register response {status}: {payload}"));
            }
            admin
                .post_json(
                    "/api/v1/users/admin/users",
                    json!({
                        "username": original_username,
                        "email": null,
                        "password": frontend_password_digest(INITIAL_PASSWORD),
                        "full_name": original_username,
                        "nickname": null,
                        "bio": null,
                        "phone": null,
                        "other_phones": null,
                        "security_question": null,
                        "security_answer": null,
                        "role_id": 100,
                    }),
                )
                .await?
        }
        response => {
            let status = response.status();
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read body>".to_string());
            return Err(format!("unexpected register response {status}: {body}"));
        }
    };
    let user_id = registered
        .get("id")
        .and_then(|value| value.as_str())
        .ok_or_else(|| format!("register response missing id: {registered}"))?
        .to_string();
    if registered["username"].as_str() != Some(original_username) {
        return Err(format!("unexpected register response: {registered}"));
    }

    let user_client = server
        .login_with_identifier(original_username, INITIAL_PASSWORD)
        .await?;
    if user_client.user_id() != user_id {
        return Err(format!(
            "login returned mismatched user id: expected {}, got {}",
            user_id,
            user_client.user_id()
        ));
    }

    user_client
        .post_json(
            "/api/v1/users/auth/security-question",
            json!({
                "security_question": SECURITY_QUESTION,
                "security_answer": SECURITY_ANSWER,
            }),
        )
        .await?;

    let initial_hash_row = load_user_hash_row(&server, original_username).await?;
    if initial_hash_row.password_type != 2
        || !expect_bcrypt_cost(&initial_hash_row.password_hash, "10")
        || initial_hash_row.security_answer_type != Some(2)
        || !initial_hash_row
            .security_answer
            .as_deref()
            .is_some_and(|hash| expect_bcrypt_cost(hash, "10"))
    {
        return Err(format!(
            "unexpected initial hash metadata: {:?}",
            initial_hash_row
        ));
    }

    user_client
        .put_json(
            &format!("/api/v1/users/auth/{}/username", user_id),
            json!({ "new_username": renamed_username }),
        )
        .await?;

    expect_error(
        server
            .login_raw_with_identifier(original_username, INITIAL_PASSWORD)
            .await?,
        StatusCode::UNAUTHORIZED,
        "INVALID_CREDENTIALS",
    )
    .await?;

    let renamed_client = server
        .login_with_identifier(renamed_username, INITIAL_PASSWORD)
        .await?;
    renamed_client
        .post_json(
            &format!("/api/v1/users/auth/{}/change-password", user_id),
            json!({
                "old_password": frontend_password_digest(INITIAL_PASSWORD),
                "new_password": frontend_password_digest(CHANGED_PASSWORD),
            }),
        )
        .await?;

    expect_error(
        server
            .login_raw_with_identifier(renamed_username, INITIAL_PASSWORD)
            .await?,
        StatusCode::UNAUTHORIZED,
        "INVALID_CREDENTIALS",
    )
    .await?;

    server
        .login_with_identifier(renamed_username, CHANGED_PASSWORD)
        .await?;
    let forgot_options = server
        .client_request_json(
            "/api/v1/users/public/forgot-password/options",
            json!({
                "username_or_email_or_phone_or_uid": renamed_username,
            }),
        )
        .await?;
    if forgot_options["user_id"].as_str() != Some(user_id.as_str())
        || forgot_options["has_security_question"].as_bool() != Some(true)
        || forgot_options["security_question"].as_str() != Some(SECURITY_QUESTION)
    {
        return Err(format!(
            "unexpected forgot-password/options response: {forgot_options}"
        ));
    }

    let verify_security = server
        .client_request_json(
            "/api/v1/users/public/forgot-password/verify-security",
            json!({
                "username_or_email_or_phone_or_uid": renamed_username,
                "security_question": SECURITY_QUESTION,
                "security_answer": SECURITY_ANSWER,
            }),
        )
        .await?;
    let reset_token = verify_security
        .get("token")
        .and_then(|value| value.as_str())
        .ok_or_else(|| format!("missing forgot-password token: {verify_security}"))?
        .to_string();

    switch_runtime_policy_to_pbkdf2(&server).await?;
    server.restart().await?;

    server
        .login_with_identifier(renamed_username, CHANGED_PASSWORD)
        .await?;
    let verify_security_after_upgrade = server
        .client_request_json(
            "/api/v1/users/public/forgot-password/verify-security",
            json!({
                "username_or_email_or_phone_or_uid": renamed_username,
                "security_question": SECURITY_QUESTION,
                "security_answer": SECURITY_ANSWER,
            }),
        )
        .await?;
    if verify_security_after_upgrade["token"].as_str().is_none() {
        return Err(format!(
            "missing verify-security token after security-answer upgrade: {verify_security_after_upgrade}"
        ));
    }

    let upgraded_hash_row = load_user_hash_row(&server, renamed_username).await?;
    if upgraded_hash_row.password_type != 1
        || !upgraded_hash_row
            .password_hash
            .starts_with("$pbkdf2-sha256$")
        || upgraded_hash_row.security_answer_type != Some(1)
        || !upgraded_hash_row
            .security_answer
            .as_deref()
            .is_some_and(|hash| hash.starts_with("$pbkdf2-sha256$"))
    {
        return Err(format!(
            "unexpected upgraded hash metadata: {:?}",
            upgraded_hash_row
        ));
    }

    server
        .client_request_json(
            "/api/v1/users/public/forgot-password/reset",
            json!({
                "user_id": user_id.clone(),
                "token": reset_token,
                "new_password": frontend_password_digest(RESET_PASSWORD),
            }),
        )
        .await?;

    expect_error(
        server
            .login_raw_with_identifier(renamed_username, CHANGED_PASSWORD)
            .await?,
        StatusCode::UNAUTHORIZED,
        "INVALID_CREDENTIALS",
    )
    .await?;

    let reset_client = server
        .login_with_identifier(renamed_username, RESET_PASSWORD)
        .await?;
    let me = reset_client.get_json("/api/v1/users/auth/me").await?;
    if me["username"].as_str() != Some(renamed_username) {
        return Err(format!("unexpected /me response after reset: {me}"));
    }

    let entitlements = reset_client
        .get_json("/api/v1/users/auth/me/entitlements")
        .await?;
    if entitlements["user_id"].as_str() != Some(user_id.as_str()) {
        return Err(format!("unexpected entitlements response: {entitlements}"));
    }

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_hash_upgrade_smoke_covers_same_algorithm_parameter_changes() -> Result<(), String> {
    let mut server = TestServer::start_user_lifecycle().await?;
    let admin = server.login(common::INITIAL_ADMIN_PASSWORD).await?;
    let username = "smoke_cost_user";

    let registered = match server
        .register_user_raw_simple(username, INITIAL_PASSWORD)
        .await?
    {
        response if response.status().is_success() => common::expect_success_data(response).await?,
        response if response.status() == StatusCode::FORBIDDEN => {
            let status = response.status();
            let body = response
                .text()
                .await
                .map_err(|e| format!("failed to read register fallback body: {e}"))?;
            let payload: Value = serde_json::from_str(&body)
                .map_err(|e| format!("failed to parse register fallback body: {e}; body={body}"))?;
            if payload["biz_code"].as_str() != Some("REGISTRATION_DISABLED") {
                return Err(format!("unexpected register response {status}: {payload}"));
            }
            admin
                .post_json(
                    "/api/v1/users/admin/users",
                    json!({
                        "username": username,
                        "email": null,
                        "password": frontend_password_digest(INITIAL_PASSWORD),
                        "full_name": username,
                        "nickname": null,
                        "bio": null,
                        "phone": null,
                        "other_phones": null,
                        "security_question": null,
                        "security_answer": null,
                        "role_id": 100,
                    }),
                )
                .await?
        }
        response => {
            let status = response.status();
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read body>".to_string());
            return Err(format!("unexpected register response {status}: {body}"));
        }
    };
    let user_id = registered
        .get("id")
        .and_then(|value| value.as_str())
        .ok_or_else(|| format!("register response missing id: {registered}"))?;

    let user_client = server
        .login_with_identifier(username, INITIAL_PASSWORD)
        .await?;
    user_client
        .post_json(
            "/api/v1/users/auth/security-question",
            json!({
                "security_question": SECURITY_QUESTION,
                "security_answer": SECURITY_ANSWER,
            }),
        )
        .await?;

    let initial_row = load_user_hash_row(&server, username).await?;
    if initial_row.password_type != 2
        || !expect_bcrypt_cost(&initial_row.password_hash, "10")
        || initial_row.security_answer_type != Some(2)
        || !initial_row
            .security_answer
            .as_deref()
            .is_some_and(|hash| expect_bcrypt_cost(hash, "10"))
    {
        return Err(format!(
            "unexpected initial bcrypt hash metadata: {:?}",
            initial_row
        ));
    }

    switch_runtime_policy_to_bcrypt_cost(&server, 12).await?;
    server.restart().await?;

    server
        .login_with_identifier(username, INITIAL_PASSWORD)
        .await?;
    let password_upgraded_row = load_user_hash_row(&server, username).await?;
    if password_upgraded_row.password_type != 2
        || !expect_bcrypt_cost(&password_upgraded_row.password_hash, "12")
    {
        return Err(format!(
            "password hash was not upgraded after bcrypt cost change: {:?}",
            password_upgraded_row
        ));
    }

    let verify_security = server
        .client_request_json(
            "/api/v1/users/public/forgot-password/verify-security",
            json!({
                "username_or_email_or_phone_or_uid": username,
                "security_question": SECURITY_QUESTION,
                "security_answer": SECURITY_ANSWER,
            }),
        )
        .await?;
    if verify_security["token"].as_str().is_none() {
        return Err(format!(
            "missing verify-security token after bcrypt cost change: {verify_security}"
        ));
    }

    let fully_upgraded_row = load_user_hash_row(&server, username).await?;
    if fully_upgraded_row.security_answer_type != Some(2)
        || !fully_upgraded_row
            .security_answer
            .as_deref()
            .is_some_and(|hash| expect_bcrypt_cost(hash, "12"))
    {
        return Err(format!(
            "security answer hash was not upgraded after bcrypt cost change: {:?}",
            fully_upgraded_row
        ));
    }

    let reset_token = verify_security
        .get("token")
        .and_then(|value| value.as_str())
        .ok_or_else(|| format!("missing token after bcrypt cost change: {verify_security}"))?;
    server
        .client_request_json(
            "/api/v1/users/public/forgot-password/reset",
            json!({
                "user_id": user_id,
                "token": reset_token,
                "new_password": frontend_password_digest(RESET_PASSWORD),
            }),
        )
        .await?;

    server
        .login_with_identifier(username, RESET_PASSWORD)
        .await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_hash_upgrade_smoke_covers_pbkdf2_iteration_changes() -> Result<(), String> {
    let mut server = TestServer::start_user_lifecycle().await?;
    let admin = server.login(common::INITIAL_ADMIN_PASSWORD).await?;
    let username = "smoke_pbkdf2_user";

    switch_runtime_policy_to_pbkdf2(&server).await?;
    server.restart().await?;

    let registered = match server
        .register_user_raw_simple(username, INITIAL_PASSWORD)
        .await?
    {
        response if response.status().is_success() => common::expect_success_data(response).await?,
        response if response.status() == StatusCode::FORBIDDEN => {
            let status = response.status();
            let body = response
                .text()
                .await
                .map_err(|e| format!("failed to read register fallback body: {e}"))?;
            let payload: Value = serde_json::from_str(&body)
                .map_err(|e| format!("failed to parse register fallback body: {e}; body={body}"))?;
            if payload["biz_code"].as_str() != Some("REGISTRATION_DISABLED") {
                return Err(format!("unexpected register response {status}: {payload}"));
            }
            admin
                .post_json(
                    "/api/v1/users/admin/users",
                    json!({
                        "username": username,
                        "email": null,
                        "password": frontend_password_digest(INITIAL_PASSWORD),
                        "full_name": username,
                        "nickname": null,
                        "bio": null,
                        "phone": null,
                        "other_phones": null,
                        "security_question": null,
                        "security_answer": null,
                        "role_id": 100,
                    }),
                )
                .await?
        }
        response => {
            let status = response.status();
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read body>".to_string());
            return Err(format!("unexpected register response {status}: {body}"));
        }
    };

    let user_id = registered
        .get("id")
        .and_then(|value| value.as_str())
        .ok_or_else(|| format!("register response missing id: {registered}"))?;

    let user_client = server
        .login_with_identifier(username, INITIAL_PASSWORD)
        .await?;
    user_client
        .post_json(
            "/api/v1/users/auth/security-question",
            json!({
                "security_question": SECURITY_QUESTION,
                "security_answer": SECURITY_ANSWER,
            }),
        )
        .await?;

    let initial_row = load_user_hash_row(&server, username).await?;
    if initial_row.password_type != 1
        || !expect_pbkdf2_iterations(&initial_row.password_hash, "50000")
        || initial_row.security_answer_type != Some(1)
        || !initial_row
            .security_answer
            .as_deref()
            .is_some_and(|hash| expect_pbkdf2_iterations(hash, "50000"))
    {
        return Err(format!(
            "unexpected initial pbkdf2 hash metadata: {:?}",
            initial_row
        ));
    }

    switch_runtime_policy_to_pbkdf2_iterations(&server, 310_000).await?;
    server.restart().await?;

    server
        .login_with_identifier(username, INITIAL_PASSWORD)
        .await?;
    let password_upgraded_row = load_user_hash_row(&server, username).await?;
    if password_upgraded_row.password_type != 1
        || !expect_pbkdf2_iterations(&password_upgraded_row.password_hash, "310000")
    {
        return Err(format!(
            "password hash was not upgraded after pbkdf2 iteration change: {:?}",
            password_upgraded_row
        ));
    }

    let verify_security = server
        .client_request_json(
            "/api/v1/users/public/forgot-password/verify-security",
            json!({
                "username_or_email_or_phone_or_uid": username,
                "security_question": SECURITY_QUESTION,
                "security_answer": SECURITY_ANSWER,
            }),
        )
        .await?;
    if verify_security["token"].as_str().is_none() {
        return Err(format!(
            "missing verify-security token after pbkdf2 iteration change: {verify_security}"
        ));
    }

    let fully_upgraded_row = load_user_hash_row(&server, username).await?;
    if fully_upgraded_row.security_answer_type != Some(1)
        || !fully_upgraded_row
            .security_answer
            .as_deref()
            .is_some_and(|hash| expect_pbkdf2_iterations(hash, "310000"))
    {
        return Err(format!(
            "security answer hash was not upgraded after pbkdf2 iteration change: {:?}",
            fully_upgraded_row
        ));
    }

    let reset_token = verify_security
        .get("token")
        .and_then(|value| value.as_str())
        .ok_or_else(|| format!("missing token after pbkdf2 iteration change: {verify_security}"))?;
    server
        .client_request_json(
            "/api/v1/users/public/forgot-password/reset",
            json!({
                "user_id": user_id,
                "token": reset_token,
                "new_password": frontend_password_digest(RESET_PASSWORD),
            }),
        )
        .await?;

    server
        .login_with_identifier(username, RESET_PASSWORD)
        .await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_hash_upgrade_smoke_covers_argon2_parameter_changes() -> Result<(), String> {
    let mut server = TestServer::start_user_lifecycle().await?;
    let admin = server.login(common::INITIAL_ADMIN_PASSWORD).await?;
    let username = "smoke_argon2_user";

    switch_runtime_policy_to_argon2_params(&server, 8192, 2, 1).await?;
    server.restart().await?;

    let registered = match server
        .register_user_raw_simple(username, INITIAL_PASSWORD)
        .await?
    {
        response if response.status().is_success() => common::expect_success_data(response).await?,
        response if response.status() == StatusCode::FORBIDDEN => {
            let status = response.status();
            let body = response
                .text()
                .await
                .map_err(|e| format!("failed to read register fallback body: {e}"))?;
            let payload: Value = serde_json::from_str(&body)
                .map_err(|e| format!("failed to parse register fallback body: {e}; body={body}"))?;
            if payload["biz_code"].as_str() != Some("REGISTRATION_DISABLED") {
                return Err(format!("unexpected register response {status}: {payload}"));
            }
            admin
                .post_json(
                    "/api/v1/users/admin/users",
                    json!({
                        "username": username,
                        "email": null,
                        "password": frontend_password_digest(INITIAL_PASSWORD),
                        "full_name": username,
                        "nickname": null,
                        "bio": null,
                        "phone": null,
                        "other_phones": null,
                        "security_question": null,
                        "security_answer": null,
                        "role_id": 100,
                    }),
                )
                .await?
        }
        response => {
            let status = response.status();
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read body>".to_string());
            return Err(format!("unexpected register response {status}: {body}"));
        }
    };
    let user_id = registered
        .get("id")
        .and_then(|value| value.as_str())
        .ok_or_else(|| format!("register response missing id: {registered}"))?;

    let user_client = server
        .login_with_identifier(username, INITIAL_PASSWORD)
        .await?;
    user_client
        .post_json(
            "/api/v1/users/auth/security-question",
            json!({
                "security_question": SECURITY_QUESTION,
                "security_answer": SECURITY_ANSWER,
            }),
        )
        .await?;

    let initial_row = load_user_hash_row(&server, username).await?;
    if initial_row.password_type != 3
        || !expect_argon2_params(&initial_row.password_hash, 8192, 2, 1)
        || initial_row.security_answer_type != Some(3)
        || !initial_row
            .security_answer
            .as_deref()
            .is_some_and(|hash| expect_argon2_params(hash, 8192, 2, 1))
    {
        return Err(format!(
            "unexpected initial argon2 hash metadata: {:?}",
            initial_row
        ));
    }

    switch_runtime_policy_to_argon2_params(&server, 16384, 2, 1).await?;
    server.restart().await?;

    server
        .login_with_identifier(username, INITIAL_PASSWORD)
        .await?;
    let password_upgraded_row = load_user_hash_row(&server, username).await?;
    if password_upgraded_row.password_type != 3
        || !expect_argon2_params(&password_upgraded_row.password_hash, 16384, 2, 1)
    {
        return Err(format!(
            "password hash was not upgraded after argon2 memory change: {:?}",
            password_upgraded_row
        ));
    }

    let verify_security = server
        .client_request_json(
            "/api/v1/users/public/forgot-password/verify-security",
            json!({
                "username_or_email_or_phone_or_uid": username,
                "security_question": SECURITY_QUESTION,
                "security_answer": SECURITY_ANSWER,
            }),
        )
        .await?;
    if verify_security["token"].as_str().is_none() {
        return Err(format!(
            "missing verify-security token after argon2 memory change: {verify_security}"
        ));
    }

    let fully_upgraded_row = load_user_hash_row(&server, username).await?;
    if fully_upgraded_row.security_answer_type != Some(3)
        || !fully_upgraded_row
            .security_answer
            .as_deref()
            .is_some_and(|hash| expect_argon2_params(hash, 16384, 2, 1))
    {
        return Err(format!(
            "security answer hash was not upgraded after argon2 memory change: {:?}",
            fully_upgraded_row
        ));
    }

    switch_runtime_policy_to_argon2_params(&server, 16384, 3, 1).await?;
    server.restart().await?;

    server
        .login_with_identifier(username, INITIAL_PASSWORD)
        .await?;
    let password_time_upgraded_row = load_user_hash_row(&server, username).await?;
    if password_time_upgraded_row.password_type != 3
        || !expect_argon2_params(&password_time_upgraded_row.password_hash, 16384, 3, 1)
    {
        return Err(format!(
            "password hash was not upgraded after argon2 time-cost change: {:?}",
            password_time_upgraded_row
        ));
    }

    let verify_security = server
        .client_request_json(
            "/api/v1/users/public/forgot-password/verify-security",
            json!({
                "username_or_email_or_phone_or_uid": username,
                "security_question": SECURITY_QUESTION,
                "security_answer": SECURITY_ANSWER,
            }),
        )
        .await?;
    if verify_security["token"].as_str().is_none() {
        return Err(format!(
            "missing verify-security token after argon2 time-cost change: {verify_security}"
        ));
    }

    let fully_time_upgraded_row = load_user_hash_row(&server, username).await?;
    if fully_time_upgraded_row.security_answer_type != Some(3)
        || !fully_time_upgraded_row
            .security_answer
            .as_deref()
            .is_some_and(|hash| expect_argon2_params(hash, 16384, 3, 1))
    {
        return Err(format!(
            "security answer hash was not upgraded after argon2 time-cost change: {:?}",
            fully_time_upgraded_row
        ));
    }

    switch_runtime_policy_to_argon2_params(&server, 16384, 3, 2).await?;
    server.restart().await?;

    server
        .login_with_identifier(username, INITIAL_PASSWORD)
        .await?;
    let password_parallel_upgraded_row = load_user_hash_row(&server, username).await?;
    if password_parallel_upgraded_row.password_type != 3
        || !expect_argon2_params(&password_parallel_upgraded_row.password_hash, 16384, 3, 2)
    {
        return Err(format!(
            "password hash was not upgraded after argon2 parallelism change: {:?}",
            password_parallel_upgraded_row
        ));
    }

    let verify_security = server
        .client_request_json(
            "/api/v1/users/public/forgot-password/verify-security",
            json!({
                "username_or_email_or_phone_or_uid": username,
                "security_question": SECURITY_QUESTION,
                "security_answer": SECURITY_ANSWER,
            }),
        )
        .await?;
    if verify_security["token"].as_str().is_none() {
        return Err(format!(
            "missing verify-security token after argon2 parallelism change: {verify_security}"
        ));
    }

    let fully_parallel_upgraded_row = load_user_hash_row(&server, username).await?;
    if fully_parallel_upgraded_row.security_answer_type != Some(3)
        || !fully_parallel_upgraded_row
            .security_answer
            .as_deref()
            .is_some_and(|hash| expect_argon2_params(hash, 16384, 3, 2))
    {
        return Err(format!(
            "security answer hash was not upgraded after argon2 parallelism change: {:?}",
            fully_parallel_upgraded_row
        ));
    }

    let reset_token = verify_security
        .get("token")
        .and_then(|value| value.as_str())
        .ok_or_else(|| {
            format!("missing token after argon2 parallelism change: {verify_security}")
        })?;
    server
        .client_request_json(
            "/api/v1/users/public/forgot-password/reset",
            json!({
                "user_id": user_id,
                "token": reset_token,
                "new_password": frontend_password_digest(RESET_PASSWORD),
            }),
        )
        .await?;

    server
        .login_with_identifier(username, RESET_PASSWORD)
        .await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_hash_upgrade_smoke_respects_auto_upgrade_disabled() -> Result<(), String> {
    let mut server = TestServer::start_user_lifecycle().await?;
    let admin = server.login(common::INITIAL_ADMIN_PASSWORD).await?;
    let username = "smoke_no_upgrade";

    let registered = match server
        .register_user_raw_simple(username, INITIAL_PASSWORD)
        .await?
    {
        response if response.status().is_success() => common::expect_success_data(response).await?,
        response if response.status() == StatusCode::FORBIDDEN => {
            let status = response.status();
            let body = response
                .text()
                .await
                .map_err(|e| format!("failed to read register fallback body: {e}"))?;
            let payload: Value = serde_json::from_str(&body)
                .map_err(|e| format!("failed to parse register fallback body: {e}; body={body}"))?;
            if payload["biz_code"].as_str() != Some("REGISTRATION_DISABLED") {
                return Err(format!("unexpected register response {status}: {payload}"));
            }
            admin
                .post_json(
                    "/api/v1/users/admin/users",
                    json!({
                        "username": username,
                        "email": null,
                        "password": frontend_password_digest(INITIAL_PASSWORD),
                        "full_name": username,
                        "nickname": null,
                        "bio": null,
                        "phone": null,
                        "other_phones": null,
                        "security_question": null,
                        "security_answer": null,
                        "role_id": 100,
                    }),
                )
                .await?
        }
        response => {
            let status = response.status();
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read body>".to_string());
            return Err(format!("unexpected register response {status}: {body}"));
        }
    };
    let user_id = registered
        .get("id")
        .and_then(|value| value.as_str())
        .ok_or_else(|| format!("register response missing id: {registered}"))?;

    let user_client = server
        .login_with_identifier(username, INITIAL_PASSWORD)
        .await?;
    user_client
        .post_json(
            "/api/v1/users/auth/security-question",
            json!({
                "security_question": SECURITY_QUESTION,
                "security_answer": SECURITY_ANSWER,
            }),
        )
        .await?;

    let initial_row = load_user_hash_row(&server, username).await?;
    if initial_row.password_type != 2
        || !expect_bcrypt_cost(&initial_row.password_hash, "10")
        || initial_row.security_answer_type != Some(2)
        || !initial_row
            .security_answer
            .as_deref()
            .is_some_and(|hash| expect_bcrypt_cost(hash, "10"))
    {
        return Err(format!(
            "unexpected initial no-upgrade hash metadata: {:?}",
            initial_row
        ));
    }

    switch_runtime_policy_to_bcrypt_cost_with_auto_upgrade(&server, 12, false).await?;
    server.restart().await?;

    server
        .login_with_identifier(username, INITIAL_PASSWORD)
        .await?;
    let password_row_after_login = load_user_hash_row(&server, username).await?;
    if password_row_after_login.password_type != 2
        || !expect_bcrypt_cost(&password_row_after_login.password_hash, "10")
    {
        return Err(format!(
            "password hash changed even though auto-upgrade is disabled: {:?}",
            password_row_after_login
        ));
    }

    let verify_security = server
        .client_request_json(
            "/api/v1/users/public/forgot-password/verify-security",
            json!({
                "username_or_email_or_phone_or_uid": username,
                "security_question": SECURITY_QUESTION,
                "security_answer": SECURITY_ANSWER,
            }),
        )
        .await?;
    if verify_security["token"].as_str().is_none() {
        return Err(format!(
            "missing verify-security token with auto-upgrade disabled: {verify_security}"
        ));
    }

    let final_row = load_user_hash_row(&server, username).await?;
    if final_row.security_answer_type != Some(2)
        || !final_row
            .security_answer
            .as_deref()
            .is_some_and(|hash| expect_bcrypt_cost(hash, "10"))
    {
        return Err(format!(
            "security answer hash changed even though auto-upgrade is disabled: {:?}",
            final_row
        ));
    }

    let reset_token = verify_security
        .get("token")
        .and_then(|value| value.as_str())
        .ok_or_else(|| format!("missing token with auto-upgrade disabled: {verify_security}"))?;
    server
        .client_request_json(
            "/api/v1/users/public/forgot-password/reset",
            json!({
                "user_id": user_id,
                "token": reset_token,
                "new_password": frontend_password_digest(RESET_PASSWORD),
            }),
        )
        .await?;

    server
        .login_with_identifier(username, RESET_PASSWORD)
        .await?;
    Ok(())
}
