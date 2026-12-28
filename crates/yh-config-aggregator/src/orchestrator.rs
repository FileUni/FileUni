use once_cell::sync::OnceCell;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Mutex;
pub use yh_config_infra::{ConfigApp, manager::BaseConfigManager, traits::ConfigDocTrait};

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct FullAppConfig {
    pub log: yh_console_log::LogConfig,
    pub server: yh_config_infra::core_crate_config::ServerConfig,
    pub branding: yh_config_infra::core_crate_config::BrandingConfig,
    pub memory_allocator: yh_config_infra::core_crate_config::MemoryAllocatorConfig,
    pub frontend: yh_config_infra::core_crate_config::FrontendConfig,
    pub system: yh_system::config::SystemConfig,
    pub database: yh_database::config::DatabaseConfig,
    pub user_center: yh_user_center::config::UserManagerConfig,
    pub outbound_pusher: yh_outbound_pusher::config::OutboundPusherConfig,
    pub fast_kv_storage_hub: yh_fast_kv_storage_hub::config::FastKvConfig,
    pub journal_log: yh_journal_log::config::JournalLogConfig,
    pub safeaccess_guard: yh_safeaccess_guard::config::SafeAccessGuardConfig,
    pub captcha_code: yh_captcha_code::config::CaptchaCodeConfig,
    pub middleware: yh_api_middlewares::config::MiddlewareConfig,
    pub vfs_storage_hub: yh_filemanager_vfs_storage_hub::config::VfsStorageHubConfig,
    pub file_manager_api: yh_file_manager_serv_api::config::FileManagerApiConfig,
    pub external_apps: yh_file_manager_serv_api::config::ExternalAppsConfig,
    pub file_manager_ftp: yh_file_manager_serv_ftp::config::FtpConfig,
    pub file_manager_sftp: yh_file_manager_serv_sftp::config::SftpConfig,
    pub file_manager_webdav: yh_file_manager_serv_webdav::config::WebDavConfig,
    pub file_manager_s3: yh_file_manager_serv_s3::config::S3Config,
    pub internal_notify: yh_internal_notify::config::InternalNotifyConfig,
    pub task_registry: yh_task_registry::config::TaskRegistryConfig,
    pub system_backup: yh_system_backup::config::SystemBackupConfig,
    pub externalize_net: yh_externalize_net::config::ExternalizeNetConfig,
    pub extension_manager_v2: yh_extension_manager_v2::config::ExtensionManagerV2Config,
    pub zerotier_embedded: yh_zerotier_embedded::config::ZeroTierEmbeddedConfig,
}

impl ConfigDocTrait for FullAppConfig {
    fn get_config_metadata() -> Vec<yh_config_infra::traits::ConfigMetadata> {
        let mut metadata = vec![
            yh_config_infra::traits::ConfigMetadata {
                key: "log.log_level".into(),
                desc_zh: "日志级别 (trace, debug, info, warn, error)".into(),
                desc_en: "Log level".into(),
                example: "info".into(),
            },
            yh_config_infra::traits::ConfigMetadata {
                key: "log.enable_file_log".into(),
                desc_zh: "是否启用文件日志".into(),
                desc_en: "Enable file logging".into(),
                example: "false".into(),
            },
            yh_config_infra::traits::ConfigMetadata {
                key: "log.log_file".into(),
                desc_zh: "日志文件路径".into(),
                desc_en: "Log file path".into(),
                example: "{RUNTIMEDIR}/logs/fileuni.log".into(),
            },
            yh_config_infra::traits::ConfigMetadata {
                key: "log.log_max_size".into(),
                desc_zh: "单个日志文件最大大小（字节）".into(),
                desc_en: "Max size per log file".into(),
                example: "10485760".into(),
            },
            yh_config_infra::traits::ConfigMetadata {
                key: "log.log_max_files".into(),
                desc_zh: "保留的历史日志文件数量".into(),
                desc_en: "Number of historical log files to keep".into(),
                example: "10".into(),
            },
            yh_config_infra::traits::ConfigMetadata {
                key: "log.log_compress".into(),
                desc_zh: "是否压缩历史日志文件".into(),
                desc_en: "Compress historical logs".into(),
                example: "true".into(),
            },
            yh_config_infra::traits::ConfigMetadata {
                key: "log.enable_async".into(),
                desc_zh: "是否启用异步日志".into(),
                desc_en: "Enable async logging".into(),
                example: "false".into(),
            },
            yh_config_infra::traits::ConfigMetadata {
                key: "log.log_template".into(),
                desc_zh: "日志格式模板".into(),
                desc_en: "Log format template".into(),
                example: "{level} {time} {module} {message}\\n".into(),
            },
        ];
        for m in
            <yh_config_infra::core_crate_config::AppConfig as ConfigDocTrait>::get_config_metadata()
        {
            metadata.push(m);
        }
        for m in <yh_system::config::SystemAppConfig as ConfigDocTrait>::get_config_metadata() {
            metadata.push(m);
        }
        let modules = vec![
            (
                <yh_database::config::DatabaseAppConfig as ConfigDocTrait>::get_config_metadata(),
                "database",
            ),
            (
                <yh_user_center::config::UserManagerAppConfig as ConfigDocTrait>::get_config_metadata(
                ),
                "user_center",
            ),
            (
                <yh_outbound_pusher::config::OutboundPusherAppConfig as ConfigDocTrait>::get_config_metadata(),
                "outbound_pusher",
            ),
            (
                <yh_fast_kv_storage_hub::config::FastKvAppConfig as ConfigDocTrait>::get_config_metadata(),
                "fast_kv_storage_hub",
            ),
            (
                <yh_journal_log::config::JournalLogAppConfig as ConfigDocTrait>::get_config_metadata(
                ),
                "journal_log",
            ),
            (
                <yh_safeaccess_guard::config::SafeAccessGuardAppConfig as ConfigDocTrait>::get_config_metadata(),
                "safeaccess_guard",
            ),
            (
                <yh_captcha_code::config::CaptchaCodeAppConfig as ConfigDocTrait>::get_config_metadata(),
                "captcha_code",
            ),
            (
                <yh_api_middlewares::config::MiddlewareAppConfig as ConfigDocTrait>::get_config_metadata(),
                "middleware",
            ),
            (
                <yh_filemanager_vfs_storage_hub::config::VfsStorageHubAppConfig as ConfigDocTrait>::get_config_metadata(),
                "vfs_storage_hub",
            ),
            (
                <yh_file_manager_serv_api::config::FileManagerAppConfig as ConfigDocTrait>::get_config_metadata(),
                "",
            ),
            (
                <yh_file_manager_serv_ftp::config::FtpAppConfig as ConfigDocTrait>::get_config_metadata(),
                "file_manager_ftp",
            ),
            (
                <yh_file_manager_serv_sftp::config::SftpAppConfig as ConfigDocTrait>::get_config_metadata(),
                "file_manager_sftp",
            ),
            (
                <yh_file_manager_serv_webdav::config::WebDavAppConfig as ConfigDocTrait>::get_config_metadata(),
                "file_manager_webdav",
            ),
            (
                <yh_file_manager_serv_s3::config::S3AppConfig as ConfigDocTrait>::get_config_metadata(),
                "file_manager_s3",
            ),
            (
                <yh_internal_notify::config::NotifyAppConfig as ConfigDocTrait>::get_config_metadata(),
                "internal_notify",
            ),
            (
                <yh_task_registry::config::TaskRegistryAppConfig as ConfigDocTrait>::get_config_metadata(),
                "task_registry",
            ),
            (
                <yh_system_backup::config::SystemBackupAppConfig as ConfigDocTrait>::get_config_metadata(),
                "system_backup",
            ),
            (
                <yh_externalize_net::config::ExternalizeNetAppConfig as ConfigDocTrait>::get_config_metadata(),
                "externalize_net",
            ),
            (
                <yh_extension_manager_v2::config::ExtensionManagerV2AppConfig as ConfigDocTrait>::get_config_metadata(),
                "extension_manager_v2",
            ),
            (
                <yh_zerotier_embedded::config::ZeroTierEmbeddedAppConfig as ConfigDocTrait>::get_config_metadata(),
                "zerotier_embedded",
            ),
        ];
        for (sub_meta, prefix) in modules {
            for mut m in sub_meta {
                if !prefix.is_empty() {

                    let prefix_dot = format!("{}.", prefix);
                    if !m.key.starts_with(&prefix_dot) && m.key.as_ref() != prefix {
                        m.key = format!("{}.{}", prefix, m.key).into();
                    }
                }
                metadata.push(m);
            }
        }


        for item in &metadata {
            if item.example.trim().is_empty() {
                let prefix = format!("{}.", item.key);
                let has_child = metadata.iter().any(|m| m.key.starts_with(&prefix));
                if !has_child {
                    eprintln!(
                        "[FATAL] Config metadata missing example for leaf key '{}'",
                        item.key
                    );
                }
            }
        }

        metadata
    }
}
impl ConfigApp for FullAppConfig {
    fn get_section_name() -> &'static str {
        ""
    }
}
impl FullAppConfig {
    pub async fn validate_to_list(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if let Err(e) = self.log.validate() {
            errors.push(format!("[log] {}", e));
        }
        self.server.validate(&mut errors);
        self.branding.validate(&mut errors);
        self.memory_allocator.validate(&mut errors);
        self.system.validate("system", &mut errors);
        self.database.validate("database", &mut errors);
        self.user_center.validate("user_center", &mut errors);
        self.outbound_pusher
            .validate("outbound_pusher", &mut errors);
        self.fast_kv_storage_hub
            .validate("fast_kv_storage_hub", &mut errors);
        self.journal_log.validate("journal_log", &mut errors);
        self.safeaccess_guard
            .validate("safeaccess_guard", &mut errors);
        self.captcha_code.validate("captcha_code", &mut errors);
        self.middleware.validate("middleware", &mut errors);
        self.vfs_storage_hub
            .validate("vfs_storage_hub", &mut errors);
        self.file_manager_api
            .validate("file_manager_api", &mut errors);
        self.file_manager_ftp
            .validate("file_manager_ftp", &mut errors);
        self.file_manager_sftp
            .validate("file_manager_sftp", &mut errors);
        self.file_manager_webdav
            .validate("file_manager_webdav", &mut errors);
        self.file_manager_s3
            .validate("file_manager_s3", &mut errors);
        self.internal_notify
            .validate("internal_notify", &mut errors);
        self.task_registry.validate("task_registry", &mut errors);
        self.system_backup.validate("system_backup", &mut errors);
        self.externalize_net
            .validate("externalize_net", &mut errors);
        self.extension_manager_v2
            .validate("extension_manager_v2", &mut errors);
        self.zerotier_embedded
            .validate("zerotier_embedded", &mut errors);

        if matches!(self.user_center.enable_email_auth, Some(true))
            && !matches!(self.outbound_pusher.email.enabled, Some(true))
        {
            errors.push(
                "[outbound_pusher] email.enabled must be true when user_center.enable_email_auth is true"
                    .to_string(),
            );
        }
        if matches!(self.user_center.enable_mobile_auth, Some(true))
            && !matches!(self.outbound_pusher.sms_webhook.enabled, Some(true))
        {
            errors.push(
                "[outbound_pusher] sms_webhook.enabled must be true when user_center.enable_mobile_auth is true"
                    .to_string(),
            );
        }
        errors
    }

