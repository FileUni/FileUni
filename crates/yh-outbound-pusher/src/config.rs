use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc, Clone)]
pub struct OutboundEmailConfig {
    #[config(
        desc_zh = "是否启用系统邮件验证码发送能力",
        desc_en = "Whether to enable outbound email verification delivery",
        example = "false"
    )]
    pub enabled: Option<bool>,
    #[config(
        desc_zh = "系统邮件发件人显示名称",
        desc_en = "Display name used for outbound system emails",
        example = "FileUni"
    )]
    pub from_name: Option<Arc<str>>,
    #[config(
        desc_zh = "系统邮件发件地址",
        desc_en = "From email address used for outbound system emails",
        example = "no-reply@example.com"
    )]
    pub from_address: Option<Arc<str>>,
    #[config(
        desc_zh = "系统邮件回复地址，可与发件地址相同",
        desc_en = "Reply-To email address for outbound system emails",
        example = "support@example.com"
    )]
    pub reply_to_address: Option<Arc<str>>,
    #[config(
        desc_zh = "系统邮件主题前缀",
        desc_en = "Subject prefix for outbound system emails",
        example = "[FileUni]"
    )]
    pub subject_prefix: Option<Arc<str>>,
    #[config(
        desc_zh = "SMTP 服务器主机名",
        desc_en = "SMTP server host",
        example = "smtp.example.com"
    )]
    pub smtp_host: Option<Arc<str>>,
    #[config(
        desc_zh = "SMTP 服务器端口",
        desc_en = "SMTP server port",
        example = "465"
    )]
    pub smtp_port: Option<u16>,
    #[config(
        desc_zh = "SMTP 安全模式，可选 ssl_tls、starttls、none",
        desc_en = "SMTP security mode: ssl_tls, starttls, or none",
        example = "ssl_tls"
    )]
    pub smtp_security: Option<Arc<str>>,
    #[config(
        desc_zh = "SMTP 登录用户名",
        desc_en = "SMTP authentication username",
        example = "no-reply@example.com"
    )]
    pub smtp_username: Option<Arc<str>>,
    #[config(
        desc_zh = "SMTP 登录密码或授权码",
        desc_en = "SMTP authentication password or app password",
        example = "CHANGE_ME_SMTP_PASSWORD"
    )]
    pub smtp_password: Option<Arc<str>>,
    #[config(
        desc_zh = "SMTP 连接与发送超时（秒）",
        desc_en = "SMTP connect and send timeout in seconds",
        example = "15"
    )]
    pub connect_timeout_secs: Option<u64>,
}

