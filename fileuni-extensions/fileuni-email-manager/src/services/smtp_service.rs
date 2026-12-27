use crate::entities::plugin_mail_account::{self as plugin_account, ConnectionSecurity};
use crate::services::plugin_secret_crypto::decrypt_password;
use lettre::message::{Attachment, Body, Mailbox, Message, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct PluginMailComposeRequest<'a> {
    pub to: Vec<String>,
    pub cc: Option<Vec<String>>,
    pub bcc: Option<Vec<String>>,
    pub subject: &'a str,
    pub body_text: &'a str,
    pub body_html: Option<&'a str>,
    pub attachments: Option<HashMap<String, Vec<u8>>>,
}

pub struct PluginSmtpClient {
    account: plugin_account::Model,
    transport: Option<AsyncSmtpTransport<Tokio1Executor>>,
}
impl PluginSmtpClient {

    pub fn new(account: plugin_account::Model) -> Self {
        Self {
            account,
            transport: None,
        }
    }

    pub async fn connect_with_plain_password(&mut self, password: &str) -> Result<(), PluginSmtpError> {
        self.connect_internal(password).await
    }

    pub async fn connect(&mut self, key: &[u8; 32]) -> Result<(), PluginSmtpError> {
        let password = decrypt_password(&self.account.password, key)
            .map_err(|e| PluginSmtpError::CryptoError(e.to_string()))?;
        self.connect_internal(&password).await
    }

    async fn connect_internal(&mut self, password: &str) -> Result<(), PluginSmtpError> {

        let creds = Credentials::new(self.account.email_address.to_owned(), password.to_string());

        let builder = AsyncSmtpTransport::<Tokio1Executor>::relay(&self.account.smtp_host)
            .map_err(|e| PluginSmtpError::ConnectionError(e.to_string()))?
            .port(self.account.smtp_port as u16)
            .credentials(creds);
        let transport = match self.account.smtp_security {
            ConnectionSecurity::SslTls => {
                let tls_params = TlsParameters::new(self.account.smtp_host.to_owned())
                    .map_err(|e| PluginSmtpError::TlsError(e.to_string()))?;

                builder.tls(Tls::Wrapper(tls_params)).build()
            }
            ConnectionSecurity::StartTls => {
                let tls_params = TlsParameters::new(self.account.smtp_host.to_owned())
                    .map_err(|e| PluginSmtpError::TlsError(e.to_string()))?;

                builder.tls(Tls::Required(tls_params)).build()
            }
            ConnectionSecurity::None => builder.tls(Tls::None).build(),
        };

        transport
            .test_connection()
            .await
            .map_err(|e| PluginSmtpError::ConnectionError(e.to_string()))?;
        self.transport = Some(transport);
        Ok(())
    }

