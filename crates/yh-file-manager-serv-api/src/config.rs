use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc, Clone)]
pub struct LatexPreviewConfig {
    #[config(
        desc_zh = "LaTeX预览模式: latexmk(全功能)|latexjs(纯JS渲染，无需服务端LaTeX)|codemirror(仅编辑器)",
        desc_en = "LaTeX
preview mode",
        example = "latexjs"
    )]
    pub mode: Option<String>,
    #[config(
        desc_zh = "是否启用服务端latexmk编译预览",
        desc_en = "Enable server-side latexmk
compilation",
        example = "false"
    )]
    pub enable_latexmk: Option<bool>,
    #[config(
        desc_zh = "是否启用客户端LaTeX.js渲染预览",
        desc_en = "Enable
client-side LaTeX.js rendering",
        example = "true"
    )]
    pub enable_latexjs: Option<bool>,
    #[config(
        desc_zh = "是否启用CodeMirror编辑器语法高亮",
        desc_en = "Enable CodeMirror editor syntax highlighting",
        example = "true"
    )]
    pub enable_codemirror: Option<bool>,
    #[config(
        desc_zh = "latexmk可执行文件路径",
        desc_en = "latexmk executable path",
        example = "latexmk"
    )]
    pub latexmk_path: Option<String>,
    #[config(
        desc_zh = "latexmk编译超时时间（秒）",
        desc_en = "latexmk compilation timeout (seconds)",
        example = "60"
    )]
    pub latexmk_timeout_secs: Option<u64>,
    #[config(
        desc_zh = "LaTeX源文件最大大小（MB）
",
        desc_en = "Maximum source file size (MB)",
        example = "4"
    )]
    pub max_input_size_mb: Option<u64>,
    #[config(
        desc_zh = "生成的PDF预览文件最大大小
（MB）",
        desc_en = "Maximum output PDF size (MB)",
        example = "10"
    )]
    pub max_output_size_mb: Option<u64>,
    #[config(
        desc_zh = "允许LaTeX shell-escape（慎
用，有安全风险）",
        desc_en = "Allow LaTeX shell-escape (SECURITY RISK)",
        example = "false"
    )]
    pub allow_shell_escape: Option<bool>,
}