    pub async fn validate(&self) -> Result<(), String> {
        let errors = self.validate_to_list().await;
        if errors.is_empty() {
            Ok(())
        } else {
            let mut msg = String::from("\n[Config Validation Error List]:\n");
            for (i, err) in errors.iter().enumerate() {
                msg.push_str(&format!("  {}. {}\n", i + 1, err));
            }
            Err(msg)
        }
    }
}
pub async fn init_all_modules(config_path: &str) -> Result<(), String> {
    run_config_test(config_path).await.map_err(|e| {
        format!(
            "Unified config validation failed for [{}]: {}",
            config_path, e
        )
    })?;

    yh_config_infra::core_crate_config::init_core_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_system::config::init_system_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    if let Some(system_cfg) = yh_system::config::get_system_config() {
        let guard = system_cfg.read().await;
        yh_config_infra::utils::set_temp_dir(guard.system.get_temp_dir())?;
    }
    yh_database::config::init_database_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_fast_kv_storage_hub::config::init_fast_kv_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_filemanager_vfs_storage_hub::init_vfs_hub_config_manager(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_user_center::config::init_user_center_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_outbound_pusher::config::init_outbound_pusher_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_safeaccess_guard::config::init_safeaccess_guard_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_captcha_code::config::init_captcha_code_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_api_middlewares::config::init_middleware_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_file_manager_serv_api::config::init_file_manager_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_file_manager_serv_s3::config::init_s3_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_file_manager_serv_ftp::config::init_ftp_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_file_manager_serv_sftp::config::init_sftp_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_file_manager_serv_webdav::config::init_webdav_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_journal_log::config::init_journal_log_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_task_registry::config::init_task_registry_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_system_backup::config::init_system_backup_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_externalize_net::config::init_externalize_net_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_extension_manager_v2::config::init_extension_manager_v2_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_zerotier_embedded::config::init_zerotier_embedded_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    yh_internal_notify::config::init_notify_config(config_path)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}
pub async fn run_config_test(path: &str) -> Result<(), String> {
    let content = tokio::fs::read_to_string(path)
        .await
        .map_err(|e| format!("Read config failed for [{}]: {}", path, e))?;
    run_config_test_with_content(&content)
        .await
        .map(|_| ())
        .map_err(|errs| {
            let mut msg = format!("\n[Configuration Test Failed]: {}\n", path);
            for err in errs {
                if let Some(key) = &err.key {
                    use std::fmt::Write as _;
                    let _ = writeln!(
                        msg,
                        "  - {} ({}:{}): {}",
                        key, err.line, err.column, err.message
                    );
                } else {
                    use std::fmt::Write as _;
                    let _ = writeln!(msg, "  - ({}:{}): {}", err.line, err.column, err.message);
                }
            }
            msg
        })
}
#[derive(Debug, Serialize, Deserialize, Clone, utoipa::ToSchema)]
pub struct ConfigError {
    pub line: usize,
    pub column: usize,
    pub message: String,
    pub key: Option<String>,
}
fn extract_validation_key(message: &str) -> Option<String> {
    let remainder = message.strip_prefix('[')?;
    let (section, rest_with_bracket) = remainder.split_once(']')?;
    if section.is_empty() {
        return None;
    }
    let rest = rest_with_bracket.trim_start();
    let field_end = rest.find(' ').unwrap_or(rest.len());
    let field = rest
        .get(..field_end)
        .map_or("", |value| value)
        .trim()
        .trim_matches(|c: char| c == ',' || c == ':' || c == ';');
    if field.is_empty() {
        return None;
    }
    if field == "section" {
        return None;
    }
    if section == "root" {
        return Some(field.to_string());
    }
    Some(format!("{}.{}", section, field))
}
fn is_toml_key_assignment(line: &str, key: &str) -> bool {
    if line.is_empty() || line.starts_with('#') {
        return false;
    }
    let Some(eq_index) = line.find('=') else {
        return false;
    };
    let lhs = line.get(..eq_index).map_or("", |value| value).trim();
    lhs == key || lhs == format!("\"{}\"", key)
}
fn find_key_position(content: &str, key: &str) -> (usize, usize) {
    let parts: Vec<&str> = key.split('.').collect();
    if parts.len() >= 2 {
        let Some((field, section_parts)) = parts.split_last() else {
            return (1, 1);
        };
        let section = section_parts.join(".");
        let mut current_section = String::new();
        let mut matched_section_line: Option<usize> = None;
        for (index, raw_line) in content.lines().enumerate() {
            let line_no = index + 1;
            let trimmed = raw_line.trim();
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                let mut section_name = trimmed
                    .strip_prefix('[')
                    .and_then(|v| v.strip_suffix(']'))
                    .map_or("", |v| v);
                if section_name.starts_with('[') && section_name.ends_with(']') {
                    section_name = section_name
                        .strip_prefix('[')
                        .and_then(|v| v.strip_suffix(']'))
                        .map_or("", |v| v);
                }
                current_section = section_name.trim().to_string();
                if current_section == section {
                    matched_section_line = Some(line_no);
                }
                continue;
            }
            if current_section == section && is_toml_key_assignment(trimmed, field) {
                let col = if let Some(v) = raw_line.find(field) {
                    v + 1
                } else {
                    1
                };
                return (line_no, col);
            }
        }
        if let Some(section_line) = matched_section_line {
            return (section_line, 1);
        }
    }
    let fallback_key = if let Some(v) = parts.last().copied() {
        v
    } else {
        key
    };
    for (index, raw_line) in content.lines().enumerate() {
        let trimmed = raw_line.trim();
        if is_toml_key_assignment(trimmed, fallback_key) {
            let col = if let Some(v) = raw_line.find(fallback_key) {
                v + 1
            } else {
                1
            };
            return (index + 1, col);
        }
    }
    (1, 1)
}
pub async fn validate_full_config_content(
    content: &str,
) -> Result<FullAppConfig, Vec<ConfigError>> {
    let mut errors = Vec::new();

    let mut toml_value: toml::Value = match toml::from_str(content) {
        Ok(v) => v,
        Err(e) => {
            let msg = e.to_string();
            let mut ln = 1;
            if let Some(line_idx) = msg.find("at line ") {
                let part = msg.get(line_idx + 8..).map_or("", |value| value);
                if let Some(parsed_line) = part
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.trim_matches(',').parse::<usize>().ok())
                {
                    ln = parsed_line;
                }
            }
            errors.push(ConfigError {
                line: ln,
                column: 1,
                message: format!("TOML Parse Error: {}", e),
                key: None,
            });
            return Err(errors);
        }
    };

    yh_config_infra::utils::expand_runtime_dir_placeholders(&mut toml_value);

    let parsed: FullAppConfig = match toml_value.try_into() {
        Ok(p) => p,
        Err(e) => {
            errors.push(ConfigError {
                line: 1,
                column: 1,
                message: format!("TOML Parse Error: {}", e),
                key: None,
            });
            return Err(errors);
        }
    };
    let biz_errors = parsed.validate_to_list().await;
    let mut all_errors = biz_errors;
    all_errors.extend(check_external_dependency_preflight(&parsed).await);

    for err_msg in all_errors {
        let key = extract_validation_key(&err_msg);
        let (line, column) = match &key {
            Some(k) => find_key_position(content, k),
            None => (1, 1),
        };
        errors.push(ConfigError {
            line,
            column,
            message: err_msg,
            key,
        });
    }
    if !errors.is_empty() {
        Err(errors)
    } else {
        Ok(parsed)
    }
}

