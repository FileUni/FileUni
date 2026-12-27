#[cfg(debug_assertions)]
use crate::router::handlers::{ClientIdInfo, IpInfo};
use axum::{
    body::Body,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use base64::Engine;
#[cfg(debug_assertions)]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(debug_assertions)]
use utoipa::OpenApi;
use yh_api_middlewares::get_middleware_config;
#[cfg(debug_assertions)]
use yh_config_aggregator::capabilities::SystemCapabilities;
#[cfg(debug_assertions)]
#[derive(OpenApi)]
#[openapi(
    paths(
        crate::router::handlers::showip,
        crate::router::handlers::get_client_id,
        crate::router::handlers::cache_status,
        crate::router::handlers::ping,
        crate::router::handlers::get_public_version,
        crate::router::handlers::get_system_os_info,
        crate::router::handlers::admin_check_latest_release,
        crate::router::handlers::admin_query_tasks,
        crate::router::handlers::admin_cancel_task,
        crate::router::handlers::admin_get_scheduled_jobs,
        yh_journal_log::handlers::admin_list_logs,
    ),
    components(
        schemas(
            IpInfo,
            ClientIdInfo,
            crate::LatestReleaseInfo,
            crate::about::InstallSourceInfo,
            crate::about::ReleaseChannelInfo,
            crate::RuntimeVersionInfo,
            crate::OSInfo,
            SystemCapabilities,
            yh_config_aggregator::capabilities::ThumbnailCapabilities,
            yh_config_aggregator::capabilities::PreviewSizeLimits,
            yh_journal_log::handlers::JournalListResponse,
            yh_journal_log::entity::Model,
            yh_task_registry::background_task_manager::scheduler::ScheduledJobStatus,
            yh_task_registry::background_task_manager::types::TaskQueryRequest,
            yh_user_center::models::RegisterUserRequest,
            yh_user_center::models::LoginRequest,
            yh_user_center::models::LoginResponse,
            yh_user_center::models::UserResponse,
            yh_user_center::models::UserStatus,
            yh_user_center::models::JwtTokens,
            yh_user_center::models::ForgotPasswordRequest,
            yh_user_center::models::VerifyCaptchaCodeRequest,
            yh_user_center::models::SendCaptchaCodeResponse,
            yh_safeaccess_guard::RiskAssessment,
            yh_safeaccess_guard::RiskLevel,
            yh_safeaccess_guard::AuthRecommendation,
            yh_captcha_code::captcha_service::GraphicCaptcha,
            yh_captcha_code::verification_code_service::SendCaptchaCodeResult,
            yh_captcha_code::verification_code_service::TargetType,
        )
    ),
    tags(
        (name = "system", description = "System level and configuration endpoints")
    )
)]
pub struct CoreApiDoc;
#[cfg(not(debug_assertions))]
#[allow(dead_code)]
pub struct CoreApiDoc;
impl CoreApiDoc {
    #[allow(dead_code)]
    pub fn openapi() -> utoipa::openapi::OpenApi {
        #[cfg(debug_assertions)]
        {
            <Self as utoipa::OpenApi>::openapi()
        }
        #[cfg(not(debug_assertions))]
        {
            utoipa::openapi::OpenApi::default()
        }
    }
}

fn verify_basic_auth(headers: &HeaderMap, username: &str, password: &str) -> bool {
    if let Some(auth_header) = headers.get("authorization")
        && let Ok(auth_str) = auth_header.to_str()
        && let Some(encoded) = auth_str.strip_prefix("Basic ")
        && let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(encoded)
        && let Ok(credentials) = String::from_utf8(decoded)
        && let Some((u, p)) = credentials.split_once(':')
    {
        return u == username && p == password;
    }
    false
}

