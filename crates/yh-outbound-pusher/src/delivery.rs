use crate::config::{OutboundEmailConfig, OutboundSmsWebhookConfig};
use crate::{MsgTarget, VerificationMessage};
use hmac::{Hmac, Mac};
use lettre::message::{Mailbox, Message, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
use reqwest::header::{CONTENT_TYPE, HeaderName, HeaderValue};
use serde::Serialize;
use std::time::Duration;

type HmacSha256 = Hmac<sha2::Sha256>;

#[derive(Debug, Clone, Copy)]
enum SmtpSecurityMode {
    SslTls,
    StartTls,
    None,
}

impl SmtpSecurityMode {
    fn parse(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "ssl_tls" => Ok(Self::SslTls),
            "starttls" => Ok(Self::StartTls),
            "none" => Ok(Self::None),
            other => Err(format!("Unsupported smtp security mode: {}", other)),
        }
    }
}

pub async fn deliver_email(
    config: &OutboundEmailConfig,
    message: &VerificationMessage,
) -> Result<(), String> {
    let MsgTarget::Email(target) = &message.target else {
        return Err("Verification target is not an email address".to_string());
    };

    let from_address: lettre::Address = config
        .get_from_address()
        .as_ref()
        .parse()
        .map_err(|e| format!("Invalid from email address: {}", e))?;
    let reply_to_address: lettre::Address = config
        .get_reply_to_address()
        .as_ref()
        .parse()
        .map_err(|e| format!("Invalid reply-to email address: {}", e))?;
    let target_address: lettre::Address = target
        .parse()
        .map_err(|e| format!("Invalid recipient email address: {}", e))?;

    let subject = render_email_subject(config, message.scene.as_ref());
    let (plain_body, html_body) = render_email_body(message);
    let generated_message_id = format!("<{}@fileuni.local>", uuid::Uuid::now_v7());

    let builder = Message::builder()
        .from(Mailbox::new(
            Some(config.get_from_name().to_string()),
            from_address,
        ))
        .reply_to(Mailbox::new(None, reply_to_address))
        .to(Mailbox::new(None, target_address))
        .subject(subject)
        .message_id(Some(generated_message_id))
        .user_agent("fileuni-outbound-pusher".to_string());

    let email = builder
        .multipart(
            MultiPart::alternative()
                .singlepart(SinglePart::plain(plain_body))
                .singlepart(SinglePart::html(html_body)),
        )
        .map_err(|e| format!("Build email message failed: {}", e))?;

    let security_mode = SmtpSecurityMode::parse(config.get_smtp_security().as_ref())?;
    let credentials = Credentials::new(
        config.get_smtp_username().to_string(),
        config.get_smtp_password().to_string(),
    );

    let timeout = Duration::from_secs(config.get_connect_timeout_secs());
    let host = config.get_smtp_host();
    let base_builder = match security_mode {
        SmtpSecurityMode::None => {
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host.as_ref())
        }
        SmtpSecurityMode::SslTls | SmtpSecurityMode::StartTls => {
            AsyncSmtpTransport::<Tokio1Executor>::relay(host.as_ref())
                .map_err(|e| format!("Create SMTP relay failed: {}", e))?
        }
    };

    let transport = match security_mode {
        SmtpSecurityMode::SslTls => {
            let tls_params = TlsParameters::new(host.to_string())
                .map_err(|e| format!("Create SMTP TLS parameters failed: {}", e))?;
            base_builder
                .port(config.get_smtp_port())
                .credentials(credentials)
                .timeout(Some(timeout))
                .tls(Tls::Wrapper(tls_params))
                .build()
        }
        SmtpSecurityMode::StartTls => {
            let tls_params = TlsParameters::new(host.to_string())
                .map_err(|e| format!("Create SMTP TLS parameters failed: {}", e))?;
            base_builder
                .port(config.get_smtp_port())
                .credentials(credentials)
                .timeout(Some(timeout))
                .tls(Tls::Required(tls_params))
                .build()
        }
        SmtpSecurityMode::None => base_builder
            .port(config.get_smtp_port())
            .credentials(credentials)
            .timeout(Some(timeout))
            .tls(Tls::None)
            .build(),
    };

    transport
        .send(email)
        .await
        .map_err(|e| format!("SMTP send failed: {}", e))?;
    Ok(())
}