impl OutboundEmailConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_bool!(self.enabled, s, "enabled", errors);

        let enabled = self.enabled.unwrap_or(false);
        if !enabled {
            return;
        }

        yh_config_infra::config_collect_not_empty!(self.from_name, s, "from_name", errors);
        yh_config_infra::config_collect_not_empty!(self.from_address, s, "from_address", errors);
        yh_config_infra::config_collect_not_empty!(
            self.reply_to_address,
            s,
            "reply_to_address",
            errors
        );
        yh_config_infra::config_collect_not_empty!(
            self.subject_prefix,
            s,
            "subject_prefix",
            errors
        );
        yh_config_infra::config_collect_not_empty!(self.smtp_host, s, "smtp_host", errors);
        yh_config_infra::config_collect_gt_zero!(self.smtp_port, s, "smtp_port", errors);
        yh_config_infra::config_collect_not_empty!(self.smtp_security, s, "smtp_security", errors);
        yh_config_infra::config_collect_not_empty!(self.smtp_username, s, "smtp_username", errors);
        yh_config_infra::config_collect_not_empty!(self.smtp_password, s, "smtp_password", errors);
        yh_config_infra::config_collect_gt_zero!(
            self.connect_timeout_secs,
            s,
            "connect_timeout_secs",
            errors
        );

        for (field, value) in [
            ("from_address", self.from_address.as_deref()),
            ("reply_to_address", self.reply_to_address.as_deref()),
        ] {
            if let Some(addr) = value
                && !addr.contains('@')
            {
                errors.push(format!("[{}] {} must be a valid email address", s, field));
            }
        }

        if let Some(mode) = self.smtp_security.as_deref() {
            let normalized = mode.trim().to_ascii_lowercase();
            if !matches!(normalized.as_str(), "ssl_tls" | "starttls" | "none") {
                errors.push(format!(
                    "[{}] smtp_security must be one of: ssl_tls, starttls, none",
                    s
                ));
            }
        }
    }

    pub fn is_enabled(&self) -> bool {
        *yh_config_infra::config_require!(self.enabled, "outbound_pusher.email", "enabled")
    }

    pub fn get_from_name(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.from_name,
            "outbound_pusher.email",
            "from_name"
        ))
    }

    pub fn get_from_address(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.from_address,
            "outbound_pusher.email",
            "from_address"
        ))
    }

    pub fn get_reply_to_address(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.reply_to_address,
            "outbound_pusher.email",
            "reply_to_address"
        ))
    }

    pub fn get_subject_prefix(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.subject_prefix,
            "outbound_pusher.email",
            "subject_prefix"
        ))
    }

    pub fn get_smtp_host(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.smtp_host,
            "outbound_pusher.email",
            "smtp_host"
        ))
    }

    pub fn get_smtp_port(&self) -> u16 {
        *yh_config_infra::config_require!(self.smtp_port, "outbound_pusher.email", "smtp_port")
    }

    pub fn get_smtp_security(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.smtp_security,
            "outbound_pusher.email",
            "smtp_security"
        ))
    }

    pub fn get_smtp_username(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.smtp_username,
            "outbound_pusher.email",
            "smtp_username"
        ))
    }

    pub fn get_smtp_password(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.smtp_password,
            "outbound_pusher.email",
            "smtp_password"
        ))
    }

    pub fn get_connect_timeout_secs(&self) -> u64 {
        *yh_config_infra::config_require!(
            self.connect_timeout_secs,
            "outbound_pusher.email",
            "connect_timeout_secs"
        )
    }
}

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc, Clone)]
pub struct OutboundSmsWebhookConfig {
    #[config(
        desc_zh = "是否启用短信验证码 Webhook 投递能力",
        desc_en = "Whether to enable SMS verification delivery via webhook",
        example = "false"
    )]
    pub enabled: Option<bool>,
    #[config(
        desc_zh = "外部短信网关 Webhook 地址",
        desc_en = "Webhook URL for the external SMS gateway",
        example = "https://example.com/fileuni/sms"
    )]
    pub url: Option<Arc<str>>,
    #[config(
        desc_zh = "是否附带自定义认证请求头",
        desc_en = "Whether to attach a custom authentication header",
        example = "false"
    )]
    pub enable_auth_header: Option<bool>,
    #[config(
        desc_zh = "认证请求头名称",
        desc_en = "Authentication header name",
        example = "Authorization"
    )]
    pub auth_header_name: Option<Arc<str>>,
    #[config(
        desc_zh = "认证请求头内容",
        desc_en = "Authentication header value",
        example = "Bearer CHANGE_ME_WEBHOOK_TOKEN"
    )]
    pub auth_header_value: Option<Arc<str>>,
    #[config(
        desc_zh = "是否附带 HMAC-SHA256 签名请求头",
        desc_en = "Whether to attach an HMAC-SHA256 signature header",
        example = "false"
    )]
    pub enable_signature: Option<bool>,
    #[config(
        desc_zh = "签名请求头名称",
        desc_en = "Signature header name",
        example = "X-FileUni-Signature"
    )]
    pub signature_header: Option<Arc<str>>,
    #[config(
        desc_zh = "Webhook 签名密钥",
        desc_en = "Webhook signature secret",
        example = "CHANGE_ME_WEBHOOK_SECRET"
    )]
    pub signature_secret: Option<Arc<str>>,
    #[config(
        desc_zh = "Webhook 请求超时（秒）",
        desc_en = "Webhook request timeout in seconds",
        example = "10"
    )]
    pub connect_timeout_secs: Option<u64>,
}