async fn probe_executable(exe: &str, args: &[&str]) -> Result<(), String> {
    let exe = exe.trim();
    if exe.is_empty() {
        return Err("executable path is empty".to_string());
    }
    let mut cmd = tokio::process::Command::new(exe);
    cmd.args(args);
    let out = tokio::time::timeout(std::time::Duration::from_secs(3), cmd.output()).await;
    match out {
        Err(_) => Err(format!("executable probe timeout: {} {:?}", exe, args)),
        Ok(Err(e)) => Err(format!("failed to start executable: {} ({})", exe, e)),
        Ok(Ok(output)) => {
            if output.status.success() {
                Ok(())
            } else {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let stdout = String::from_utf8_lossy(&output.stdout);
                let msg = stderr
                    .lines()
                    .chain(stdout.lines())
                    .map(str::trim)
                    .find(|s| !s.is_empty())
                    .unwrap_or("process exited with non-zero status");
                Err(format!(
                    "executable returned non-zero status: {}: {}",
                    exe, msg
                ))
            }
        }
    }
}

async fn check_external_dependency_preflight(cfg: &FullAppConfig) -> Vec<String> {
    let mut errors = Vec::new();


    if let Some(fc) = &cfg.vfs_storage_hub.file_compress
        && fc.enable == Some(true)
    {
        let exe_7z = fc.exe_7zip_path.as_deref().unwrap_or("").trim();
        if !exe_7z.is_empty()
            && let Err(e) = probe_executable(exe_7z, &["--help"]).await
        {
            errors.push(format!(
                "[vfs_storage_hub] file_compress.exe_7zip_path 7z executable unavailable: {}",
                e
            ));
        }
    }

    let thumb_tools = cfg
        .vfs_storage_hub
        .thumbnail
        .as_ref()
        .and_then(|thumb| thumb.tools.as_ref());
    let ffmpeg = cfg
        .vfs_storage_hub
        .external_tools
        .as_ref()
        .and_then(|value| value.ffmpeg_path.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            thumb_tools
                .and_then(|tools| tools.ffmpeg_path.as_deref())
                .map(str::trim)
                .filter(|value| !value.is_empty())
        })
        .unwrap_or("");


    if let Some(thumb) = &cfg.vfs_storage_hub.thumbnail
        && thumb.enabled == Some(true)
    {
        let Some(tools) = &thumb.tools else {
            errors.push("[vfs_storage_hub] thumbnail.tools is required (section)".to_string());
            return errors;
        };
        let vips = tools.vips_path.as_deref().unwrap_or("").trim();
        let magick = tools.imagemagick_path.as_deref().unwrap_or("").trim();
        let libreoffice = tools.libreoffice_path.as_deref().unwrap_or("").trim();
        let image_backend = thumb
            .image
            .as_ref()
            .and_then(|value| value.backend.as_deref())
            .map(str::trim)
            .unwrap_or("builtin");
        let image_uses_external_backend = image_backend.eq_ignore_ascii_case("external");
        let video_backend_requires_ffmpeg = !cfg!(any(target_os = "android", target_os = "ios"));

        let image_on = thumb
            .image
            .as_ref()
            .and_then(|value| value.enabled)
            .unwrap_or(false);
        let pdf_on = thumb
            .pdf
            .as_ref()
            .and_then(|value| value.enabled)
            .unwrap_or(false);
        let text_on = thumb
            .text
            .as_ref()
            .and_then(|value| value.enabled)
            .unwrap_or(false);
        let video_on = thumb
            .video
            .as_ref()
            .and_then(|value| value.enabled)
            .unwrap_or(false);
        let office_on = thumb
            .office
            .as_ref()
            .and_then(|value| value.enabled)
            .unwrap_or(false);
        let model3d_on = thumb
            .model3d
            .as_ref()
            .and_then(|value| value.enabled)
            .unwrap_or(false);
        let blender = tools.blender_path.as_deref().unwrap_or("").trim();

        let image_raster_needed = image_on && image_uses_external_backend;
        let raster_needed = image_raster_needed || pdf_on || office_on;
        if raster_needed {

            if vips.is_empty() && magick.is_empty() {
                errors.push(
                    "[vfs_storage_hub] thumbnail.tools.vips_path or thumbnail.tools.imagemagick_path is required for enabled thumbnail types"
                        .to_string(),
                );
            }
            if !vips.is_empty()
                && let Err(e) = probe_executable(vips, &["--version"]).await
            {
                errors.push(format!(
                    "[vfs_storage_hub] thumbnail.tools.vips_path vips executable unavailable: {}",
                    e
                ));
            }
            if !magick.is_empty()
                && let Err(e) = probe_executable(magick, &["-version"]).await
            {
                errors.push(format!(
                    "[vfs_storage_hub] thumbnail.tools.imagemagick_path imagemagick executable unavailable: {}",
                    e
                ));
            }
        }
        if text_on {
            if magick.is_empty() {
                errors.push(
                    "[vfs_storage_hub] thumbnail.tools.imagemagick_path is required for text thumbnails"
                        .to_string(),
                );
            } else if let Err(e) = probe_executable(magick, &["-version"]).await {
                errors.push(format!(
                    "[vfs_storage_hub] thumbnail.tools.imagemagick_path imagemagick executable unavailable: {}",
                    e
                ));
            }
        }
        if video_on && video_backend_requires_ffmpeg {
            if ffmpeg.is_empty() {
                errors.push(
                    "[vfs_storage_hub] external_tools.ffmpeg_path is required for video thumbnails"
                        .to_string(),
                );
            } else if let Err(e) = probe_executable(ffmpeg, &["-version"]).await {
                errors.push(format!(
                    "[vfs_storage_hub] external_tools.ffmpeg_path ffmpeg executable unavailable: {}",
                    e
                ));
            }
        }
        if office_on {
            if libreoffice.is_empty() {
                errors.push(
                    "[vfs_storage_hub] thumbnail.tools.libreoffice_path is required for office thumbnails"
                        .to_string(),
                );
            } else if let Err(e) = probe_executable(libreoffice, &["--version"]).await {
                errors.push(format!(
                    "[vfs_storage_hub] thumbnail.tools.libreoffice_path libreoffice executable unavailable: {}",
                    e
                ));
            }
        }
        if model3d_on {
            if blender.is_empty() {
                errors.push(
                    "[vfs_storage_hub] thumbnail.tools.blender_path is required for 3D model thumbnails"
                        .to_string(),
                );
            } else if let Err(e) = probe_executable(blender, &["--version"]).await {
                errors.push(format!(
                    "[vfs_storage_hub] thumbnail.tools.blender_path blender executable unavailable: {}",
                    e
                ));
            }
        }
    }

    let media_on = cfg
        .vfs_storage_hub
        .media_transcoding
        .as_ref()
        .and_then(|value| value.enabled)
        .unwrap_or(false);
    let media_video_on = cfg
        .vfs_storage_hub
        .media_transcoding
        .as_ref()
        .and_then(|value| value.video.as_ref())
        .and_then(|value| value.enabled)
        .unwrap_or(false);
    if media_on && media_video_on {
        if ffmpeg.is_empty() {
            errors.push(
                "[vfs_storage_hub] external_tools.ffmpeg_path is required for media transcoding"
                    .to_string(),
            );
        } else if let Err(e) = probe_executable(ffmpeg, &["-version"]).await {
            errors.push(format!(
                "[vfs_storage_hub] external_tools.ffmpeg_path ffmpeg executable unavailable for media transcoding: {}",
                e
            ));
        }
    }

    errors
}
pub async fn run_config_test_with_content(content: &str) -> Result<(), Vec<ConfigError>> {
    validate_full_config_content(content).await.map(|_| ())
}
pub async fn apply_all_configs(parsed: FullAppConfig, _raw_content: &str) -> Result<(), String> {
    let FullAppConfig {
        log,
        server,
        branding,
        memory_allocator,
        frontend,
        system,
        database,
        user_center,
        outbound_pusher,
        fast_kv_storage_hub,
        journal_log,
        safeaccess_guard,
        captcha_code,
        middleware,
        vfs_storage_hub,
        file_manager_api,
        external_apps,
        file_manager_ftp,
        file_manager_sftp,
        file_manager_webdav,
        file_manager_s3,
        internal_notify,
        task_registry,
        system_backup,
        externalize_net,
        extension_manager_v2,
        zerotier_embedded,
        ..
    } = parsed;

    if let Some(m) = yh_config_infra::core_crate_config::get_core_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(yh_config_infra::core_crate_config::AppConfig {
            server,
            branding,
            memory_allocator,
            frontend,
        });
    }
    if let Some(m) = yh_system::config::get_system_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        let temp_dir = system.get_temp_dir().to_string();
        *guard = Arc::new(yh_system::config::SystemAppConfig { system });
        let _ = yh_config_infra::utils::set_temp_dir(&temp_dir);
    }
    if let Some(m) = yh_database::config::get_database_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(yh_database::config::DatabaseAppConfig { database });
    }
    if let Some(m) = yh_user_center::config::get_user_center_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(yh_user_center::config::UserManagerAppConfig { user_center });
    }
    if let Some(m) = yh_outbound_pusher::config::get_outbound_pusher_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(yh_outbound_pusher::config::OutboundPusherAppConfig { outbound_pusher });
    }
    if let Some(m) = yh_fast_kv_storage_hub::config::get_fast_kv_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(yh_fast_kv_storage_hub::config::FastKvAppConfig {
            fast_kv_storage_hub,
        });
    }
    if let Some(m) = yh_filemanager_vfs_storage_hub::get_vfs_hub_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(
            yh_filemanager_vfs_storage_hub::config::VfsStorageHubAppConfig { vfs_storage_hub },
        );
    }
    if let Some(m) = yh_file_manager_serv_api::config::get_file_manager_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(yh_file_manager_serv_api::config::FileManagerAppConfig {
            file_manager_api,
            external_apps,
        });
    }
    if let Some(m) = yh_api_middlewares::config::get_middleware_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(yh_api_middlewares::config::MiddlewareAppConfig { middleware });
    }
    if let Some(m) = yh_file_manager_serv_ftp::get_ftp_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(yh_file_manager_serv_ftp::config::FtpAppConfig { file_manager_ftp });
    }
    if let Some(m) = yh_file_manager_serv_sftp::get_sftp_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(yh_file_manager_serv_sftp::config::SftpAppConfig { file_manager_sftp });
    }
    if let Some(m) = yh_file_manager_serv_s3::get_s3_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(yh_file_manager_serv_s3::config::S3AppConfig { file_manager_s3 });
    }
    if let Some(m) = yh_file_manager_serv_webdav::get_webdav_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(yh_file_manager_serv_webdav::config::WebDavAppConfig {
            file_manager_webdav,
        });
    }
    if let Some(m) = yh_captcha_code::config::get_captcha_code_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(yh_captcha_code::config::CaptchaCodeAppConfig { captcha_code });
    }
    if let Some(m) = yh_safeaccess_guard::config::get_safeaccess_guard_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard =
            Arc::new(yh_safeaccess_guard::config::SafeAccessGuardAppConfig { safeaccess_guard });
    }
    if let Some(m) = yh_internal_notify::config::get_notify_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(yh_internal_notify::config::NotifyAppConfig { internal_notify });
    }
    if let Some(m) = yh_system_backup::config::get_system_backup_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(yh_system_backup::config::SystemBackupAppConfig { system_backup });
    }
    if let Some(m) = yh_externalize_net::config::get_externalize_net_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(yh_externalize_net::config::ExternalizeNetAppConfig {
            externalize_net: externalize_net.clone(),
        });
    }
    if let Some(m) = yh_extension_manager_v2::config::get_extension_manager_v2_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard = Arc::new(
            yh_extension_manager_v2::config::ExtensionManagerV2AppConfig {
                extension_manager_v2,
            },
        );
    }
    if let Some(m) = yh_zerotier_embedded::config::get_zerotier_embedded_config_manager() {
        let arc = m.get_config_arc();
        let mut guard = arc.write().await;
        *guard =
            Arc::new(yh_zerotier_embedded::config::ZeroTierEmbeddedAppConfig { zerotier_embedded });
    }
    let _ = yh_captcha_code::config::update_captcha_code_cached_key().await;
    let _ = yh_task_registry::config::update_task_registry_config(task_registry).await;
    let _ = yh_journal_log::config::update_config(journal_log).await;
    yh_console_log::init_full(log);
    Ok(())
}

