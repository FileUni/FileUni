use axum::{
    Json,
    body::Body,
    extract::Request,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use yh_api_middlewares::get_context;
use yh_response::Resp;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, utoipa::ToSchema)]
pub struct SystemCapabilities {
    pub branding: Option<yh_config_infra::core_crate_config::BrandingConfig>,
    pub enable_registration: bool,
    pub registration_methods: yh_user_center::registration::RegistrationMethodCapabilities,
    pub enable_mobile_auth: bool,
    pub enable_email_auth: bool,
    pub enable_webdav: bool,
    pub webdav_path: Option<String>,
    pub enable_sftp: bool,
    pub sftp_port: Option<u16>,
    pub enable_ftp: bool,
    pub ftp_port: Option<u16>,
    pub ftp_passive_host: Option<String>,
    pub ftp_passive_ports_start: Option<u16>,
    pub ftp_passive_ports_end: Option<u16>,
    pub enable_s3: bool,
    pub s3_port: Option<u16>,
    pub s3_use_https: Option<bool>,
    pub enable_api: bool,
    pub enable_captcha: bool,
    pub captcha_max_attempts: u8,
    pub enable_quota: bool,
    pub enable_wopi: bool,
    pub enable_microsoft_viewer: bool,
    pub enable_google_viewer: bool,
    pub enable_markdown_vditor: bool,
    pub jsdelivr_mirror_base: String,
    pub default_login_route: String,
    pub latex_preview_mode: String,
    pub enable_latexmk: bool,
    pub enable_latexjs: bool,
    pub enable_codemirror: bool,
    pub preview_size_limits: PreviewSizeLimits,
    pub thumbnail: ThumbnailCapabilities,
    pub protected_storage: ProtectedStorageCapabilities,
    pub enable_media_transcoding: bool,
    pub enable_video_transcoding: bool,
    pub media_transcoding_backend: Option<String>,
    pub compression_max_level: Option<u8>,
    pub default_compression_format: Option<String>,
    pub decompression_formats: Option<Vec<String>>,
    pub enable_archive_browser: Option<bool>,
    pub has_7z: bool,
    pub runtime_os: String,
    pub runtime_arch: String,
    pub runtime_bits: u8,
    pub allocator_compiled: String,
    pub allocator_effective: String,
    pub allocator_requested: String,
    pub allocator_profile: String,
    pub is_config_set_mode: bool,
    pub config_set_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, utoipa::ToSchema, Default)]
pub struct ThumbnailCapabilities {
    pub enabled: bool,
    pub cache_mode: String,
    pub allowed_directory_modes: Vec<String>,
    pub default_directory_mode: String,
    pub allow_user_directory_mode_override: bool,
    pub allow_user_show_hidden_thumbnail_dirs: bool,
    pub default_show_thumbnail_directories: bool,
    pub image: bool,
    pub video: bool,
    pub pdf: bool,
    pub office: bool,
    pub text: bool,
    pub tex: bool,
    pub model3d: bool,
    pub thumb_size_px: u32,
    pub thumb_format: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, utoipa::ToSchema, Default)]
pub struct ProtectedStorageCapabilities {
    pub global_mode: String,
    pub subdir_trash_disabled: bool,
    pub subdir_thumbnail_disabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, utoipa::ToSchema, Default)]
pub struct PreviewSizeLimits {
    pub default_mb: u64,
    pub text_mb: u64,
    pub markdown_mb: u64,
    pub pdf_mb: u64,
    pub image_mb: u64,
    pub tex_mb: u64,
    pub office_mb: u64,
}

