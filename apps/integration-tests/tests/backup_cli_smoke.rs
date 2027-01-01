mod common;

use common::{INITIAL_ADMIN_PASSWORD, TestServer, run_fileuni_command};
use sea_orm::{ConnectionTrait, Database, Statement};
use serde_json::json;

const BACKUP_USER: &str = "backup_user_alpha";
const BACKUP_PASSWORD: &str = "BackupUser12345!";

#[derive(Debug)]
struct RestoredUserHashRow {
    password_hash: String,
    password_type: i16,
    security_answer: Option<String>,
    security_answer_type: Option<i16>,
}

async fn load_restored_user_hash_row(
    server: &TestServer,
    username: &str,
) -> Result<RestoredUserHashRow, String> {
    let db_backend = std::env::var("FILEUNI_TEST_DB_BACKEND").unwrap_or_else(|_| "sqlite".into());
    let (dsn, target) = if db_backend == "postgres" {
        let postgres_dsn = server.postgres_dsn().ok_or_else(|| {
            "effective postgres dsn is required for postgres backup tests".to_string()
        })?;
        (
            postgres_dsn.to_string(),
            "restored postgres test database".to_string(),
        )
    } else {
        let db_path = server.runtime_dir().join("integration-test.db");
        (
            format!("sqlite://{}", db_path.to_string_lossy()),
            format!("restored sqlite database '{}'", db_path.display()),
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
        .map_err(|e| format!("failed to query restored user hash row: {e}"))?
        .ok_or_else(|| format!("restored user row not found for username {username}"))?;
    Ok(RestoredUserHashRow {
        password_hash: row
            .try_get("", "password_hash")
            .map_err(|e| format!("failed to read restored password_hash: {e}"))?,
        password_type: row
            .try_get("", "password_type")
            .map_err(|e| format!("failed to read restored password_type: {e}"))?,
        security_answer: row
            .try_get("", "security_answer")
            .map_err(|e| format!("failed to read restored security_answer: {e}"))?,
        security_answer_type: row
            .try_get("", "security_answer_type")
            .map_err(|e| format!("failed to read restored security_answer_type: {e}"))?,
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn backup_cli_smoke_restores_users_and_file_metadata_after_export_import()
-> Result<(), String> {
    let mut server = TestServer::start_user_lifecycle().await?;
    let admin = server.login(INITIAL_ADMIN_PASSWORD).await?;

    admin
        .post_json(
            "/api/v1/file/create-dir",
            json!({ "path": "/disk/backup-suite" }),
        )
        .await?;
    admin
        .post_json(
            "/api/v1/file/create",
            json!({
                "path": "/disk/backup-suite/admin-note.txt",
                "content": "admin backup content",
                "is_base64": false,
            }),
        )
        .await?;

    let created_user = admin
        .post_json(
            "/api/v1/users/admin/users",
            json!({
                "username": BACKUP_USER,
                "email": null,
                "password": BACKUP_PASSWORD,
                "full_name": BACKUP_USER,
                "nickname": "backup user",
                "bio": "restored from backup",
                "phone": null,
                "other_phones": null,
                "security_question": "Favorite protocol?",
                "security_answer": "webdav",
                "role_id": 100,
            }),
        )
        .await?;
    let user_id = created_user["id"]
        .as_str()
        .ok_or_else(|| format!("backup create user response missing id: {created_user}"))?
        .to_string();

    let user = server
        .login_with_identifier(BACKUP_USER, BACKUP_PASSWORD)
        .await?;
    user.post_json("/api/v1/file/create-dir", json!({ "path": "/disk/user-backup" }))
        .await?;
    user.post_json(
        "/api/v1/file/create",
        json!({
            "path": "/disk/user-backup/user-note.txt",
            "content": "user backup content",
            "is_base64": false,
        }),
    )
    .await?;

    server.kill()?;

    let backup_path = server.runtime_dir().join("backup-export.tar.gz");
    let runtime_dir_str = server.runtime_dir().to_string_lossy().to_string();
    let backup_path_str = backup_path.to_string_lossy().to_string();

    let export_output = run_fileuni_command(&[
        "--runtime-dir",
        runtime_dir_str.as_str(),
        "backup",
        "export",
        backup_path_str.as_str(),
    ])?;
    if !export_output.status.success() {
        return Err(format!(
            "backup export failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&export_output.stdout),
            String::from_utf8_lossy(&export_output.stderr)
        ));
    }
    let backup_meta = std::fs::metadata(&backup_path).map_err(|e| {
        format!(
            "failed to stat exported backup '{}': {e}",
            backup_path.display()
        )
    })?;
    if backup_meta.len() == 0 {
        return Err(format!(
            "exported backup file is empty: {}",
            backup_path.display()
        ));
    }

    if std::env::var("FILEUNI_TEST_DB_BACKEND").unwrap_or_else(|_| "sqlite".into()) == "sqlite" {
        for suffix in [
            "integration-test.db",
            "integration-test.db-wal",
            "integration-test.db-shm",
        ] {
            let path = server.runtime_dir().join(suffix);
            if path.exists() {
                std::fs::remove_file(&path).map_err(|e| {
                    format!(
                        "failed to remove database artifact '{}': {e}",
                        path.display()
                    )
                })?;
            }
        }
    }

    let import_output = run_fileuni_command(&[
        "--runtime-dir",
        runtime_dir_str.as_str(),
        "backup",
        "import",
        backup_path_str.as_str(),
    ])?;
    if !import_output.status.success() {
        return Err(format!(
            "backup import failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&import_output.stdout),
            String::from_utf8_lossy(&import_output.stderr)
        ));
    }

    server.restart().await?;

    let restored_admin = server.login(INITIAL_ADMIN_PASSWORD).await?;
    let restored_admin_bytes = restored_admin
        .download_file("/disk/backup-suite/admin-note.txt")
        .await?;
    if restored_admin_bytes != b"admin backup content" {
        return Err(format!(
            "unexpected restored admin file content: {:?}",
            restored_admin_bytes
        ));
    }

    let restored_user = server
        .login_with_identifier(BACKUP_USER, BACKUP_PASSWORD)
        .await?;
    if restored_user.user_id() != user_id {
        return Err(format!(
            "restored user id mismatch: expected {}, got {}",
            user_id,
            restored_user.user_id()
        ));
    }
    let restored_user_bytes = restored_user
        .download_file("/disk/user-backup/user-note.txt")
        .await?;
    if restored_user_bytes != b"user backup content" {
        return Err(format!(
            "unexpected restored user file content: {:?}",
            restored_user_bytes
        ));
    }

    let restored_me = restored_user.get_json("/api/v1/users/auth/me").await?;
    if restored_me["username"].as_str() != Some(BACKUP_USER) {
        return Err(format!(
            "unexpected restored /me payload after backup import: {restored_me}"
        ));
    }

    let restored_hash_row = load_restored_user_hash_row(&server, BACKUP_USER).await?;
    if restored_hash_row.password_type != 2
        || !restored_hash_row.password_hash.starts_with("$2")
        || restored_hash_row.security_answer_type != Some(2)
        || !restored_hash_row
            .security_answer
            .as_deref()
            .is_some_and(|hash| hash.starts_with("$2"))
    {
        return Err(format!(
            "unexpected restored hash metadata after backup import: {:?}",
            restored_hash_row
        ));
    }

    let forgot_options = server
        .client_request_json(
            "/api/v1/users/public/forgot-password/options",
            json!({
                "username_or_email_or_phone_or_uid": BACKUP_USER,
            }),
        )
        .await?;
    if forgot_options["has_security_question"].as_bool() != Some(true)
        || forgot_options["security_question"].as_str() != Some("Favorite protocol?")
    {
        return Err(format!(
            "unexpected restored forgot-password/options response: {forgot_options}"
        ));
    }

    let verify_security = server
        .client_request_json(
            "/api/v1/users/public/forgot-password/verify-security",
            json!({
                "username_or_email_or_phone_or_uid": BACKUP_USER,
                "security_question": "Favorite protocol?",
                "security_answer": "webdav",
            }),
        )
        .await?;
    if verify_security["token"].as_str().is_none() {
        return Err(format!(
            "missing verify-security token after restore: {verify_security}"
        ));
    }

    Ok(())
}