impl LatexPreviewConfig {
    pub fn get_mode(&self) -> &str {
        yh_config_infra::config_require_str!(self.mode, "file_manager_api", "latex_preview.mode")
    }
    pub fn is_enable_latexmk(&self) -> bool {
        yh_config_infra::config_require_clone!(
            self.enable_latexmk,
            "file_manager_api",
            "latex_preview.enable_latexmk"
        )
    }
    pub fn is_enable_latexjs(&self) -> bool {
        yh_config_infra::config_require_clone!(
            self.enable_latexjs,
            "file_manager_api",
            "latex_preview.enable_latexjs"
        )
    }
    pub fn is_enable_codemirror(&self) -> bool {
        yh_config_infra::config_require_clone!(
            self.enable_codemirror,
            "file_manager_api",
            "latex_preview.enable_codemirror"
        )
    }
    pub fn get_latexmk_path(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.latexmk_path,
            "file_manager_api",
            "latex_preview.latexmk_path"
        )
    }
    pub fn get_latexmk_timeout_secs(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.latexmk_timeout_secs,
            "file_manager_api",
            "latex_preview.latexmk_timeout_secs"
        )
    }
    pub fn get_max_output_size_mb(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.max_output_size_mb,
            "file_manager_api",
            "latex_preview.max_output_size_mb"
        )
    }
    pub fn get_max_input_size_mb(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.max_input_size_mb,
            "file_manager_api",
            "latex_preview.max_input_size_mb"
        )
    }
    pub fn is_allow_shell_escape(&self) -> bool {
        yh_config_infra::config_require_clone!(
            self.allow_shell_escape,
            "file_manager_api",
            "latex_preview.allow_shell_escape"
        )
    }

    pub fn to_latex_runtime_config(
        &self,
    ) -> yh_filemanager_vfs_storage_hub::business::services::LatexPreviewRuntimeConfig {
        yh_filemanager_vfs_storage_hub::business::services::LatexPreviewRuntimeConfig {
            enable_latexmk: self.is_enable_latexmk(),
            latexmk_path: self.get_latexmk_path().to_string(),
            latexmk_timeout_secs: self.get_latexmk_timeout_secs(),
            max_input_size_mb: self.get_max_input_size_mb(),
            max_output_size_mb: self.get_max_output_size_mb(),
            allow_shell_escape: self.is_allow_shell_escape(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc, Clone)]
pub struct PreviewSizeLimits {
    #[config(
        desc_zh = "默认最大预览大小（MB）",
        desc_en = "Default maximum preview size (MB)",
        example = "10"
    )]
    pub default_mb: Option<u64>,
    #[config(
        desc_zh = "文本文件最大预览大小（MB）",
        desc_en = "Maximum preview size for text files (MB)",
        example = "5"
    )]
    pub text_mb: Option<u64>,
    #[config(
        desc_zh = "Markdown文件最大预览大小（MB）",
        desc_en = "Maximum preview size for Markdown (MB)",
        example = "5"
    )]
    pub markdown_mb: Option<u64>,
    #[config(
        desc_zh = "PDF文件最大预览大小（MB）",
        desc_en = "Maximum preview size for PDF (MB)",
        example = "50"
    )]
    pub pdf_mb: Option<u64>,
    #[config(
        desc_zh = "图片文件最大预览大小（MB）",
        desc_en = "Maximum preview size for images (MB)",
        example = "20"
    )]
    pub image_mb: Option<u64>,
    #[config(
        desc_zh = "TeX文件最大预览大小（MB）",
        desc_en = "Maximum preview size for TeX (MB)",
        example = "10"
    )]
    pub tex_mb: Option<u64>,
    #[config(
        desc_zh = "Office文件最大预览大小（MB）",
        desc_en = "Maximum preview size for Office (MB)",
        example = "50"
    )]
    pub office_mb: Option<u64>,
}

impl PreviewSizeLimits {
    pub fn get_default_mb(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.default_mb,
            "file_manager_api",
            "preview_size_limits.default_mb"
        )
    }
    pub fn get_text_mb(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.text_mb,
            "file_manager_api",
            "preview_size_limits.text_mb"
        )
    }
    pub fn get_markdown_mb(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.markdown_mb,
            "file_manager_api",
            "preview_size_limits.markdown_mb"
        )
    }
    pub fn get_pdf_mb(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.pdf_mb,
            "file_manager_api",
            "preview_size_limits.pdf_mb"
        )
    }
    pub fn get_image_mb(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.image_mb,
            "file_manager_api",
            "preview_size_limits.image_mb"
        )
    }
    pub fn get_tex_mb(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.tex_mb,
            "file_manager_api",
            "preview_size_limits.tex_mb"
        )
    }
    pub fn get_office_mb(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.office_mb,
            "file_manager_api",
            "preview_size_limits.office_mb"
        )
    }
}

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc, Clone)]
pub struct SearchConfig {
    #[config(
        desc_zh = "搜索频率限制窗口（秒）",
        desc_en = "Search rate limit window in seconds",
        example = "60"
    )]
    pub rate_limit_window_secs: Option<u64>,
    #[config(
        desc_zh = "每个用户在窗口内允许的最大搜索次数",
        desc_en = "Maximum search requests per user within the window",
        example = "20"
    )]
    pub rate_limit_max_requests_per_user: Option<u64>,
    #[config(
        desc_zh = "搜索关键词最小字符数",
        desc_en = "Minimum search keyword length",
        example = "2"
    )]
    pub min_keyword_chars: Option<u64>,
    #[config(
        desc_zh = "搜索接口允许的最大分页大小",
        desc_en = "Maximum page size allowed by search API",
        example = "100"
    )]
    pub max_page_size: Option<u64>,
    #[config(
        desc_zh = "当索引无结果时是否允许自动回源修复",
        desc_en = "Allow automatic index healing when search returns empty",
        example = "true"
    )]
    pub allow_auto_heal_on_empty: Option<bool>,
    #[config(
        desc_zh = "是否允许在根目录搜索时触发自动回源修复",
        desc_en = "Allow automatic healing for root-path searches",
        example = "false"
    )]
    pub allow_auto_heal_on_root: Option<bool>,
    #[config(
        desc_zh = "是否仅第一页允许自动回源修复",
        desc_en = "Allow automatic healing only on the first page",
        example = "true"
    )]
    pub auto_heal_only_first_page: Option<bool>,
}