fn format_config_errors(errors: Vec<ConfigError>) -> String {
    let mut msg = String::from("Validation failed:\n");
    for err in errors {
        if let Some(key) = err.key {
            msg.push_str(&format!(
                "  - {} ({}:{}): {}\n",
                key, err.line, err.column, err.message
            ));
        } else {
            msg.push_str(&format!(
                "  - ({}:{}): {}\n",
                err.line, err.column, err.message
            ));
        }
    }
    msg
}

pub struct ConfigSaveManager {
    config_path: Arc<str>,
    reload_lock: Arc<Mutex<()>>,
}
pub static CONFIG_SAVE_MANAGER: OnceCell<Arc<ConfigSaveManager>> = OnceCell::new();
pub fn init_config_save_manager(config_path: &str) -> Result<(), String> {
    if CONFIG_SAVE_MANAGER.get().is_some() {
        return Ok(());
    }
    let manager = Arc::new(ConfigSaveManager {
        config_path: Arc::from(config_path),
        reload_lock: Arc::new(Mutex::new(())),
    });
    CONFIG_SAVE_MANAGER
        .set(manager)
        .map_err(|_| "Already initialized".to_string())
}
pub fn get_config_save_manager() -> Option<Arc<ConfigSaveManager>> {
    CONFIG_SAVE_MANAGER.get().cloned()
}
impl ConfigSaveManager {
    pub fn new(config_path: &str) -> Self {
        Self {
            config_path: Arc::from(config_path),
            reload_lock: Arc::new(Mutex::new(())),
        }
    }

    pub async fn test(&self) -> Result<(), String> {
        let _guard = self.reload_lock.lock().await;
        run_config_test(&self.config_path).await
    }
    pub async fn reload(&self) -> Result<(), String> {
        Err(
            "Runtime config reload is disabled. Restart the backend after updating configuration."
                .to_string(),
        )
    }
    pub async fn save_config(&self, content: &str) -> Result<(), String> {
        let _guard = self.reload_lock.lock().await;
        match validate_full_config_content(content).await {
            Ok(_) => {}
            Err(errs) => {
                return Err(format_config_errors(errs));
            }
        }
        if tokio::fs::metadata(self.config_path.as_ref()).await.is_ok() {
            let backup_path = format!(
                "{}.{}",
                self.config_path,
                chrono::Local::now().format("%Y%m%d%H%M%S%3f")
            );
            if let Err(e) = tokio::fs::copy(self.config_path.as_ref(), &backup_path).await {
                yh_console_log::yhlog("warn", &format!("Config backup failed: {}", e));
            } else {
                yh_console_log::yhlog("info", &format!("Config backup created: {}", backup_path));
            }
        }
        let tmp_path = format!("{}.tmp", self.config_path);
        tokio::fs::write(&tmp_path, &content)
            .await
            .map_err(|e| format!("Write temporary file failed: {}", e))?;
        if let Err(e) = tokio::fs::rename(&tmp_path, self.config_path.as_ref()).await {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(format!("Replace config file failed: {}", e));
        }
        yh_console_log::yhlog(
            "info",
            &format!("Config file updated: {}", self.config_path),
        );
        Ok(())
    }
}
pub fn export_full_example_config() -> String {
    fn patch_exported_example_config(raw: &str) -> Result<String, String> {
        let config = yh_system_backup::config::apply_default_include_tables_to_example_config(raw)?;
        remove_mutually_exclusive_seek_seconds_from_example_config(&config)
    }

    match BaseConfigManager::<FullAppConfig>::export_example_config()
        .and_then(|config| patch_exported_example_config(&config))
    {
        Ok(config) => config,
        Err(e) => format!("# Error: {}", e),
    }
}