impl Default for SystemCapabilities {
    fn default() -> Self {
        let runtime_os = match std::env::consts::OS {
            "android" => "android",
            "ios" => "ios",
            "macos" | "darwin" => "darwin",
            "windows" => "windows",
            "freebsd" => "freebsd",
            _ => "linux",
        }
        .to_string();
        let runtime_arch = match std::env::consts::ARCH {
            "x86_64" | "amd64" => "x86_64",
            "aarch64" | "arm64" => "aarch64",
            other => other,
        }
        .to_string();
        Self {
            branding: None,
            enable_registration: true,
            registration_methods:
                yh_user_center::registration::RegistrationMethodCapabilities::default(),
            enable_mobile_auth: true,
            enable_email_auth: true,
            enable_webdav: false,
            webdav_path: None,
            enable_sftp: false,
            sftp_port: None,
            enable_ftp: false,
            ftp_port: None,
            ftp_passive_host: None,
            ftp_passive_ports_start: None,
            ftp_passive_ports_end: None,
            enable_s3: false,
            s3_port: None,
            s3_use_https: None,
            enable_api: true,
            enable_captcha: true,
            captcha_max_attempts: 1,
            enable_quota: false,
            enable_wopi: false,
            enable_microsoft_viewer: false,
            enable_google_viewer: false,
            enable_markdown_vditor: false,
            jsdelivr_mirror_base: String::new(),
            default_login_route: "mod=file-manager&page=files".into(),
            latex_preview_mode: "latexjs".into(),
            enable_latexmk: false,
            enable_latexjs: false,
            enable_codemirror: false,
            preview_size_limits: PreviewSizeLimits::default(),
            thumbnail: ThumbnailCapabilities::default(),
            protected_storage: ProtectedStorageCapabilities {
                global_mode: "disabled".into(),
                subdir_trash_disabled: true,
                subdir_thumbnail_disabled: true,
            },
            enable_media_transcoding: false,
            enable_video_transcoding: false,
            media_transcoding_backend: None,
            compression_max_level: None,
            default_compression_format: None,
            decompression_formats: None,
            enable_archive_browser: None,
            has_7z: false,
            runtime_os,
            runtime_arch,
            runtime_bits: (std::mem::size_of::<usize>() * 8) as u8,
            allocator_compiled: "system".into(),
            allocator_effective: "system".into(),
            allocator_requested: "auto".into(),
            allocator_profile: "balanced".into(),
            is_config_set_mode: false,
            config_set_reason: None,
        }
    }
}