impl SearchConfig {
    pub fn get_rate_limit_window_secs(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.rate_limit_window_secs,
            "file_manager_api",
            "search.rate_limit_window_secs"
        )
    }
    pub fn get_rate_limit_max_requests_per_user(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.rate_limit_max_requests_per_user,
            "file_manager_api",
            "search.rate_limit_max_requests_per_user"
        )
    }
    pub fn get_min_keyword_chars(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.min_keyword_chars,
            "file_manager_api",
            "search.min_keyword_chars"
        )
    }
    pub fn get_max_page_size(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.max_page_size,
            "file_manager_api",
            "search.max_page_size"
        )
    }
    pub fn is_allow_auto_heal_on_empty(&self) -> bool {
        yh_config_infra::config_require_clone!(
            self.allow_auto_heal_on_empty,
            "file_manager_api",
            "search.allow_auto_heal_on_empty"
        )
    }
    pub fn is_allow_auto_heal_on_root(&self) -> bool {
        yh_config_infra::config_require_clone!(
            self.allow_auto_heal_on_root,
            "file_manager_api",
            "search.allow_auto_heal_on_root"
        )
    }
    pub fn is_auto_heal_only_first_page(&self) -> bool {
        yh_config_infra::config_require_clone!(
            self.auto_heal_only_first_page,
            "file_manager_api",
            "search.auto_heal_only_first_page"
        )
    }
}

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc, Clone)]
pub struct FileManagerApiConfig {
    #[config(
        desc_zh = "文件下载令牌密钥（至少32位）",
        desc_en = "File download token secret key (at least 32 chars)",
        example = "CHANGE_ME_TO_A_SECURE_STRING_32_BYTES"
    )]
    pub file_download_token_key: Option<String>,
    #[config(
        desc_zh = "下载令牌有效期（分钟）",
        desc_en = "Download token expiration (minutes)",
        example = "60"
    )]
    pub file_download_token_expire_minutes: Option<u64>,
    #[config(
        desc_zh = "下载令牌最大使用次数",
        desc_en = "Maximum uses per download token",
        example = "100"
    )]
    pub down_token_max_use: Option<u64>,
    #[config(
        desc_zh = "是否启用Vditor Markdown编辑器",
        desc_en = "Enable Vditor Markdown editor",
        example = "true"
    )]
    pub enable_markdown_vditor: Option<bool>,
    #[config(
        desc_zh = "Web接口单文件上传限制（MB）",
        desc_en = "Web API single file upload limit (MB)",
        example = "1024"
    )]
    pub webapi_upload_max_file_size: Option<u64>,
    #[config(
        desc_zh = "LaTeX预览与编辑器配置",
        desc_en = "LaTeX preview and editor configuration"
    )]
    pub latex_preview: Option<LatexPreviewConfig>,
    #[config(
        desc_zh = "各类型文件预览大小限制（MB）",
        desc_en = "Preview size limits for different types (MB)"
    )]
    pub preview_size_limits: Option<PreviewSizeLimits>,
    #[config(
        desc_zh = "文件搜索治理配置",
        desc_en = "File search governance configuration"
    )]
    pub search: Option<SearchConfig>,
}