pub async fn deliver_sms_webhook(
    config: &OutboundSmsWebhookConfig,
    message: &VerificationMessage,
) -> Result<(), String> {
    let MsgTarget::Phone(phone) = &message.target else {
        return Err("Verification target is not a phone number".to_string());
    };

    let payload = SmsWebhookPayload {
        event: "verification_code",
        channel: "sms",
        scene: message.scene.as_ref(),
        phone,
        target: phone,
        code: message.code.as_ref(),
        expires_in_secs: message.expires_in_secs,
        user_id: message.user_id.as_deref(),
        client_ip: message.client_ip.as_deref(),
        client_id: message.client_id.as_deref(),
        sent_at: chrono::Utc::now().to_rfc3339(),
    };

    let body = serde_json::to_vec(&payload)
        .map_err(|e| format!("Serialize SMS webhook payload failed: {}", e))?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(config.get_connect_timeout_secs()))
        .build()
        .map_err(|e| format!("Build SMS webhook client failed: {}", e))?;

    let mut request = client
        .post(config.get_url().as_ref())
        .header(CONTENT_TYPE, "application/json")
        .header("X-FileUni-Event", "verification_code")
        .header("X-FileUni-Channel", "sms")
        .header("X-FileUni-Scene", message.scene.as_ref())
        .body(body.clone());

    if config.is_enable_auth_header() {
        request = request.header(
            parse_header_name(config.get_auth_header_name().as_ref())?,
            parse_header_value(config.get_auth_header_value().as_ref())?,
        );
    }
    if config.is_enable_signature() {
        let signature = compute_signature(config.get_signature_secret().as_ref(), &body)?;
        request = request.header(
            parse_header_name(config.get_signature_header().as_ref())?,
            parse_header_value(&signature)?,
        );
    }

    let response = request
        .send()
        .await
        .map_err(|e| format!("Send SMS webhook request failed: {}", e))?;
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }

    let text = response.text().await.unwrap_or_default();
    let text = if text.len() > 512 {
        format!("{}...", &text[..512])
    } else {
        text
    };
    Err(format!(
        "SMS webhook responded with status {}: {}",
        status, text
    ))
}

fn render_email_subject(config: &OutboundEmailConfig, scene: &str) -> String {
    let title = match scene {
        "register_email" => "Complete your email verification",
        "bind_email" => "Verify your new email address",
        "forgot_password" => "Password reset verification code",
        _ => "Verification code",
    };
    format!("{} {}", config.get_subject_prefix(), title)
}

fn render_email_body(message: &VerificationMessage) -> (String, String) {
    let title = match message.scene.as_ref() {
        "register_email" => "Complete your email verification",
        "bind_email" => "Verify your new email address",
        "forgot_password" => "Password reset verification code",
        _ => "Verification code",
    };
    let expires_minutes = message.expires_in_secs.div_ceil(60);
    let plain = format!(
        "{}\n\nYour FileUni verification code is: {}\nThis code expires in about {} minute(s).\n\nIf you did not request this code, you can ignore this email.",
        title, message.code, expires_minutes,
    );
    let html = format!(
        "<html><body style=\"font-family: Arial, sans-serif; line-height: 1.6; color: #111827;\"><h2>{}</h2><p>Your FileUni verification code is:</p><p style=\"font-size: 28px; font-weight: 700; letter-spacing: 0.3em;\">{}</p><p>This code expires in about {} minute(s).</p><p>If you did not request this code, you can ignore this email.</p></body></html>",
        title, message.code, expires_minutes,
    );
    (plain, html)
}

fn compute_signature(secret: &str, body: &[u8]) -> Result<String, String> {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|e| format!("Create webhook signature failed: {}", e))?;
    mac.update(body);
    Ok(hex::encode(mac.finalize().into_bytes()))
}

fn parse_header_name(value: &str) -> Result<HeaderName, String> {
    value
        .parse::<HeaderName>()
        .map_err(|e| format!("Invalid header name [{}]: {}", value, e))
}

fn parse_header_value(value: &str) -> Result<HeaderValue, String> {
    HeaderValue::from_str(value).map_err(|e| format!("Invalid header value for [{}]: {}", value, e))
}

#[derive(Debug, Serialize)]
struct SmsWebhookPayload<'a> {
    event: &'static str,
    channel: &'static str,
    scene: &'a str,
    phone: &'a str,
    target: &'a str,
    code: &'a str,
    expires_in_secs: u64,
    user_id: Option<&'a str>,
    client_ip: Option<&'a str>,
    client_id: Option<&'a str>,
    sent_at: String,
}