    pub async fn send_email(&self, msg: PluginMailComposeRequest<'_>) -> Result<String, PluginSmtpError> {
        let transport = self.transport.as_ref().ok_or(PluginSmtpError::NotConnected)?;
        let generated_message_id = format!("<{}@fileuni.local>", uuid::Uuid::now_v7());

        let from_mailbox: Mailbox = self
            .account
            .email_address
            .parse()
            .map_err(|e| PluginSmtpError::BuildError(format!("Invalid from address: {}", e)))?;

        let first_to = msg.to.first().ok_or(PluginSmtpError::BuildError(
            "At least one recipient is required".to_string(),
        ))?;
        let first_to_mailbox: Mailbox = first_to
            .parse()
            .map_err(|e| PluginSmtpError::BuildError(format!("Invalid to address: {}", e)))?;

        let mut message_builder = Message::builder()
            .from(from_mailbox)
            .to(first_to_mailbox)
            .subject(msg.subject)
            .message_id(Some(generated_message_id.to_owned()))
            .user_agent("fileuni-mailer".to_string());

        for addr in msg.to.iter().skip(1) {
                let mailbox: Mailbox = addr
                    .parse()
                    .map_err(|e| PluginSmtpError::BuildError(format!("Invalid to address: {}", e)))?;
            message_builder = message_builder.to(mailbox);
        }

        if let Some(cc_list) = msg.cc {
            for addr in cc_list {
                let mailbox: Mailbox = addr
                    .parse()
                    .map_err(|e| PluginSmtpError::BuildError(format!("Invalid cc address: {}", e)))?;
                message_builder = message_builder.cc(mailbox);
            }
        }

        if let Some(bcc_list) = msg.bcc {
            for addr in bcc_list {
                let mailbox: Mailbox = addr
                    .parse()
                    .map_err(|e| PluginSmtpError::BuildError(format!("Invalid bcc address: {}", e)))?;
                message_builder = message_builder.bcc(mailbox);
            }
        }

        let message = if let Some(attachments_map) = msg.attachments {

            let multipart = if let Some(html) = msg.body_html {

                let body_part = MultiPart::alternative()
                    .singlepart(
                        SinglePart::builder()
                            .header(lettre::message::header::ContentType::TEXT_PLAIN)
                            .body(Body::new(msg.body_text.to_string())),
                    )
                    .singlepart(
                        SinglePart::builder()
                            .header(lettre::message::header::ContentType::TEXT_HTML)
                            .body(Body::new(html.to_string())),
                    );
                let mut mixed = MultiPart::mixed().multipart(body_part);

                for (filename, content) in attachments_map {
                    let attachment = Attachment::new(filename.to_owned()).body(
                        content,
                        lettre::message::header::ContentType::parse("application/octet-stream")
                            .map_err(|e| PluginSmtpError::BuildError(e.to_string()))?,
                    );
                    mixed = mixed.singlepart(attachment);
                }
                mixed
            } else {

                let mut mixed = MultiPart::mixed().singlepart(
                    SinglePart::builder()
                        .header(lettre::message::header::ContentType::TEXT_PLAIN)
                        .body(Body::new(msg.body_text.to_string())),
                );

                for (filename, content) in attachments_map {
                    let attachment = Attachment::new(filename.to_owned()).body(
                        content,
                        lettre::message::header::ContentType::parse("application/octet-stream")
                            .map_err(|e| PluginSmtpError::BuildError(e.to_string()))?,
                    );
                    mixed = mixed.singlepart(attachment);
                }
                mixed
            };
            message_builder
                .multipart(multipart)
                .map_err(|e| PluginSmtpError::BuildError(e.to_string()))?
        } else {

            if let Some(html) = msg.body_html {

                message_builder
                    .multipart(
                        MultiPart::alternative()
                            .singlepart(
                                SinglePart::builder()
                                    .header(lettre::message::header::ContentType::TEXT_PLAIN)
                                    .body(Body::new(msg.body_text.to_string())),
                            )
                            .singlepart(
                                SinglePart::builder()
                                    .header(lettre::message::header::ContentType::TEXT_HTML)
                                    .body(Body::new(html.to_string())),
                            ),
                    )
                    .map_err(|e| PluginSmtpError::BuildError(e.to_string()))?
            } else {

                message_builder
                    .body(msg.body_text.to_string())
                    .map_err(|e| PluginSmtpError::BuildError(e.to_string()))?
            }
        };

        let _response = transport
            .send(message)
            .await
            .map_err(|e| PluginSmtpError::SendError(e.to_string()))?;
        Ok(generated_message_id)
    }

    pub fn disconnect(&mut self) {
        self.transport = None;
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PluginSmtpError {
    #[error("Not connected to server")]
    NotConnected,
    #[error("Connection error: {0}")]
    ConnectionError(String),
    #[error("TLS error: {0}")]
    TlsError(String),
    #[error("Build error: {0}")]
    BuildError(String),
    #[error("Send error: {0}")]
    SendError(String),
    #[error("Crypto error: {0}")]
    CryptoError(String),
}