pub fn get_all_api_docs() -> utoipa::openapi::OpenApi {
    #[cfg(debug_assertions)]
    {
        let mut merged_doc = CoreApiDoc::openapi();
        let mut docs = vec![
            yh_user_center::UserApiDoc::openapi(),
            yh_file_manager_serv_api::FileApiDoc::openapi(),
            yh_internal_notify::NotifyApiDoc::openapi(),
            yh_config_aggregator::openapi::ConfigApiDoc::openapi(),
            yh_system_backup::SystemBackupApiDoc::openapi(),
            yh_externalize_net::automation::openapi::ExternalizeNetAutomationApiDoc::openapi(),
            yh_extension_manager_v2::openapi::ExtensionApiV2Doc::openapi(),
            yh_externalize_net::hosting::openapi::ExternalizeNetHostingApiDoc::openapi(),
            yh_zerotier_embedded::openapi::ZeroTierEmbeddedApiDoc::openapi(),
        ];

        let components = merged_doc.components.get_or_insert_with(Default::default);
        for doc in &mut docs {
            if let Some(c) = doc.components.take() {
                components.schemas.extend(c.schemas);
                components.security_schemes.extend(c.security_schemes);
            }
        }

        #[allow(clippy::manual_unwrap_or_default)]
        let mut all_tags = match merged_doc.tags.take() {
            Some(tags) => tags,
            None => Vec::new(),
        };
        for doc in &mut docs {
            if let Some(tags) = doc.tags.take() {
                for tag in tags {
                    if !all_tags.iter().any(|t| t.name == tag.name) {
                        all_tags.push(tag);
                    }
                }
            }
        }
        merged_doc.tags = Some(all_tags);

        for doc in docs {
            merged_doc.paths.paths.extend(doc.paths.paths);
        }
        merged_doc
    }
    #[cfg(not(debug_assertions))]
    {
        utoipa::openapi::OpenApi::default()
    }
}

pub async fn openapi_json_handler(headers: HeaderMap) -> impl IntoResponse {
    let build_response = |status: StatusCode, body: &'static str| match Response::builder()
        .status(status)
        .body(Body::from(body))
    {
        Ok(resp) => resp,
        Err(_) => Response::new(Body::from(body)),
    };

    let config = match get_middleware_config() {
        Some(cfg) => cfg,
        None => {
            yh_console_log::yhlog("error", "Failed to get middleware config");
            return build_response(StatusCode::INTERNAL_SERVER_ERROR, "Internal server error");
        }
    };
    let config_read = config.read().await;
    let enable_baseauth = config_read.middleware.is_openapi_json_enable_baseauth();
    let username = if enable_baseauth {
        Some(config_read.middleware.get_base_auth_username().to_string())
    } else {
        None
    };
    let password = if enable_baseauth {
        Some(config_read.middleware.get_base_auth_password().to_string())
    } else {
        None
    };

    if enable_baseauth {
        let (Some(username), Some(password)) = (username.as_deref(), password.as_deref()) else {
            return build_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Invalid base auth configuration",
            );
        };
        if !verify_basic_auth(&headers, username, password) {
            yh_console_log::yhlog(
                "warn",
                "OpenAPI JSON access denied: invalid or missing authentication",
            );
            return match Response::builder()
                .status(StatusCode::UNAUTHORIZED)
                .header("WWW-Authenticate", "Basic realm=\"OpenAPI JSON\"")
                .body(Body::from("Unauthorized"))
            {
                Ok(resp) => resp,
                Err(_) => Response::new(Body::from("Unauthorized")),
            };
        }
    }
    let merged_doc = get_all_api_docs();

    match serde_json::to_string_pretty(&merged_doc) {
        Ok(json) => match Response::builder()
            .status(StatusCode::OK)
            .header("content-type", "application/json")
            .body(Body::from(json))
        {
            Ok(resp) => resp,
            Err(_) => Response::new(Body::from("Internal error")),
        },
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Failed to serialize OpenAPI JSON: {}", e));
            build_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to generate OpenAPI JSON",
            )
        }
    }
}


#[cfg(debug_assertions)]