#[axum::debug_handler]
#[utoipa::path(
    get,
    path = "/api/v1/system/backend-capabilities-handshake",
    tag = "system",
    responses(
        (status = 200, description = "Backend capabilities handshake for frontend adaptation", body = Resp)
    )
)]
pub async fn get_capabilities(req: Request<Body>) -> Result<Response, yh_response::AppError> {
    let context = get_context(&req);
    let caps = build_capabilities(req.extensions()).await;
    match serde_json::to_value(caps) {
        Ok(data) => Ok(Json(Resp::ok(context.request_id, context.client_ip, data)).into_response()),
        Err(e) => Err(yh_response::AppError::new(
            yh_response::error::ErrorCode::InternalError,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}

#[axum::debug_handler]
pub async fn get_config_set_capabilities(
    req: Request<Body>,
) -> Result<Response, yh_response::AppError> {
    let context = get_context(&req);
    let caps = SystemCapabilities {
        is_config_set_mode: true,
        config_set_reason: Some("System configuration required".into()),
        enable_api: true,
        enable_captcha: true,
        enable_codemirror: true,
        jsdelivr_mirror_base: String::new(),
        default_login_route: "mod=file-manager&page=files".into(),
        latex_preview_mode: "codemirror".into(),
        ..SystemCapabilities::default()
    };
    match serde_json::to_value(caps) {
        Ok(data) => Ok(Json(Resp::ok(context.request_id, context.client_ip, data)).into_response()),
        Err(e) => Err(yh_response::AppError::new(
            yh_response::error::ErrorCode::InternalError,
            e.to_string(),
            context.request_id,
            context.client_ip,
        )),
    }
}

pub async fn build_capabilities(_ext: &axum::http::Extensions) -> SystemCapabilities {
    let mut caps = SystemCapabilities::default();


    if let Some(config) = yh_user_center::services::get_user_center_config() {
        caps.registration_methods =
            yh_user_center::registration::get_registration_method_capabilities().await;
        caps.enable_registration = caps.registration_methods.any_enabled();
        let (enable_mobile_auth, enable_email_auth) = {
            let read = config.read().await;
            let uc = &read.user_center;
            (
                yh_config_infra::config_require_copy!(
                    uc.enable_mobile_auth,
                    "user_center",
                    "enable_mobile_auth"
                ),
                yh_config_infra::config_require_copy!(
                    uc.enable_email_auth,
                    "user_center",
                    "enable_email_auth"
                ),
            )
        };
        caps.enable_mobile_auth = enable_mobile_auth;
        caps.enable_email_auth = enable_email_auth;
    }


    if let Some(config_arc) = yh_captcha_code::get_captcha_code_config().await {
        let read = config_arc.read().await;
        caps.captcha_max_attempts = read.captcha_code.get_max_attempts_graphic();
    }

    if let Some(manager) = yh_file_manager_serv_webdav::get_webdav_config_manager() {
        let read_arc = manager.get_config_arc();
        let read = read_arc.read().await;
        caps.enable_webdav = read.file_manager_webdav.is_enabled();
        if caps.enable_webdav {
            caps.webdav_path = Some(read.file_manager_webdav.get_path().to_string());
        }
    }
    if let Some(manager) = yh_file_manager_serv_sftp::get_sftp_config_manager() {
        let read_arc = manager.get_config_arc();
        let read = read_arc.read().await;
        caps.enable_sftp = read.file_manager_sftp.is_enabled();
        if caps.enable_sftp {
            caps.sftp_port = Some(read.file_manager_sftp.get_port());
        }
    }
    if let Some(manager) = yh_file_manager_serv_ftp::get_ftp_config_manager() {
        let cfg = manager.get_current_config().await;
        caps.enable_ftp = cfg.file_manager_ftp.is_enabled();
        if caps.enable_ftp {
            caps.ftp_port = Some(cfg.file_manager_ftp.get_port());
            caps.ftp_passive_host = Some(cfg.file_manager_ftp.get_passive_host().to_string());
            caps.ftp_passive_ports_start = Some(cfg.file_manager_ftp.get_passive_ports_start());
            caps.ftp_passive_ports_end = Some(cfg.file_manager_ftp.get_passive_ports_end());
        }
    }
    if let Some(manager) = yh_file_manager_serv_s3::get_s3_config_manager() {
        let cfg = manager.get_current_config().await;
        caps.enable_s3 = cfg.file_manager_s3.is_enabled();
        if caps.enable_s3 {
            caps.s3_port = cfg.file_manager_s3.port;
            caps.s3_use_https = cfg.file_manager_s3.use_https;
        }
    }


    if let Some(manager) = yh_filemanager_vfs_storage_hub::config::get_vfs_hub_config_manager() {
        let read_arc = manager.get_config_arc();
        let read = read_arc.read().await;
        let vfs = &read.vfs_storage_hub;
        let comp = vfs.get_file_compress();
        caps.compression_max_level = comp.compression_max_level;
        caps.default_compression_format = comp
            .default_compression_format
            .as_ref()
            .map(|s| s.to_string());
        caps.decompression_formats = comp
            .decompression_formats
            .as_ref()
            .map(|v| v.iter().map(|s| s.to_string()).collect());
        caps.enable_archive_browser = comp.enable_archive_browser;
        caps.has_7z = comp.is_enabled()
            && comp
                .exe_7zip_path
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
        let thumb = vfs.get_thumbnail();
        caps.thumbnail = ThumbnailCapabilities {
            enabled: thumb.is_enabled(),
            cache_mode: thumb.get_cache_mode().to_string(),
            allowed_directory_modes: vec!["user_root".into(), "per_directory".into()],
            default_directory_mode: if matches!(
                thumb.get_cache_mode(),
                "dir" | "per_dir" | "per-directory"
            ) {
                "per_directory".into()
            } else {
                "user_root".into()
            },
            allow_user_directory_mode_override: true,
            allow_user_show_hidden_thumbnail_dirs: true,
            default_show_thumbnail_directories: false,
            image: thumb.get_image().is_enabled(),
            video: thumb.get_video().is_enabled(),
            pdf: thumb.get_pdf().is_enabled(),
            office: thumb.get_office().is_enabled(),
            text: thumb.get_text().is_enabled(),
            tex: false,
            model3d: thumb.get_model3d().is_enabled(),
            thumb_size_px: thumb.get_thumb_size_px(),
            thumb_format: thumb.get_thumb_format().to_string(),
        };
        let protected = vfs.get_protected_storage();
        let global_mode = protected.get_global_mode().to_string();

        caps.protected_storage = ProtectedStorageCapabilities {
            global_mode,
            subdir_trash_disabled: true,
            subdir_thumbnail_disabled: true,
        };
        let media = vfs.get_media_transcoding();
        caps.enable_media_transcoding = media.is_enabled();
        caps.enable_video_transcoding = media.is_enabled() && media.get_video().is_enabled();
        caps.media_transcoding_backend = Some(media.get_hardware().get_backend().to_string());
    }


    if let Some(manager) = yh_file_manager_serv_api::config::get_file_manager_config_manager() {
        let read_arc = manager.get_config_arc();
        let cfg = read_arc.read().await;
        let api_cfg = &cfg.file_manager_api;
        let ext_apps = &cfg.external_apps;
        let ext_apps_enabled = ext_apps.is_enabled();
        caps.enable_wopi = ext_apps_enabled && ext_apps.is_wopi_enabled();
        caps.enable_microsoft_viewer = ext_apps_enabled
            && yh_config_infra::config_require_copy!(
                ext_apps.microsoft_viewer_enabled,
                "external_apps",
                "microsoft_viewer_enabled"
            );
        caps.enable_google_viewer = ext_apps_enabled
            && yh_config_infra::config_require_copy!(
                ext_apps.google_viewer_enabled,
                "external_apps",
                "google_viewer_enabled"
            );
        caps.enable_markdown_vditor = api_cfg.is_enable_markdown_vditor();
        let lp = api_cfg.get_latex_preview();
        caps.latex_preview_mode = lp.get_mode().to_string();
        caps.enable_latexmk = lp.is_enable_latexmk();
        caps.enable_latexjs = lp.is_enable_latexjs();
        caps.enable_codemirror = lp.is_enable_codemirror();
        let limits = api_cfg.get_preview_size_limits();
        caps.preview_size_limits = PreviewSizeLimits {
            default_mb: limits.get_default_mb(),
            text_mb: limits.get_text_mb(),
            markdown_mb: limits.get_markdown_mb(),
            pdf_mb: limits.get_pdf_mb(),
            image_mb: limits.get_image_mb(),
            tex_mb: limits.get_tex_mb(),
            office_mb: limits.get_office_mb(),
        };
        caps.thumbnail.tex = caps.thumbnail.text && lp.is_enable_latexmk();
    }

    if let Some(core_mgr) = yh_config_infra::core_crate_config::get_core_config_manager() {
        let read_arc = core_mgr.get_config_arc();
        let guard = read_arc.read().await;
        caps.allocator_requested = guard.memory_allocator.policy.to_string();
        caps.allocator_profile = guard.memory_allocator.profile.to_string();
        caps.jsdelivr_mirror_base = guard.frontend.get_jsdelivr_mirror_base().to_string();
        caps.default_login_route = guard.frontend.get_default_login_route().to_string();
    }

    if let Some(state) = yh_config_infra::utils::get_allocator_runtime_state() {
        caps.allocator_compiled = state.compiled.to_string();
        caps.allocator_effective = state.effective.to_string();
    }

    if let Some(config_arc) = yh_config_infra::core_crate_config::get_core_config() {
        let cfg = config_arc.read().await;
        caps.branding = Some(yh_config_infra::core_crate_config::sanitize_branding_config(
            cfg.branding.clone(),
        ));
    }

    caps.enable_quota = true;
    caps
}