fn remove_mutually_exclusive_seek_seconds_from_example_config(
    config: &str,
) -> Result<String, String> {
    use toml_edit::{DocumentMut, Item, Table, Value};
    let mut doc: DocumentMut = config
        .parse()
        .map_err(|e| format!("Failed to parse exported config as TOML: {}", e))?;

    fn remove_seek_seconds_from_table(table: &mut Table) {
        table.remove("seek_seconds");
        for (_, item) in table.iter_mut() {
            match item {
                Item::Table(inner) => {
                    remove_seek_seconds_from_table(inner);
                }
                Item::Value(Value::InlineTable(inner)) => {
                    remove_seek_seconds_from_inline_table(inner);
                }
                Item::ArrayOfTables(arr) => {
                    for inner in arr.iter_mut() {
                        remove_seek_seconds_from_table(inner);
                    }
                }
                Item::Value(Value::Array(arr)) => {
                    for val in arr.iter_mut() {
                        if let Value::InlineTable(inner) = val {
                            remove_seek_seconds_from_inline_table(inner);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn remove_seek_seconds_from_inline_table(table: &mut toml_edit::InlineTable) {
        table.remove("seek_seconds");
        for (_, item) in table.iter_mut() {
            match item {
                Value::InlineTable(inner) => {
                    remove_seek_seconds_from_inline_table(inner);
                }
                Value::Array(arr) => {
                    for val in arr.iter_mut() {
                        if let Value::InlineTable(inner) = val {
                            remove_seek_seconds_from_inline_table(inner);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    remove_seek_seconds_from_table(doc.as_table_mut());
    Ok(doc.to_string())
}
pub fn get_all_config_metadata() -> Vec<yh_config_infra::traits::ConfigMetadata> {
    use yh_config_infra::traits::ConfigDocTrait;
    FullAppConfig::get_config_metadata()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_dummy_full_config() -> FullAppConfig {
        let is_mobile_runtime = cfg!(any(target_os = "android", target_os = "ios"));
        FullAppConfig {
            log: yh_console_log::LogConfig {
                log_level: Some("info".into()),
                enable_file_log: Some(false),
                log_file: None,
                log_max_size: Some(10485760),
                log_max_files: Some(10),
                log_compress: Some(true),
                enable_async: Some(false),
                log_template: Some("{level} {message}".into()),
            },
            server: yh_config_infra::core_crate_config::ServerConfig {
                main_ip: "0.0.0.0".into(),
                main_port: 8080,
            },
            branding: yh_config_infra::core_crate_config::BrandingConfig::default(),
            memory_allocator: yh_config_infra::core_crate_config::MemoryAllocatorConfig {
                policy: "auto".into(),
                profile: "balanced".into(),
                background_thread: None,
                dirty_decay_ms: None,
                muzzy_decay_ms: None,
                arena_max: None,
                enable_large_os_pages: None,
                eager_commit: None,
                purge_delay_ms: None,
            },
            frontend: yh_config_infra::core_crate_config::FrontendConfig {
                jsdelivr_mirror_base: "https://cdn.jsdelivr.net".into(),
                default_login_route: "mod=file-manager&page=files".into(),
            },
            system: yh_system::config::SystemConfig {
                temp_dir: Some("{RUNTIMEDIR}/tmp".into()),
            },
            database: yh_database::config::DatabaseConfig {
                db_type: Some(yh_database::config::DatabaseType::Sqlite),
                health_check_timeout_seconds: Some(5),
                slow_query_threshold_ms: Some(1000),
                connection_leak_threshold: Some(10),
                sqlite_config: Some(yh_database::config::SqliteConfig {
                    database_dsn: Some("sqlite://:memory:".into()),
                    wal_mode: Some(true),
                    busy_timeout: Some(5000),
                    cache_size: Some(2000),
                    temp_store: Some(2),
                    mmap_size: Some(0),
                    page_size: Some(4096),
                    synchronous: Some(1),
                    auto_vacuum: Some(0),
                    max_connections: Some(10),
                    max_connections_low_memory: Some(5),
                    max_connections_throughput: Some(50),
                    min_connections: Some(1),
                    connect_timeout: Some(30),
                    idle_timeout: Some(600),
                    max_lifetime: Some(1800),
                    locking_mode: Some(yh_database::config::SqliteLockingMode::Normal),
                    shared_cache: Some(false),
                }),
                postgres_config: None,
            },
            user_center: yh_user_center::config::UserManagerConfig {
                default_role_id: Some(100),
                max_devices: Some(5),
                blacklist_cache_ttl: Some(86400),
                jwt_header: Some("Authorization".into()),
                token_prefix: Some("Bearer".into()),
                access_token_secret: Some("CHANGE_ME_TO_A_SECURE_STRING_32_BYTES".into()),
                refresh_token_secret: Some("CHANGE_ME_TO_A_SECURE_STRING_32_BYTES".into()),
                access_token_expires_in: Some(3600),
                refresh_token_expires_in: Some(604800),
                enable_registration: Some(true),
                enable_username_registration: Some(true),
                enable_email_registration: Some(false),
                enable_phone_registration: Some(false),
                enable_mobile_auth: Some(false),
                enable_email_auth: Some(false),
                passwd_type: Some(2),
                passwd_auto_upgrade: Some(true),
                passwd_argon2_mem: Some(65536),
                passwd_argon2_t: Some(3),
                passwd_argon2_p: Some(1),
                passwd_bcrypt_cost: Some(10),
                passwd_sha256_iterations: Some(100000),
            },
            outbound_pusher: yh_outbound_pusher::config::OutboundPusherConfig {
                email: yh_outbound_pusher::config::OutboundEmailConfig {
                    enabled: Some(false),
                    from_name: Some("FileUni".into()),
                    from_address: Some("no-reply@example.com".into()),
                    reply_to_address: Some("support@example.com".into()),
                    subject_prefix: Some("[FileUni]".into()),
                    smtp_host: Some("smtp.example.com".into()),
                    smtp_port: Some(465),
                    smtp_security: Some("ssl_tls".into()),
                    smtp_username: Some("no-reply@example.com".into()),
                    smtp_password: Some("CHANGE_ME_SMTP_PASSWORD".into()),
                    connect_timeout_secs: Some(15),
                },
                sms_webhook: yh_outbound_pusher::config::OutboundSmsWebhookConfig {
                    enabled: Some(false),
                    url: Some("https://example.com/fileuni/sms".into()),
                    enable_auth_header: Some(false),
                    auth_header_name: Some("Authorization".into()),
                    auth_header_value: Some("Bearer CHANGE_ME_WEBHOOK_TOKEN".into()),
                    enable_signature: Some(false),
                    signature_header: Some("X-FileUni-Signature".into()),
                    signature_secret: Some("CHANGE_ME_WEBHOOK_SECRET".into()),
                    connect_timeout_secs: Some(10),
                },
            },
            fast_kv_storage_hub: yh_fast_kv_storage_hub::config::FastKvConfig {
                kv_type: Some(yh_fast_kv_storage_hub::config::KvType::DashMap),
                redis_url: None,
                key_prefix: Some("test:".into()),
                dashmap_mem_max_bytes: Some(1048576),
                dashmap_mem_max_bytes_low_memory: Some(524288),
                dashmap_mem_max_bytes_throughput: Some(2097152),
                dashmap_mem_upper_limit_ratio: Some(1.0),
                default_ttl: Some(3600),
                condition_ttl: Some(300),
                dashmap_indexed_prefixes: Some(Vec::<Arc<str>>::new().into()),
            },
            journal_log: yh_journal_log::config::JournalLogConfig {
                log_retention_days: Some(30),
                batch_size: Some(100),
                batch_size_low_memory: Some(20),
                batch_size_throughput: Some(500),
                flush_interval_ms: Some(1000),
                queue_capacity_multiplier: Some(2),
            },
            safeaccess_guard: yh_safeaccess_guard::config::SafeAccessGuardConfig {
                enable_risk_assessment: Some(true),
                record_access_history: Some(true),
                auto_block_threshold: Some(100),
                history_retention_secs: Some(86400),
                cleanup_interval_secs: Some(3600),
                bloom_filter_fp_rate: Some(0.01),
                bloom_filter_capacity: Some(1000000),
                ip_block_duration_secs: Some(3600),
                brute_force_threshold: Some(10),
                brute_force_lockout_secs: Some(1800),
                captcha_threshold: Some(3),
                fail_counter_ttl_secs: Some(3600),
                alert_threshold: Some(5),
            },
            captcha_code: yh_captcha_code::config::CaptchaCodeConfig {
                captcha_provider: Some("builtin".into()),
                code_length: Some(4),
                expires_in: Some(300),
                difficulty_easy: Some(yh_captcha_code::config::CaptchaDifficultySettings {
                    code_length: 4,
                    interference_noise: 0.1,
                    interference_dots: 10,
                    interference_wave: 0.5,
                }),
                difficulty_medium: Some(yh_captcha_code::config::CaptchaDifficultySettings {
                    code_length: 6,
                    interference_noise: 0.3,
                    interference_dots: 50,
                    interference_wave: 1.0,
                }),
                difficulty_hard: Some(yh_captcha_code::config::CaptchaDifficultySettings {
                    code_length: 8,
                    interference_noise: 0.5,
                    interference_dots: 100,
                    interference_wave: 2.0,
                }),
                secret_key: Some("VERY_SECURE_SECRET_KEY_32_BYTES_LONG".into()),
                limit_target: Some(yh_captcha_code::config::RateLimitSettings {
                    cooldown: 60,
                    max_requests: 5,
                }),
                limit_ip: Some(yh_captcha_code::config::RateLimitSettings {
                    cooldown: 60,
                    max_requests: 10,
                }),
                limit_client: Some(yh_captcha_code::config::RateLimitSettings {
                    cooldown: 60,
                    max_requests: 15,
                }),
                limit_user: Some(yh_captcha_code::config::RateLimitSettings {
                    cooldown: 60,
                    max_requests: 20,
                }),
                max_verification_failures: Some(5),
                max_verification_failures_ip: Some(30),
                verification_failure_cooldown: Some(300),
                max_requests_global_hour: Some(10000),
                ip_blacklist_threshold: Some(50),
                ip_high_risk_threshold: Some(30),
                user_id_blacklist_threshold: Some(20),
                user_id_high_risk_threshold: Some(10),
                client_id_blacklist_threshold: Some(30),
                client_id_high_risk_threshold: Some(15),
                target_blacklist_threshold: Some(25),
                target_high_risk_threshold: Some(12),
                suspicious_targets_threshold: Some(5),
                ip_blacklist_duration: Some(86400),
                graphic_cache_size: Some(100),
                graphic_cache_size_low_memory: Some(20),
                graphic_cache_size_throughput: Some(300),
                graphic_gen_concurrency: Some(4),
                max_gen_concurrency: Some(8),
                token_decrypt_timeout_ms: Some(100),
                pool_check_interval_secs: Some(1),
                sliding_window_buckets: Some(6),
                max_batch_size: Some(20),
                emergency_fill_multiplier: Some(2),
                char_pool_graphic: Some("ABC".into()),
                char_pool_text: Some("123".into()),
                max_attempts_graphic: Some(3),
                resend_cooldown: Some(60),
                cf_turnstile: None,
            },
            middleware: yh_api_middlewares::config::MiddlewareConfig {
                context: yh_api_middlewares::config::ContextConfig {
                    request_id_header: Some("x-rid".into()),
                    getip_headers: Some("x-ip".into()),
                },
                cors: yh_api_middlewares::config::CorsConfig {
                    allowed_origin: Some("*".into()),
                    allowed_methods: Some("GET".into()),
                    allowed_headers: Some("Content-Type".into()),
                    allow_credentials: Some(false),
                },
                ip_rate_limit: yh_api_middlewares::config::RateLimitConfig {
                    window_secs: Some(60),
                    max_requests: Some(100),
                },
                brute_force: yh_api_middlewares::config::BruteForceConfig {
                    enabled: Some(true),
                    max_failures_per_user_ip: Some(5),
                    max_failures_per_ip_global: Some(20),
                    lockout_secs: Some(300),
                    enable_exponential_backoff: Some(true),
                },
                client_id_rate_limit: yh_api_middlewares::config::ClientIdRateLimitConfig {
                    window_secs: Some(60),
                    max_requests: Some(150),
                    client_id_header: Some("x-cid".into()),
                    client_id_cookie: Some("cid".into()),
                    client_id_blacklist_enabled: Some(false),
                    max_cid: Some(500),
                },
                user_id_rate_limit: yh_api_middlewares::config::UserIdRateLimitConfig {
                    window_secs: Some(60),
                    max_requests: Some(200),
                    user_id_blacklist_enabled: Some(false),
                    max_userid: Some(100),
                },
                base_auth: yh_api_middlewares::config::BaseAuthConfig {
                    username: Some("admin".into()),
                    password: Some("password123".into()),
                    openapi_json_enable_baseauth: Some(true),
                },
            },
            vfs_storage_hub: yh_filemanager_vfs_storage_hub::config::VfsStorageHubConfig {
                connectors: Some(vec![]),
                pools: Some(vec![]),
                policies: Some(vec![]),
                default_pool: Some("default".into()),
                temp_file: Some(yh_filemanager_vfs_storage_hub::config::VfsTempFileConfig {
                    dir: Some("/tmp".into()),
                    max_age: Some(3600),
                }),
                external_tools: Some(
                    yh_filemanager_vfs_storage_hub::config::VfsExternalToolConfig {
                        ffmpeg_path: Some(if is_mobile_runtime { "" } else { "ffmpeg" }.into()),
                    },
                ),
                read_cache: Some(yh_filemanager_vfs_storage_hub::config::VfsReadCacheConfig {
                    enable: Some(false),
                    backend: Some("memory".into()),
                    local_dir: Some("{RUNTIMEDIR}/cache/vfs-read".into()),
                    capacity_bytes: Some(268435456),
                    max_file_size_bytes: Some(1048576),
                    cache_thumbnail_paths: Some(false),
                    skip_extensions: Some(vec![]),
                    ttl_secs: Some(1800),
                }),
                write_cache: Some(
                    yh_filemanager_vfs_storage_hub::config::VfsWriteCacheConfig {
                        enable: Some(false),
                        backend: Some("memory".into()),
                        local_dir: Some("{RUNTIMEDIR}/cache/vfs-write".into()),
                        capacity_bytes: Some(268435456),
                        max_file_size_bytes: Some(262144),
                        cache_thumbnail_paths: Some(false),
                        skip_extensions: Some(vec![]),
                        flush_concurrency: Some(2),
                        flush_interval_ms: Some(20),
                        flush_deadline_secs: Some(300),
                        abnormal_spill_dir: Some("{RUNTIMEDIR}/cache/vfs-write-abnormal".into()),
                    },
                ),
                batch_operation: Some(
                    yh_filemanager_vfs_storage_hub::config::VfsBatchOperationConfig {
                        timeout_secs: Some(86400),
                        max_concurrent_tasks: Some(3),
                        max_concurrent_tasks_low_memory: Some(1),
                        max_concurrent_tasks_throughput: Some(6),
                        wal_min_size_bytes: Some(1024),
                        wal_skip_temp_path: Some(true),
                    },
                ),
                file_compress: Some(
                    yh_filemanager_vfs_storage_hub::config::VfsFileCompressConfig {
                        enable: Some(false),
                        exe_7zip_path: Some("7z".into()),
                        default_compression_format: Some("zip".into()),
                        process_manager_max_concurrency: Some(2),
                        process_manager_max_concurrency_low_memory: Some(1),
                        process_manager_max_concurrency_throughput: Some(4),
                        max_cpu_threads: Some(2),
                        max_cpu_threads_low_memory: Some(1),
                        max_cpu_threads_throughput: Some(4),
                        compression_max_level: Some(5),
                        timeout_secs: Some(3600),
                        max_extract_size_gb: Some(10),
                        max_compress_items: Some(100),
                        max_compress_total_size_mb: Some(1024),
                        max_compress_output_size_mb: Some(1024),
                        max_decompress_archive_size_mb: Some(1024),
                        decompression_formats: Some(vec![]),
                        enable_archive_browser: Some(false),
                    },
                ),
                file_share: Some(yh_filemanager_vfs_storage_hub::config::VfsFileShareConfig {
                    enable: Some(true),
                    isdisable_seacher_engine: Some(true),
                    enable_user_direct_share: Some(true),
                    trash_retention_days: Some(30),
                }),
                file_index: Some(yh_filemanager_vfs_storage_hub::config::VfsFileIndexConfig {
                    vfs_sync_index_mode: Some(1),
                    max_concurrent_refresh: Some(5),
                    max_concurrent_refresh_low_memory: Some(1),
                    max_concurrent_refresh_throughput: Some(8),
                    max_files_per_refresh: Some(1000),
                    max_files_per_refresh_low_memory: Some(256),
                    max_files_per_refresh_throughput: Some(2048),
                    refresh_timeout: Some(300),
                    refresh_trigger_filename: Some(".refresh".into()),
                    enable_partition: Some(false),
                    partition_count: Some(10),
                    admin_consistency_check_batch_size: Some(100),
                    admin_consistency_check_timeout: Some(300),
                }),
                thumbnail: Some(yh_filemanager_vfs_storage_hub::config::VfsThumbnailConfig {
                    enabled: Some(true),
                    cache_mode: Some("user_root".into()),
                    allow_user_directory_mode_override: Some(true),
                    allow_user_show_hidden_thumbnail_dirs: Some(true),
                    default_show_thumbnail_directories: Some(false),
                    cache_dir: Some(".cache".into()),
                    thumb_size_px: Some(256),
                    thumb_format: Some("jpg".into()),
                    thumb_quality: Some(85),
                    tools: Some(
                        yh_filemanager_vfs_storage_hub::config::VfsThumbnailToolConfig {
                            vips_path: Some(if is_mobile_runtime { "" } else { "vips" }.into()),
                            imagemagick_path: Some(
                                if is_mobile_runtime { "" } else { "convert" }.into(),
                            ),
                            ffmpeg_path: None,
                            libreoffice_path: Some(
                                if is_mobile_runtime { "" } else { "soffice" }.into(),
                            ),
                            blender_path: Some(if is_mobile_runtime { "" } else { "blender" }.into()),
                        },
                    ),
                    image: Some(
                        yh_filemanager_vfs_storage_hub::config::VfsThumbnailImageConfig {
                            enabled: Some(true),
                            small_skip_mb: Some(1),
                            max_size_mb: Some(100),
                            imagemagick_max_mb: Some(20),
                            timeout_secs: Some(10),
                            backend: Some("builtin".into()),
                        },
                    ),
                    video: Some(
                        yh_filemanager_vfs_storage_hub::config::VfsThumbnailVideoConfig {
                            enabled: Some(false),
                            max_size_mb: Some(500),
                            imagemagick_max_mb: Some(0),
                            timeout_secs: Some(30),
                            seek_mode: Some("auto".into()),
                            seek_seconds: Some(3),
                            seek_ratio: Some(0.3),
                        },
                    ),
                    pdf: Some(
                        yh_filemanager_vfs_storage_hub::config::VfsThumbnailDocConfig {
                            enabled: Some(false),
                            max_size_mb: Some(100),
                            imagemagick_max_mb: Some(0),
                            timeout_secs: Some(20),
                            max_chars: Some(0),
                        },
                    ),
                    office: Some(
                        yh_filemanager_vfs_storage_hub::config::VfsThumbnailDocConfig {
                            enabled: Some(false),
                            max_size_mb: Some(100),
                            imagemagick_max_mb: Some(0),
                            timeout_secs: Some(60),
                            max_chars: Some(0),
                        },
                    ),
                    text: Some(
                        yh_filemanager_vfs_storage_hub::config::VfsThumbnailDocConfig {
                            enabled: Some(false),
                            max_size_mb: Some(10),
                            imagemagick_max_mb: Some(0),
                            timeout_secs: Some(5),
                            max_chars: Some(1000),
                        },
                    ),
                    model3d: Some(
                        yh_filemanager_vfs_storage_hub::config::VfsThumbnailDocConfig {
                            enabled: Some(false),
                            max_size_mb: Some(100),
                            imagemagick_max_mb: Some(0),
                            timeout_secs: Some(60),
                            max_chars: Some(0),
                        },
                    ),
                }),
                media_transcoding: Some(
                    yh_filemanager_vfs_storage_hub::config::VfsMediaTranscodingConfig {
                        enabled: Some(false),
                        cache_dir: Some("{RUNTIMEDIR}/cache/media-transcoding".into()),
                        cleanup_ttl_secs: Some(1800),
                        timeout_secs: Some(7200),
                        max_concurrent_tasks: Some(1),
                        max_concurrent_tasks_low_memory: Some(1),
                        max_concurrent_tasks_throughput: Some(2),
                        allow_software_fallback: Some(true),
                        video: Some(
                            yh_filemanager_vfs_storage_hub::config::VfsMediaTranscodingVideoConfig {
                                enabled: Some(true),
                                delivery: Some("hls".into()),
                                segment_duration_secs: Some(4),
                                video_codec: Some("h264".into()),
                                audio_codec: Some("aac".into()),
                                preset: Some("veryfast".into()),
                                crf: Some(23),
                                max_width: Some(1920),
                                max_height: Some(1080),
                                max_fps: Some(30),
                                audio_bitrate_kbps: Some(160),
                            },
                        ),
                        hardware: Some(
                            yh_filemanager_vfs_storage_hub::config::VfsMediaHardwareAccelerationConfig {
                                enabled: Some(false),
                                backend: Some(if is_mobile_runtime { "none" } else { "vaapi" }.into()),
                                device: Some(if is_mobile_runtime {
                                    "".into()
                                } else {
                                    "/dev/dri/renderD128".into()
                                }),
                                allow_fallback_to_software: Some(true),
                            },
                        ),
                    },
                ),
                protected_storage: Some(
                    yh_filemanager_vfs_storage_hub::config::VfsProtectedStorageConfig {
                        global_mode: Some("disabled".into()),
                        obfuscation: Some(
                            yh_filemanager_vfs_storage_hub::config::VfsProtectedStorageObfuscationConfig {
                                block_size_kib: Some(256),
                                prng: Some("xorshift".into()),
                                workers: Some(0),
                            },
                        ),
                        encrypt: Some(
                            yh_filemanager_vfs_storage_hub::config::VfsProtectedStorageEncryptConfig {
                                cipher: Some("aes-256-ctr".into()),
                                wrap_key: Some(
                                    "VERY_SECURE_PROTECTED_STORAGE_WRAP_KEY_32_BYTES".into(),
                                ),
                            },
                        ),
                    },
                ),
                maintenance: Some(
                    yh_filemanager_vfs_storage_hub::config::VfsMaintenanceConfig {
                        s3_multipart_cleanup_enabled: Some(true),
                        s3_multipart_grace_period_secs: Some(3600),
                    },
                ),
            },
            file_manager_api: yh_file_manager_serv_api::config::FileManagerApiConfig {
                file_download_token_key: Some("SECRET".into()),
                file_download_token_expire_minutes: Some(60),
                down_token_max_use: Some(100),
                enable_markdown_vditor: Some(true),
                webapi_upload_max_file_size: Some(1024),
                latex_preview: Some(yh_file_manager_serv_api::config::LatexPreviewConfig {
                    mode: Some("latexjs".into()),
                    enable_latexmk: Some(false),
                    enable_latexjs: Some(true),
                    enable_codemirror: Some(true),
                    latexmk_path: Some("latexmk".into()),
                    latexmk_timeout_secs: Some(60),
                    max_input_size_mb: Some(4),
                    max_output_size_mb: Some(10),
                    allow_shell_escape: Some(false),
                }),
                preview_size_limits: Some(yh_file_manager_serv_api::config::PreviewSizeLimits {
                    default_mb: Some(10),
                    text_mb: Some(5),
                    markdown_mb: Some(5),
                    pdf_mb: Some(50),
                    image_mb: Some(20),
                    tex_mb: Some(10),
                    office_mb: Some(50),
                }),
                search: Some(yh_file_manager_serv_api::config::SearchConfig {
                    rate_limit_window_secs: Some(60),
                    rate_limit_max_requests_per_user: Some(20),
                    min_keyword_chars: Some(2),
                    max_page_size: Some(100),
                    allow_auto_heal_on_empty: Some(true),
                    allow_auto_heal_on_root: Some(false),
                    auto_heal_only_first_page: Some(true),
                }),
            },
            external_apps: yh_file_manager_serv_api::config::ExternalAppsConfig {
                enabled: Some(false),
                wopi_enabled: Some(false),
                microsoft_viewer_enabled: Some(false),
                google_viewer_enabled: Some(false),
                wopi_discovery_url: Some("".into()),
                wopi_allowed_hosts: Some(vec![]),
            },
            file_manager_ftp: yh_file_manager_serv_ftp::config::FtpConfig {
                enabled: Some(false),
                host: Some("0.0.0.0".into()),
                port: Some(19021),
                passive_host: Some("127.0.0.1".into()),
                passive_bind_host: Some("0.0.0.0".into()),
                strict_active_ip_check: Some(true),
                passive_ports_start: Some(20000),
                passive_ports_end: Some(20100),
                greeting: Some("Hello".into()),
                max_connections: Some(100),
                idle_timeout: Some(600),
                transfer_timeout_secs: Some(86400),
            },
            file_manager_sftp: yh_file_manager_serv_sftp::config::SftpConfig {
                enabled: Some(false),
                server: Some("0.0.0.0".into()),
                port: Some(19022),
                host_key: Some("KEY".into()),
                host_key_type: Some("ed25519".into()),
                max_auth_attempts: Some(3),
                session_timeout: Some(3600),
                max_connections: Some(100),
                worker_threads: Some(4),
            },
            file_manager_webdav: yh_file_manager_serv_webdav::config::WebDavConfig {
                enabled: Some(false),
                path: Some("/dav".into()),
            },
            file_manager_s3: yh_file_manager_serv_s3::config::S3Config {
                enabled: Some(false),
                host: Some("0.0.0.0".into()),
                port: Some(19001),
                bucket_name: Some("user-data".into()),
                use_https: Some(false),
                session_timeout: Some(3600),
                max_connections: Some(100),
                enable_multipart_upload: Some(true),
                multipart_state_ttl_secs: Some(3600),
                max_object_size: Some(1024),
                default_storage_class: Some("Standard".into()),
            },
            internal_notify: yh_internal_notify::config::InternalNotifyConfig {
                unread_count_cache_ttl: Some(3600),
                retention_days: Some(90),
            },
            task_registry: yh_task_registry::config::TaskRegistryConfig {
                cache_ttl_cleanup: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("0 0 * * * *".into()),
                },
                process_timeout_check: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("0 */5 * * * *".into()),
                },
                temp_cleanup: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("0 0 * * * *".into()),
                },
                quota_calibration: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("0 0 0 * * *".into()),
                },
                file_index_sync: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("0 0 0 * * *".into()),
                },
                interrupted_task_checker: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("0 */10 * * * *".into()),
                },
                audit_log_pruning: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("0 0 0 * * *".into()),
                },
                s3_multipart_cleanup: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("0 0 * * * *".into()),
                },
                database_health_check: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("*/30 * * * * *".into()),
                },
                share_cleanup: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("0 0 0 * * *".into()),
                },
                bloom_filter_warmup: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("0 0 0 * * *".into()),
                },
                bloom_filter_warmup_tuning:
                    yh_task_registry::config::BloomFilterWarmupTuningConfig {
                        reserve_capacity: Some(1000000),
                        max_users_per_run: Some(100000),
                        yield_every_users: Some(100),
                        sleep_ms_per_yield: Some(2),
                    },
                quota_calibration_tuning:
                    yh_task_registry::config::SequentialTaskLoopTuningConfig {
                        max_users_per_run: Some(5000),
                        yield_every_users: Some(50),
                        sleep_ms_per_user: Some(10),
                    },
                file_index_sync_tuning: yh_task_registry::config::SequentialTaskLoopTuningConfig {
                    max_users_per_run: Some(2000),
                    yield_every_users: Some(20),
                    sleep_ms_per_user: Some(50),
                },
                domain_ddns_sync_check: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("0 */5 * * * *".into()),
                },
                domain_acme_renewal_check: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("0 0 0 * * *".into()),
                },
                trash_cleanup: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("0 0 0 * * *".into()),
                },
                notification_cleanup: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("0 0 0 * * *".into()),
                },
                task_cleanup: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("0 0 0 * * *".into()),
                },
                system_backup: yh_task_registry::config::TaskJobConfig {
                    enabled: Some(true),
                    cron_expression: Some("0 0 3 * * *".into()),
                },
                task_retention_days: Some(30),
            },
            system_backup: yh_system_backup::config::SystemBackupConfig {
                include_tables: Some(vec![]),
                config_files: Some(vec![]),
                include_dirs: Some(vec![]),
                exclude_patterns: Some(vec![]),
                local_backup_dir: Some("".into()),
                max_backup_size_mb: Some(1024),
                temp_dir: Some("".into()),
            },
            externalize_net: yh_externalize_net::config::ExternalizeNetConfig {
                enabled: Some(false),
                hosting_enabled: Some(false),
                automation_enabled: Some(false),
                admin_api_enabled: Some(true),
                refresh_interval_sec: Some(30),
                allow_insecure_tls: Some(false),
                request_timeout_sec: Some(15),
                webhook_timeout_sec: Some(10),
                allow_command_method: Some(false),
                command_allow_prefixes: Some(vec![]),
                dns_servers: Some(vec![]),
                acme_run_timeout_sec: Some(1800),
                acme_renew_before_days: Some(30),
                dns_propagation_wait_sec: Some(30),
                challenge_poll_interval_sec: Some(2),
                challenge_max_poll_count: Some(60),
                renew_jitter_max_sec: Some(480),
                renew_dynamic_ratio_divisor: Some(3),
                renew_short_lifetime_days: Some(10),
                renew_short_lifetime_divisor: Some(2),
                encryption_key: Some("KEY".into()),
            },
            extension_manager_v2: yh_extension_manager_v2::config::ExtensionManagerV2Config {
                enabled: Some(false),
                root_dir: Some("{RUNTIMEDIR}/plugins".into()),
                temp_dir: Some("{TEMPDIR}/extension".into()),
                market_request_timeout_sec: Some(30),
                market_catalog_url: Some("https://fileuni.com/plugins.json".into()),
                allow_sideload: Some(true),
                enable_wasm_runtime: Some(true),
                enable_process_runtime: Some(true),
                enable_docker_runtime: Some(false),
                docker_engine_command: Some("docker".into()),
            },
            zerotier_embedded: yh_zerotier_embedded::config::ZeroTierEmbeddedConfig {
                enabled: Some(false),
                admin_api_enabled: Some(true),
                network_id: Some("0000000000000000".into()),
                auto_join: Some(false),
                identity_public: Some("".into()),
                identity_secret: Some("".into()),
            },
        }
    }

    #[test]
    fn test_full_app_config_validate_to_list() -> Result<(), String> {
        let cfg = create_dummy_full_config();

        let rt = tokio::runtime::Runtime::new()
            .map_err(|e| format!("failed to create tokio runtime: {e}"))?;
        let _errors = rt.block_on(cfg.validate_to_list());
        Ok(())
    }

    #[test]
    fn test_get_all_config_metadata() {
        let metadata = get_all_config_metadata();
        assert!(!metadata.is_empty());
        assert!(metadata.iter().any(|m| m.key.contains("database")));
        assert!(metadata.iter().any(|m| m.key.contains("outbound_pusher")));
    }

    #[test]
    fn test_config_metadata_has_descriptions() {
        let metadata = get_all_config_metadata();
        for item in &metadata {
            assert!(
                !item.desc_zh.is_empty() || !item.desc_en.is_empty(),
                "Missing description for key: {}",
                item.key
            );
        }
    }

    #[test]
    fn test_export_example_config_is_valid_toml() {
        let config = export_full_example_config();
        let parsed: Result<toml::Value, _> = toml::from_str(&config);
        if let Err(err) = parsed {
            panic!("Generated config should be valid TOML: {err}");
        }
    }

    #[test]
    fn test_export_example_config_passes_business_validation() -> Result<(), String> {
        let config = export_full_example_config();
        let rt = tokio::runtime::Runtime::new()
            .map_err(|e| format!("failed to create tokio runtime: {e}"))?;
        let res = rt.block_on(run_config_test_with_content(&config));
        if let Err(errors) = res {
            let mut msg = String::from("exported example config should pass validation:\n");
            for err in errors {
                msg.push_str(&format!(
                    "  - ({}:{}): {}\n",
                    err.line, err.column, err.message
                ));
            }
            return Err(msg);
        }
        Ok(())
    }

    #[test]
    fn test_disabled_thumbnail_tool_features_skip_executable_probes() -> Result<(), String> {
        use toml_edit::{DocumentMut, value};

        let mut config: DocumentMut = export_full_example_config()
            .parse()
            .map_err(|e| format!("failed to parse exported config: {e}"))?;

        config["vfs_storage_hub"]["external_tools"]["ffmpeg_path"] = value("missing-ffmpeg");
        config["vfs_storage_hub"]["thumbnail"]["tools"]["vips_path"] = value("missing-vips");
        config["vfs_storage_hub"]["thumbnail"]["tools"]["imagemagick_path"] =
            value("missing-magick");
        config["vfs_storage_hub"]["thumbnail"]["tools"]["libreoffice_path"] =
            value("missing-soffice");
        config["vfs_storage_hub"]["thumbnail"]["tools"]["blender_path"] = value("missing-blender");
        config["vfs_storage_hub"]["thumbnail"]["enabled"] = value(true);
        config["vfs_storage_hub"]["thumbnail"]["image"]["enabled"] = value(true);
        config["vfs_storage_hub"]["thumbnail"]["image"]["backend"] = value("builtin");
        config["vfs_storage_hub"]["thumbnail"]["video"]["enabled"] = value(false);
        config["vfs_storage_hub"]["thumbnail"]["pdf"]["enabled"] = value(false);
        config["vfs_storage_hub"]["thumbnail"]["office"]["enabled"] = value(false);
        config["vfs_storage_hub"]["thumbnail"]["text"]["enabled"] = value(false);
        config["vfs_storage_hub"]["thumbnail"]["model3d"]["enabled"] = value(false);
        config["vfs_storage_hub"]["media_transcoding"]["enabled"] = value(false);
        config["vfs_storage_hub"]["media_transcoding"]["video"]["enabled"] = value(false);

        let rt = tokio::runtime::Runtime::new()
            .map_err(|e| format!("failed to create tokio runtime: {e}"))?;
        let res = rt.block_on(run_config_test_with_content(&config.to_string()));
        if let Err(errors) = res {
            let mut msg = String::from(
                "disabled thumbnail tool features should not probe missing executables:\n",
            );
            for err in errors {
                msg.push_str(&format!(
                    "  - ({}:{}): {}\n",
                    err.line, err.column, err.message
                ));
            }
            return Err(msg);
        }

        Ok(())
    }

    #[test]
    fn test_export_example_config_has_extension_manager_v2_sections() {
        let config = export_full_example_config();
        let parsed: toml::Value =
            toml::from_str(&config).expect("exported example config should be valid TOML");

        let ext = &parsed["extension_manager_v2"];
        assert!(
            ext.get("enabled").is_some(),
            "Missing extension_manager_v2.enabled"
        );
        assert!(
            ext.get("root_dir").is_some(),
            "Missing extension_manager_v2.root_dir"
        );
        assert!(
            ext.get("temp_dir").is_some(),
            "Missing extension_manager_v2.temp_dir"
        );
        assert!(
            ext.get("market_request_timeout_sec").is_some(),
            "Missing extension_manager_v2.market_request_timeout_sec"
        );
        assert!(
            ext.get("enable_wasm_runtime").is_some(),
            "Missing extension_manager_v2.enable_wasm_runtime"
        );
    }

    #[test]
    fn test_export_example_config_has_required_sections() {
        let config = export_full_example_config();
        let required_sections = [
            "[log]",
            "[server]",
            "[system]",
            "[database]",
            "[middleware]",
            "[user_center]",
            "[outbound_pusher.email]",
            "[outbound_pusher.sms_webhook]",
            "[extension_manager_v2]",
        ];
        for section in required_sections {
            assert!(
                config.contains(section),
                "Missing required section: {}",
                section
            );
        }
    }

    #[test]
    fn test_export_example_config_avoids_relative_runtime_paths() {
        let config = export_full_example_config();
        assert!(
            !config.contains("sqlite://./fileuni-database.db"),
            "Generated config must not use relative SQLite defaults"
        );
        assert!(
            !config.contains("./extensions"),
            "Generated config must not use relative extension runtime paths"
        );
        assert!(
            !config.contains("./plugins"),
            "Generated config must not use relative plugin runtime root paths"
        );
    }

    #[test]
    fn test_config_metadata_keys_are_dotted_paths() {
        let metadata = get_all_config_metadata();
        for item in &metadata {
            assert!(
                !item.key.contains(' '),
                "Key should not contain spaces: {}",
                item.key
            );
        }
    }

    #[test]
    fn test_get_all_config_metadata_returns_vec() {
        let metadata = get_all_config_metadata();
        assert!(!metadata.is_empty());
        for item in &metadata {
            assert!(!item.key.is_empty());
        }
    }
}