pub async fn sync_openapi_and_errcode_to_frontend() {
    yh_console_log::yhlog("info", "Syncing API and error codes to frontend...");

    {
        let content = yh_response::error::generate_error_codes_ts();
        let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut candidates: Vec<std::path::PathBuf> = Vec::new();
        if let Some(parent) = manifest_dir.parent() {
            candidates.push(parent.join("frontends/src/generated"));
            if let Some(grand) = parent.parent() {
                candidates.push(grand.join("frontends/src/generated"));
            }
        }
        for target in &candidates {
            if target.exists() {
                let file_path = target.join("error-codes.ts");
                match tokio::fs::write(&file_path, &content).await {
                    Ok(_) => yh_console_log::yhlog("info", &format!("error-codes.ts synced to {}", file_path.display())),
                    Err(e) => yh_console_log::yhlog("warn", &format!("write error-codes.ts failed: {}", e)),
                }
                break;
            }
        }
    }

    let openapi = get_all_api_docs();
    let json = match serde_json::to_string_pretty(&openapi) {
        Ok(v) => v,
        Err(e) => {
            yh_console_log::yhlog("error", &format!("Failed to serialize OpenAPI: {}", e));
            return;
        }
    };


    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut candidates = Vec::new();
    if let Some(p1) = manifest_dir.parent()
        && let Some(p2) = p1.parent()
    {
        candidates.push(p2.join("frontends"));
        if let Some(p3) = p2.parent() {
            candidates.push(p3.join("frontends"));
        }
    }
    candidates.push(std::path::PathBuf::from("../frontends"));

    let target = if let Some(path) = candidates.into_iter().find(|path| path.exists()) {
        path
    } else {
        yh_console_log::yhlog(
            "warn",
            "Unable to locate frontend directory for API sync; skip type generation.",
        );
        return;
    };
    let target_display = target.to_string_lossy().to_string();
    let json_path = target.join("openapi.json");
    let json_path_display = json_path.to_string_lossy().to_string();
    if !target.exists() {
        yh_console_log::yhlog(
            "warn",
            &format!("Frontend directory not found: {}", target_display),
        );
        return;
    }
    if let Err(e) = tokio::fs::write(&json_path, &json).await {
        yh_console_log::yhlog(
            "error",
            &format!("Failed to write {}: {}", json_path_display, e),
        );
        return;
    }

    yh_console_log::yhlog("info", &format!("API synced to {}", json_path_display));
    let status = tokio::task::spawn_blocking(move || {
        let task_result = std::process::Command::new("bun")
            .args(["run", "gen-api"])
            .current_dir(target)
            .status();
        (task_result, target_display)
    })
    .await;
    match status {
        Ok((Ok(s), target_for_log)) if s.success() => yh_console_log::yhlog(
            "info",
            &format!("{} API types updated successfully", target_for_log),
        ),
        Ok((Ok(s), target_for_log)) => yh_console_log::yhlog(
            "error",
            &format!("Task in {} exited with status {}", target_for_log, s),
        ),
        Ok((Err(e), target_for_log)) => yh_console_log::yhlog(
            "error",
            &format!("Failed to run task in {}: {}", target_for_log, e),
        ),
        Err(e) => yh_console_log::yhlog(
            "error",
            &format!("Failed to join task in {}: {}", json_path_display, e),
        ),
    }
}

#[cfg(debug_assertions)]
fn is_truthy_env_flag(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "y" | "on"
    )
}

#[cfg(debug_assertions)]
fn is_cargo_run_like() -> bool {
    use std::ffi::OsStr;
    use std::path::Component;

    let Ok(exe) = std::env::current_exe() else {
        return false;
    };


    let mut seen_target = false;
    for component in exe.components() {
        let Component::Normal(name) = component else {
            continue;
        };
        if name == OsStr::new("target") {
            seen_target = true;
            continue;
        }
        if seen_target && (name == OsStr::new("debug") || name == OsStr::new("release")) {
            return true;
        }
    }
    false
}

#[cfg(not(debug_assertions))]
#[allow(dead_code)]
fn is_cargo_run_like() -> bool {
    false
}

#[cfg(debug_assertions)]
static DEV_OPENAPI_SYNC_ONCE: AtomicBool = AtomicBool::new(false);


pub async fn maybe_sync_openapi_to_frontend_for_dev() {
    #[cfg(debug_assertions)]
    {
        let enabled = std::env::var("FILEUNI_DEV_SYNC_OPENAPI")
            .ok()
            .map(|v| is_truthy_env_flag(&v))
            .unwrap_or(true);
        if !enabled {
            return;
        }
        if !is_cargo_run_like() {
            return;
        }
        if DEV_OPENAPI_SYNC_ONCE.swap(true, Ordering::SeqCst) {
            return;
        }
        sync_openapi_and_errcode_to_frontend().await;
    }
}