impl FileManagerApiConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_secret_key!(
            self.file_download_token_key,
            s,
            "file_download_token_key",
            32,
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.file_download_token_expire_minutes,
            s,
            "file_download_token_expire_minutes",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.webapi_upload_max_file_size,
            s,
            "webapi_upload_max_file_size",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.down_token_max_use,
            s,
            "down_token_max_use",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.enable_markdown_vditor,
            s,
            "enable_markdown_vditor",
            errors
        );
        if let Some(latex) = &self.latex_preview {
            yh_config_infra::config_collect_not_empty!(latex.mode, s, "latex_preview.mode", errors);
            yh_config_infra::config_collect_bool!(
                latex.enable_latexmk,
                s,
                "latex_preview.enable_latexmk",
                errors
            );
            yh_config_infra::config_collect_bool!(
                latex.enable_latexjs,
                s,
                "latex_preview.enable_latexjs",
                errors
            );
            yh_config_infra::config_collect_bool!(
                latex.enable_codemirror,
                s,
                "latex_preview.enable_codemirror",
                errors
            );
            yh_config_infra::config_collect_not_empty!(
                latex.latexmk_path,
                s,
                "latex_preview.latexmk_path",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                latex.latexmk_timeout_secs,
                s,
                "latex_preview.latexmk_timeout_secs",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                latex.max_input_size_mb,
                s,
                "latex_preview.max_input_size_mb",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                latex.max_output_size_mb,
                s,
                "latex_preview.max_output_size_mb",
                errors
            );
            yh_config_infra::config_collect_bool!(
                latex.allow_shell_escape,
                s,
                "latex_preview.allow_shell_escape",
                errors
            );
        } else {
            errors.push(format!("[{}] latex_preview is required (section)", s));
        }
        if let Some(limits) = &self.preview_size_limits {
            yh_config_infra::config_collect_gt_zero!(
                limits.default_mb,
                s,
                "preview_size_limits.default_mb",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                limits.text_mb,
                s,
                "preview_size_limits.text_mb",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                limits.markdown_mb,
                s,
                "preview_size_limits.markdown_mb",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                limits.pdf_mb,
                s,
                "preview_size_limits.pdf_mb",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                limits.image_mb,
                s,
                "preview_size_limits.image_mb",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                limits.tex_mb,
                s,
                "preview_size_limits.tex_mb",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                limits.office_mb,
                s,
                "preview_size_limits.office_mb",
                errors
            );
        } else {
            errors.push(format!("[{}] preview_size_limits is required (section)", s));
        }
        if let Some(search) = &self.search {
            yh_config_infra::config_collect_gt_zero!(
                search.rate_limit_window_secs,
                s,
                "search.rate_limit_window_secs",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                search.rate_limit_max_requests_per_user,
                s,
                "search.rate_limit_max_requests_per_user",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                search.min_keyword_chars,
                s,
                "search.min_keyword_chars",
                errors
            );
            yh_config_infra::config_collect_gt_zero!(
                search.max_page_size,
                s,
                "search.max_page_size",
                errors
            );
            yh_config_infra::config_collect_bool!(
                search.allow_auto_heal_on_empty,
                s,
                "search.allow_auto_heal_on_empty",
                errors
            );
            yh_config_infra::config_collect_bool!(
                search.allow_auto_heal_on_root,
                s,
                "search.allow_auto_heal_on_root",
                errors
            );
            yh_config_infra::config_collect_bool!(
                search.auto_heal_only_first_page,
                s,
                "search.auto_heal_only_first_page",
                errors
            );
        } else {
            errors.push(format!("[{}] search is required (section)", s));
        }
    }
    pub fn get_file_download_token_key(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.file_download_token_key,
            "file_manager_api",
            "file_download_token_key"
        )
    }
    pub fn get_file_download_token_expire_minutes(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.file_download_token_expire_minutes,
            "file_manager_api",
            "file_download_token_expire_minutes"
        )
    }
    pub fn get_webapi_upload_max_file_size(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.webapi_upload_max_file_size,
            "file_manager_api",
            "webapi_upload_max_file_size"
        )
    }
    pub fn get_latex_preview(&self) -> &LatexPreviewConfig {
        yh_config_infra::config_require_ref!(
            self.latex_preview,
            "file_manager_api",
            "latex_preview"
        )
    }
    pub fn is_enable_markdown_vditor(&self) -> bool {
        yh_config_infra::config_require_clone!(
            self.enable_markdown_vditor,
            "file_manager_api",
            "enable_markdown_vditor"
        )
    }
    pub fn get_preview_size_limits(&self) -> &PreviewSizeLimits {
        yh_config_infra::config_require_ref!(
            self.preview_size_limits,
            "file_manager_api",
            "preview_size_limits"
        )
    }
    pub fn get_search(&self) -> &SearchConfig {
        yh_config_infra::config_require_ref!(self.search, "file_manager_api", "search")
    }
}

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc, Clone)]
pub struct ExternalAppsConfig {
    #[config(
        desc_zh = "是否启用外部应用集成",
        desc_en = "Enable external apps integration",
        example = "false"
    )]
    pub enabled: Option<bool>,
    #[config(
        desc_zh = "是否启用WOPI协议集成（用于Office Online/Collabora）",
        desc_en = "Enable WOPI protocol integration",
        example = "false"
    )]
    pub wopi_enabled: Option<bool>,
    #[config(
        desc_zh = "是否启用Microsoft Viewer预览",
        desc_en = "Enable Microsoft Viewer preview",
        example = "false"
    )]
    pub microsoft_viewer_enabled: Option<bool>,
    #[config(
        desc_zh = "是否启用Google Viewer预览",
        desc_en = "Enable Google Viewer preview",
        example = "false"
    )]
    pub google_viewer_enabled: Option<bool>,
    #[config(
        desc_zh = "WOPI服务发现地址",
        desc_en = "WOPI discovery URL",
        example = "https://office.example.com/hosting/discovery"
    )]
    pub wopi_discovery_url: Option<String>,
    #[config(
        desc_zh = "允许访问WOPI的主机白名单",
        desc_en = "Allowed hosts for WOPI",
        example = "[\"office.example.com\"]"
    )]
    pub wopi_allowed_hosts: Option<Vec<String>>,
}

