use std::path::Path;

use yh_response::error::ErrorCode;

use crate::admin::initialize_runtime;

fn apply_hardware_profile_from_config(content: &str) -> Result<(), String> {
    let doc = yh_config_infra::format::parse_config_content(
        content,
        yh_config_infra::format::ConfigFormat::Yaml,
    )
    .map_err(|error| {
        format!("Failed to parse config while applying hardware profile: {error}")
    })?;
    let Some(profile) = doc
        .get("memory_allocator")
        .and_then(|section| section.get("profile"))
        .and_then(serde_json::Value::as_str)
    else {
        return Ok(());
    };

    let normalized = profile.trim().to_ascii_lowercase();
    if normalized == "auto" {
        return Ok(());
    }

    yh_config_infra::utils::set_current_hardware_profile(normalized.as_str())
}

#[derive(Debug, Clone)]
pub struct SettingsCenterApplyResult {
    pub admin_username: String,
    pub admin_action: String,
    pub password_hint: Option<String>,
}

#[derive(Debug)]
pub enum SettingsCenterApplyError {
    Validation(Vec<yh_config_aggregator::orchestrator::ConfigError>),
    Failed { code: ErrorCode, message: String },
}

fn mask_password(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.is_empty() {
        return String::new();
    }
    if chars.len() == 1 {
        return format!("{}*", chars[0]);
    }
    let middle = "*".repeat(chars.len().saturating_sub(2));
    format!("{}{}{}", chars[0], middle, chars[chars.len() - 1])
}

pub async fn apply_settings_center(
    config_path: &str,
    content: &str,
    admin_password: &str,
) -> Result<SettingsCenterApplyResult, SettingsCenterApplyError> {
    let trimmed_password = admin_password.trim();
    if !trimmed_password.is_empty() && trimmed_password.len() < 8 {
        return Err(SettingsCenterApplyError::Failed {
            code: ErrorCode::InvalidPassword,
            message: "Admin password must be at least 8 characters long.".to_string(),
        });
    }

    match yh_config_aggregator::orchestrator::run_config_test_with_content(content).await {
        Ok(()) => {}
        Err(errors) => return Err(SettingsCenterApplyError::Validation(errors)),
    }

    let target_path = Path::new(config_path);
    let Some(runtime_dir) = target_path.parent() else {
        return Err(SettingsCenterApplyError::Failed {
            code: ErrorCode::ConfigWriteFailed,
            message: "Failed to derive runtime directory from config_path".to_string(),
        });
    };
    if let Err(error) = tokio::fs::create_dir_all(runtime_dir).await {
        return Err(SettingsCenterApplyError::Failed {
            code: ErrorCode::ConfigWriteFailed,
            message: format!("Failed to create runtime directory: {}", error),
        });
    }

    let written_path = match yh_config_infra::format::write_yaml_config(target_path, content).await
    {
        Ok(path) => path,
        Err(error) => {
            return Err(SettingsCenterApplyError::Failed {
                code: ErrorCode::ConfigWriteFailed,
                message: format!("Failed to write config file: {}", error),
            });
        }
    };
    yh_config_aggregator::init_all_modules(&yh_config_infra::utils::path_to_string(&written_path))
        .await
        .map_err(|error| SettingsCenterApplyError::Failed {
            code: ErrorCode::ConfigReadFailed,
            message: format!("Failed to load config: {}", error),
        })?;

    apply_hardware_profile_from_config(content).map_err(|error| {
        SettingsCenterApplyError::Failed {
            code: ErrorCode::ConfigReadFailed,
            message: error,
        }
    })?;

    let initialized =
        initialize_runtime(Some(&yh_config_infra::utils::path_to_string(runtime_dir)))
            .await
            .map_err(|error| SettingsCenterApplyError::Failed {
                code: ErrorCode::InternalError,
                message: error.to_string(),
            })?;

    let (admin_username, admin_action, password_hint) = if let Some(password) =
        initialized.admin_password
    {
        (
            initialized
                .admin_username
                .unwrap_or_else(|| yh_user_center::DEFAULT_ADMIN_USERNAME.to_string()),
            "created_default".to_string(),
            Some(password),
        )
    } else {
        let username = initialized
            .admin_username
            .unwrap_or_else(|| yh_user_center::DEFAULT_ADMIN_USERNAME.to_string());
        let password_hint = (!trimmed_password.is_empty()).then(|| mask_password(trimmed_password));
        (
            username,
            if trimmed_password.is_empty() {
                "existing_admin".to_string()
            } else {
                "reset_password".to_string()
            },
            password_hint,
        )
    };

    Ok(SettingsCenterApplyResult {
        admin_username,
        admin_action,
        password_hint,
    })
}