impl OutboundSmsWebhookConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_bool!(self.enabled, s, "enabled", errors);
        yh_config_infra::config_collect_bool!(
            self.enable_auth_header,
            s,
            "enable_auth_header",
            errors
        );
        yh_config_infra::config_collect_bool!(self.enable_signature, s, "enable_signature", errors);

        let enabled = self.enabled.unwrap_or(false);
        if !enabled {
            return;
        }

        yh_config_infra::config_collect_not_empty!(self.url, s, "url", errors);
        yh_config_infra::config_collect_gt_zero!(
            self.connect_timeout_secs,
            s,
            "connect_timeout_secs",
            errors
        );

        if let Some(url) = self.url.as_deref()
            && reqwest::Url::parse(url).is_err()
        {
            errors.push(format!("[{}] url must be a valid absolute URL", s));
        }

        if self.enable_auth_header.unwrap_or(false) {
            yh_config_infra::config_collect_not_empty!(
                self.auth_header_name,
                s,
                "auth_header_name",
                errors
            );
            yh_config_infra::config_collect_not_empty!(
                self.auth_header_value,
                s,
                "auth_header_value",
                errors
            );
        }
        if self.enable_signature.unwrap_or(false) {
            yh_config_infra::config_collect_not_empty!(
                self.signature_header,
                s,
                "signature_header",
                errors
            );
            yh_config_infra::config_collect_not_empty!(
                self.signature_secret,
                s,
                "signature_secret",
                errors
            );
        }

        for (field, value) in [
            ("auth_header_name", self.auth_header_name.as_deref()),
            ("signature_header", self.signature_header.as_deref()),
        ] {
            if let Some(raw) = value
                && raw.parse::<reqwest::header::HeaderName>().is_err()
            {
                errors.push(format!(
                    "[{}] {} must be a valid HTTP header name",
                    s, field
                ));
            }
        }
    }

    pub fn is_enabled(&self) -> bool {
        *yh_config_infra::config_require!(self.enabled, "outbound_pusher.sms_webhook", "enabled")
    }

    pub fn get_url(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.url,
            "outbound_pusher.sms_webhook",
            "url"
        ))
    }

    pub fn is_enable_auth_header(&self) -> bool {
        *yh_config_infra::config_require!(
            self.enable_auth_header,
            "outbound_pusher.sms_webhook",
            "enable_auth_header"
        )
    }

    pub fn get_auth_header_name(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.auth_header_name,
            "outbound_pusher.sms_webhook",
            "auth_header_name"
        ))
    }

    pub fn get_auth_header_value(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.auth_header_value,
            "outbound_pusher.sms_webhook",
            "auth_header_value"
        ))
    }

    pub fn is_enable_signature(&self) -> bool {
        *yh_config_infra::config_require!(
            self.enable_signature,
            "outbound_pusher.sms_webhook",
            "enable_signature"
        )
    }

    pub fn get_signature_header(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.signature_header,
            "outbound_pusher.sms_webhook",
            "signature_header"
        ))
    }

    pub fn get_signature_secret(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.signature_secret,
            "outbound_pusher.sms_webhook",
            "signature_secret"
        ))
    }

    pub fn get_connect_timeout_secs(&self) -> u64 {
        *yh_config_infra::config_require!(
            self.connect_timeout_secs,
            "outbound_pusher.sms_webhook",
            "connect_timeout_secs"
        )
    }
}

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc, Clone)]
pub struct OutboundPusherConfig {
    #[config(
        desc_zh = "系统邮件验证码投递配置",
        desc_en = "Outbound email verification delivery configuration"
    )]
    pub email: OutboundEmailConfig,
    #[config(
        desc_zh = "短信验证码 Webhook 投递配置",
        desc_en = "SMS verification webhook delivery configuration"
    )]
    pub sms_webhook: OutboundSmsWebhookConfig,
}

impl OutboundPusherConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        self.email.validate(&format!("{}.email", section), errors);
        self.sms_webhook
            .validate(&format!("{}.sms_webhook", section), errors);
    }
}

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc, Clone)]
pub struct OutboundPusherAppConfig {
    #[config(
        desc_zh = "系统对外邮件与短信验证码投递配置",
        desc_en = "Outbound email and SMS verification delivery configuration"
    )]
    pub outbound_pusher: OutboundPusherConfig,
}

impl ConfigApp for OutboundPusherAppConfig {
    fn get_section_name() -> &'static str {
        "outbound_pusher"
    }
}

impl OutboundPusherAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.outbound_pusher
            .validate(Self::get_section_name(), errors);
    }
}

pub struct OutboundPusherConfigManager {
    pub inner: BaseConfigManager<OutboundPusherAppConfig>,
}

impl OutboundPusherConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(Self { inner })
    }

    pub fn get_config_arc(&self) -> Arc<RwLock<Arc<OutboundPusherAppConfig>>> {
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
}

impl_config_manager_boilerplate!(
    OutboundPusherConfigManager,
    OutboundPusherAppConfig,
    OUTBOUND_PUSHER_CONFIG_MANAGER,
    init_outbound_pusher_config,
    get_outbound_pusher_config_manager
);

pub fn get_outbound_pusher_config() -> Option<Arc<RwLock<Arc<OutboundPusherAppConfig>>>> {
    OUTBOUND_PUSHER_CONFIG_MANAGER
        .get()
        .map(|manager| manager.get_config_arc())
}