impl ExternalAppsConfig {
    pub fn is_enabled(&self) -> bool {
        yh_config_infra::config_require_clone!(
            self.enabled,
            "file_manager_api",
            "external_apps.enabled"
        )
    }
    pub fn is_wopi_enabled(&self) -> bool {
        yh_config_infra::config_require_clone!(
            self.wopi_enabled,
            "file_manager_api",
            "external_apps.wopi_enabled"
        )
    }
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_bool!(self.enabled, s, "enabled", errors);
        yh_config_infra::config_collect_bool!(self.wopi_enabled, s, "wopi_enabled", errors);
        yh_config_infra::config_collect_bool!(
            self.microsoft_viewer_enabled,
            s,
            "microsoft_viewer_enabled",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.google_viewer_enabled,
            s,
            "google_viewer_enabled",
            errors
        );
        yh_config_infra::config_collect_not_empty!(
            self.wopi_discovery_url,
            s,
            "wopi_discovery_url",
            errors
        );
        if self.wopi_allowed_hosts.is_none() {
            errors.push(format!(
                "[{}] wopi_allowed_hosts is required (even if empty [])",
                s
            ));
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc, Clone)]
pub struct FileManagerAppConfig {
    #[config(
        desc_zh = "文件管理API服务配置",
        desc_en = "File manager API service configuration"
    )]
    pub file_manager_api: FileManagerApiConfig,
    #[config(
        desc_zh = "外部应用与三方集成配置",
        desc_en = "External apps and third-party integration configuration"
    )]
    pub external_apps: ExternalAppsConfig,
}

impl ConfigApp for FileManagerAppConfig {
    fn get_section_name() -> &'static str {
        "file_manager_api"
    }
}

impl FileManagerAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.file_manager_api
            .validate(Self::get_section_name(), errors);
        self.external_apps.validate("external_apps", errors);
    }
}

pub struct FileManagerConfigManager {
    pub inner: BaseConfigManager<FileManagerAppConfig>,
}

impl FileManagerConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(FileManagerConfigManager { inner })
    }
    pub fn get_config_arc(&self) -> Arc<RwLock<Arc<FileManagerAppConfig>>> {
        self.inner.get_config_arc()
    }
    pub async fn validate(&self) -> Result<(), String> {
        self.inner
            .with_config(|cfg| {
                let mut errors = Vec::new();
                cfg.validate(&mut errors);
                if errors.is_empty() {
                    Ok(())
                } else {
                    Err(errors.join(", "))
                }
            })
            .await
    }
    pub async fn normalize_secrets(&self) -> Result<(), Box<dyn std::error::Error>> {
        let config_arc = self.inner.get_config_arc();
        let mut writer = config_arc.write().await;
        if let Some(s) = &writer.file_manager_api.file_download_token_key
            && s != "<REDACTED>"
        {
            let mut secret_opt = Some(Arc::<str>::from(s.as_str()));
            let key = yh_config_infra::utils::normalize_and_hash_secret(&mut secret_opt)
                .map_err(|e| format!("file_download_token_key normalization failed: {}", e))?;
            let cfg = Arc::make_mut(&mut writer);
            cfg.file_manager_api.file_download_token_key = Some("<REDACTED>".to_string());
            let lock = CACHED_DOWNLOAD_KEY.get_or_init(|| Arc::new(RwLock::new(None)));
            *lock.write().await = Some(key);
        }
        Ok(())
    }
    pub async fn get_binary_download_token_key(&self) -> Result<[u8; 32], String> {
        if let Some(lock) = CACHED_DOWNLOAD_KEY.get()
            && let Some(key) = *lock.read().await
        {
            return Ok(key);
        }
        Err("[file_manager_api] file_download_token_key is missing or not normalized; refusing to use fallback key".to_string())
    }
    pub async fn get_external_apps_config(&self) -> ExternalAppsConfig {
        self.inner
            .with_config(|cfg| cfg.external_apps.to_owned())
            .await
    }
}

pub static FILE_MANAGER_CONFIG_MANAGER: once_cell::sync::OnceCell<Arc<FileManagerConfigManager>> =
    once_cell::sync::OnceCell::new();
pub static FILE_MANAGER_CONFIG: once_cell::sync::OnceCell<
    Arc<tokio::sync::RwLock<Arc<FileManagerAppConfig>>>,
> = once_cell::sync::OnceCell::new();
pub static CACHED_DOWNLOAD_KEY: once_cell::sync::OnceCell<
    Arc<tokio::sync::RwLock<Option<[u8; 32]>>>,
> = once_cell::sync::OnceCell::new();

pub async fn get_download_token_key() -> Option<[u8; 32]> {
    if let Some(lock) = CACHED_DOWNLOAD_KEY.get() {
        *lock.read().await
    } else {
        None
    }
}

pub async fn init_file_manager_config(config_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    if FILE_MANAGER_CONFIG_MANAGER.get().is_some() {
        return Ok(());
    }
    let manager = FileManagerConfigManager::new(config_path).await?;
    manager.normalize_secrets().await?;
    manager
        .get_binary_download_token_key()
        .await
        .map_err(std::io::Error::other)?;
    let manager_arc = Arc::new(manager);
    let _ = FILE_MANAGER_CONFIG_MANAGER.set(Arc::clone(&manager_arc));
    let _ = FILE_MANAGER_CONFIG.set(manager_arc.get_config_arc());
    Ok(())
}

pub fn get_file_manager_config_manager() -> Option<Arc<FileManagerConfigManager>> {
    FILE_MANAGER_CONFIG_MANAGER.get().cloned()
}

pub fn get_file_manager_config() -> Option<Arc<tokio::sync::RwLock<Arc<FileManagerAppConfig>>>> {
    FILE_MANAGER_CONFIG.get().cloned()
}
