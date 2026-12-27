use crate::entities::plugin_mail_account::{self as plugin_account, ConnectionSecurity};
use crate::services::plugin_secret_crypto::decrypt_password;
use base64::Engine;
use rustls;
use std::net::TcpStream;
use std::sync::Arc;

fn log(level: &str, message: &str) {
    eprintln!("[{}] {}", level, message);
}

pub struct PluginImapClient {
    account: Arc<plugin_account::Model>,
    allow_insecure: bool,
}
impl PluginImapClient {

    pub fn new(account: plugin_account::Model, allow_insecure: bool) -> Self {
        Self {
            account: Arc::new(account),
            allow_insecure,
        }
    }

    pub fn new_shared(account: Arc<plugin_account::Model>, allow_insecure: bool) -> Self {
        Self {
            account,
            allow_insecure,
        }
    }

    pub fn connect_with_plain_password(
        &mut self,
        password: &str,
    ) -> Result<PluginImapSession, PluginImapError> {
        self.connect_internal(password)
    }

    pub fn connect(&mut self, key: &[u8; 32]) -> Result<PluginImapSession, PluginImapError> {
        let password = decrypt_password(&self.account.password, key)
            .map_err(|e| PluginImapError::CryptoError(e.to_string()))?;
        self.connect_internal(&password)
    }

    fn connect_internal(&mut self, password: &str) -> Result<PluginImapSession, PluginImapError> {
        match self.account.imap_security {
            ConnectionSecurity::SslTls => {

                let stream = TcpStream::connect((self.account.imap_host.to_owned(), self.account.imap_port as u16)).map_err(|e| PluginImapError::ConnectionError(format!("TCP connection failed: {}", e)))?;

                let config = if self.allow_insecure {
                    rustls::ClientConfig::builder().dangerous().with_custom_certificate_verifier(Arc::new(DangerousAcceptAllVerifier {})).with_no_client_auth()
                } else {
                    let mut root_store = rustls::RootCertStore::empty();
                    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
                    rustls::ClientConfig::builder().with_root_certificates(root_store).with_no_client_auth()
                };

                let server_name = rustls::pki_types::ServerName::try_from(self.account.imap_host.to_owned()).map_err(|e| PluginImapError::ConnectionError(format!("Invalid TLS server name: {}", e)))?;
                let conn = rustls::ClientConnection::new(Arc::new(config), server_name).map_err(|e| PluginImapError::ConnectionError(format!("TLS client initialization failed: {}", e)))?;
                let tls_stream = rustls::StreamOwned::new(conn, stream);


                let client = imap::Client::new(tls_stream);
                let session = client.login(&self.account.email_address, password).map_err(|(e, _)| PluginImapError::AuthError(format!("Authentication failed: {}", e)))?;
                Ok(PluginImapSession::Tls(Box::new(session)))
            }
            ConnectionSecurity::StartTls => Err(PluginImapError::ConnectionError("STARTTLS is not supported in the current plugin IMAP client version. Please use SSL/TLS instead.".to_string())),
            ConnectionSecurity::None => {

                let stream = TcpStream::connect((self.account.imap_host.to_owned(), self.account.imap_port as u16)).map_err(|e| PluginImapError::ConnectionError(format!("TCP connection failed: {}", e)))?;
                let client = imap::Client::new(stream);
                let session = client.login(&self.account.email_address, password).map_err(|(e, _)| PluginImapError::AuthError(format!("Authentication failed: {}", e)))?;
                Ok(PluginImapSession::Plain(session))
            }
        }
    }
}

#[derive(Debug)]
struct DangerousAcceptAllVerifier;
impl rustls::client::danger::ServerCertVerifier for DangerousAcceptAllVerifier {
    fn verify_server_cert(
        &self,
        _end_entity: &rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[rustls::pki_types::CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &rustls::pki_types::CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }
    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &rustls::pki_types::CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        match rustls::crypto::CryptoProvider::get_default() {
            Some(cp) => cp.signature_verification_algorithms.supported_schemes(),
            None => {
                log(
                    "warn",
                    "Rustls CryptoProvider default is not initialized; using empty verify schemes",
                );
                Vec::new()
            }
        }
    }
}

pub enum PluginImapSession {
    Tls(Box<imap::Session<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>>),
    Plain(imap::Session<TcpStream>),
}
impl PluginImapSession {

    pub fn list_folders(&mut self) -> Result<Vec<PluginMailFolderInfo>, PluginImapError> {
        let folders = match self {
            Self::Tls(s) => s.list(None, Some("*")),
            Self::Plain(s) => s.list(None, Some("*")),
        }
        .map_err(|e| PluginImapError::CommandError(format!("LIST failed: {}", e)))?;
        let mut result = Vec::new();
        for folder in folders.iter() {
            let raw_name = folder.name().to_string();
            let clean_name = raw_name.trim_matches('"').to_string();

            let attrs_str = format!("{:?}", folder.attributes());
            let is_selectable = !attrs_str.contains("NoSelect");

            let display_name = decode_utf7_imap(&clean_name);
            let name_upper = display_name.to_uppercase();
            let is_system = matches!(
                name_upper.as_str(),
                "INBOX"
                    | "SENT"
                    | "DRAFTS"
                    | "TRASH"
                    | "JUNK"
                    | "SPAM"
                    | "ARCHIVE"
                    | "SENT MESSAGES"
                    | "DELETED MESSAGES"
                    | "收件箱"
                    | "草稿箱"
                    | "已发送"
                    | "已删除"
                    | "垃圾邮件"
            );
            result.push(PluginMailFolderInfo {
                name: clean_name,
                display_name,
                delimiter: folder.delimiter().map(|s| s.to_string()),
                is_system,
                is_selectable,
            });
        }
        Ok(result)
    }


    pub fn fetch_uid_list(
        &mut self,
        folder_name: &str,
        min_uid: Option<i64>,
    ) -> Result<(Vec<i64>, i64), PluginImapError> {

        let mailbox = match self {
            Self::Tls(s) => s.select(folder_name),
            Self::Plain(s) => s.select(folder_name),
        }
        .map_err(|e| PluginImapError::CommandError(format!("SELECT failed: {}", e)))?;
        let uid_validity = match mailbox.uid_validity {
            Some(v) => v as i64,
            None => {
                log(
                    "warn",
                    "IMAP mailbox UIDVALIDITY is missing; using explicit fallback 0",
                );
                0
            }
        };

        let search_query = if let Some(min) = min_uid {
            format!("UID {}:*", min)
        } else {
            "ALL".to_string()
        };
        let uids = match self {
            Self::Tls(s) => s.uid_search(&search_query),
            Self::Plain(s) => s.uid_search(&search_query),
        }
        .map_err(|e| PluginImapError::CommandError(format!("UID SEARCH failed: {}", e)))?;
        Ok((uids.iter().map(|&uid| uid as i64).collect(), uid_validity))
    }


    pub fn search_messages(
        &mut self,
        folder_name: &str,
        query: &str,
    ) -> Result<Vec<i64>, PluginImapError> {

        match self {
            Self::Tls(s) => s.select(folder_name),
            Self::Plain(s) => s.select(folder_name),
        }
        .map_err(|e| PluginImapError::CommandError(format!("SELECT failed: {}", e)))?;


        let imap_query = format!("OR SUBJECT \"{0}\" OR BODY \"{0}\" FROM \"{0}\"", query);
        let uids = match self {
            Self::Tls(s) => s.uid_search(&imap_query),
            Self::Plain(s) => s.uid_search(&imap_query),
        }
        .map_err(|e| PluginImapError::CommandError(format!("UID SEARCH failed: {}", e)))?;
        Ok(uids.iter().map(|&uid| uid as i64).collect())
    }

    pub fn fetch_metadata(
        &mut self,
        folder_name: &str,
        uid: i64,
    ) -> Result<PluginMailMetadata, PluginImapError> {

        match self {
            Self::Tls(s) => s.select(folder_name),
            Self::Plain(s) => s.select(folder_name),
        }
        .map_err(|e| PluginImapError::CommandError(format!("SELECT failed: {}", e)))?;

        let messages = match self {
            Self::Tls(s) => s.uid_fetch(
                uid.to_string(),
                "(ENVELOPE FLAGS RFC822.SIZE BODYSTRUCTURE)",
            ),
            Self::Plain(s) => s.uid_fetch(
                uid.to_string(),
                "(ENVELOPE FLAGS RFC822.SIZE BODYSTRUCTURE)",
            ),
        }
        .map_err(|e| PluginImapError::CommandError(format!("UID FETCH failed: {}", e)))?;
        let fetch = messages.iter().next().ok_or(PluginImapError::NotFound)?;
        parse_email_metadata(fetch, uid)
    }

    pub fn fetch_metadata_selected(&mut self, uid: i64) -> Result<PluginMailMetadata, PluginImapError> {
        let messages = match self {
            Self::Tls(s) => s.uid_fetch(
                uid.to_string(),
                "(ENVELOPE FLAGS RFC822.SIZE BODYSTRUCTURE)",
            ),
            Self::Plain(s) => s.uid_fetch(
                uid.to_string(),
                "(ENVELOPE FLAGS RFC822.SIZE BODYSTRUCTURE)",
            ),
        }
        .map_err(|e| PluginImapError::CommandError(format!("UID FETCH failed: {}", e)))?;
        let fetch = messages.iter().next().ok_or(PluginImapError::NotFound)?;
        parse_email_metadata(fetch, uid)
    }


    pub fn fetch_content_selected(&mut self, uid: i64) -> Result<Vec<u8>, PluginImapError> {
        let messages = match self {
            Self::Tls(s) => s.uid_fetch(uid.to_string(), "RFC822"),
            Self::Plain(s) => s.uid_fetch(uid.to_string(), "RFC822"),
        }
        .map_err(|e| PluginImapError::CommandError(format!("UID FETCH failed: {}", e)))?;
        let fetch = messages.iter().next().ok_or(PluginImapError::NotFound)?;
        let body = fetch
            .body()
            .ok_or_else(|| PluginImapError::ParseError("No body found".to_string()))?;
        Ok(body.to_vec())
    }
}

fn parse_email_metadata(
    fetch: &imap::types::Fetch,
    uid: i64,
) -> Result<PluginMailMetadata, PluginImapError> {

        let envelope = fetch
            .envelope()
            .ok_or_else(|| PluginImapError::ParseError("No envelope found".to_string()))?;
        let subject_raw = envelope
            .subject
            .as_ref()
            .and_then(|s| std::str::from_utf8(s).ok())
            .unwrap_or("(no subject)");
        let subject = decode_header(subject_raw);
        let from = match envelope
            .from
            .as_ref()
            .and_then(|addrs| addrs.first())
            .map(|addr| {
                let mailbox = addr
                    .mailbox
                    .as_ref()
                    .and_then(|m| std::str::from_utf8(m).ok())
                    .unwrap_or("unknown");
                let host = addr
                    .host
                    .as_ref()
                    .and_then(|h| std::str::from_utf8(h).ok())
                    .unwrap_or("unknown");
                let addr_str = format!("{}@{}", mailbox, host);
                if let Some(name_bytes) = &addr.name
                    && let Ok(name_str) = std::str::from_utf8(name_bytes)
                {
                    let decoded_name = decode_header(name_str);
                    return format!("{} <{}>", decoded_name, addr_str);
                }
                addr_str
            }) {
            Some(v) => v,
            None => "unknown".to_string(),
        };
        let date = match envelope
            .date
            .as_ref()
            .and_then(|d| std::str::from_utf8(d).ok())
        {
            Some(v) => v.to_string(),
            None => String::new(),
        };
        let message_id = envelope
            .message_id
            .as_ref()
            .and_then(|id| std::str::from_utf8(id).ok())
            .map(|id| id.trim().to_string())
            .filter(|id| !id.is_empty());
        let size = match fetch.size {
            Some(v) => v as i64,
            None => 0,
        };
        let is_flagged = fetch
            .flags()
            .iter()
            .any(|f| f == &imap::types::Flag::Flagged);
        let is_read = fetch.flags().iter().any(|f| f == &imap::types::Flag::Seen);

        let has_attachments = if let Some(bs) = fetch.bodystructure() {
            has_attachments_in_structure(bs)
        } else {
            false
        };
        Ok(PluginMailMetadata {
            uid,
            message_id,
            subject,
            from,
            date,
            size,
            is_flagged,
            is_read,
            has_attachments,
        })
    }
impl PluginImapSession {

    pub fn fetch_content(&mut self, folder_name: &str, uid: i64) -> Result<Vec<u8>, PluginImapError> {

        match self {
            Self::Tls(s) => s.select(folder_name),
            Self::Plain(s) => s.select(folder_name),
        }
        .map_err(|e| PluginImapError::CommandError(format!("SELECT failed: {}", e)))?;

        let messages = match self {
            Self::Tls(s) => s.uid_fetch(uid.to_string(), "RFC822"),
            Self::Plain(s) => s.uid_fetch(uid.to_string(), "RFC822"),
        }
        .map_err(|e| PluginImapError::CommandError(format!("UID FETCH failed: {}", e)))?;
        let fetch = messages.iter().next().ok_or(PluginImapError::NotFound)?;
        let body = fetch
            .body()
            .ok_or_else(|| PluginImapError::ParseError("No body found".to_string()))?;
        Ok(body.to_vec())
    }

    pub fn mark_read(
        &mut self,
        folder_name: &str,
        uid: i64,
        is_read: bool,
    ) -> Result<(), PluginImapError> {

        match self {
            Self::Tls(s) => s.select(folder_name),
            Self::Plain(s) => s.select(folder_name),
        }
        .map_err(|e| PluginImapError::CommandError(format!("SELECT failed: {}", e)))?;
        let flag = if is_read {
            "+FLAGS (\\Seen)"
        } else {
            "-FLAGS (\\Seen)"
        };
        match self {
            Self::Tls(s) => s.uid_store(uid.to_string(), flag),
            Self::Plain(s) => s.uid_store(uid.to_string(), flag),
        }
        .map_err(|e| PluginImapError::CommandError(format!("UID STORE failed: {}", e)))?;
        Ok(())
    }

    pub fn disconnect(&mut self) -> Result<(), PluginImapError> {
        match self {
            Self::Tls(s) => s.logout(),
            Self::Plain(s) => s.logout(),
        }
        .map_err(|e| PluginImapError::CommandError(format!("Logout failed: {}", e)))?;
        Ok(())
    }
}

fn has_attachments_in_structure(structure: &imap_proto::types::BodyStructure) -> bool {
    use imap_proto::types::BodyStructure;
    match structure {
        BodyStructure::Basic { common, .. } => {

            if let Some(disp) = &common.disposition
                && disp.ty.to_lowercase() == "attachment"
            {
                return true;
            }

            let ty = common.ty.ty.to_lowercase();
            !matches!(ty.as_str(), "text" | "multipart" | "message")
        }
        BodyStructure::Text { common, .. } => {
            if let Some(disp) = &common.disposition
                && disp.ty.to_lowercase() == "attachment"
            {
                return true;
            }
            let ty = common.ty.ty.to_lowercase();
            !matches!(ty.as_str(), "text" | "multipart" | "message")
        }
        BodyStructure::Multipart { bodies, .. } => {

            bodies.iter().any(has_attachments_in_structure)
        }
        BodyStructure::Message { body, .. } => {

            has_attachments_in_structure(body)
        }
    }
}


fn decode_utf7_imap(input: &str) -> String {
    let mut result = String::new();
    let mut i = 0;
    let bytes = input.as_bytes();
    while let Some(&b) = bytes.get(i) {
        if b == b'&' {
            i += 1;
            let start = i;
            while let Some(&b_inner) = bytes.get(i) {
                if b_inner == b'-' {
                    break;
                }
                i += 1;
            }
            if let Some(&b_end) = bytes.get(i) {
                if b_end == b'-' {
                    let b64_part = input.get(start..i).unwrap_or_default();
                    if b64_part.is_empty() {
                        result.push('&');
                    } else {
                        let b64_standard = b64_part.replace(',', "/");
                        if let Ok(decoded) =
                            base64::engine::general_purpose::STANDARD_NO_PAD.decode(b64_standard)
                        {
                            let utf16_units: Vec<u16> = decoded
                                .chunks_exact(2)
                                .filter_map(|c| {
                                    let high = c.first().copied()?;
                                    let low = c.get(1).copied()?;
                                    Some(u16::from_be_bytes([high, low]))
                                })
                                .collect();
                            if let Ok(decoded_str) = String::from_utf16(&utf16_units) {
                                result.push_str(&decoded_str);
                            } else {
                                result.push_str(&format!("&{}-", b64_part));
                            }
                        } else {
                            result.push_str(&format!("&{}-", b64_part));
                        }
                    }
                    i += 1;
                } else {
                    result.push('&');
                    let remainder = input.get(start..).unwrap_or_default();
                    result.push_str(remainder);
                }
            } else {
                result.push('&');
                let remainder = input.get(start..).unwrap_or_default();
                result.push_str(remainder);
            }
        } else {
            result.push(b as char);
            i += 1;
        }
    }
    result
}

fn decode_header(input: &str) -> String {
    if !input.contains("=?") {
        return input.to_string();
    }
    let input_clean = input.replace("\r\n", "").replace('\n', "");
    let raw_header = format!("Subject: {}\n\n", input_clean);
    if let Some(msg) = mail_parser::MessageParser::default().parse(raw_header.as_bytes())
        && let Some(s) = msg.subject()
        && !s.is_empty()
    {
        return s.to_string();
    }
    input.to_string()
}

#[derive(Debug, Clone)]
pub struct PluginMailFolderInfo {
    pub name: String,
    pub display_name: String,
    pub delimiter: Option<String>,
    pub is_system: bool,
    pub is_selectable: bool,
}

#[derive(Debug, Clone)]
pub struct PluginMailMetadata {
    pub uid: i64,
    pub message_id: Option<String>,
    pub subject: String,
    pub from: String,
    pub date: String,
    pub size: i64,
    pub is_flagged: bool,
    pub is_read: bool,
    pub has_attachments: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum PluginImapError {
    #[error("Not connected to server")]
    NotConnected,
    #[error("Connection error: {0}")]
    ConnectionError(String),
    #[error("Authentication error: {0}")]
    AuthError(String),
    #[error("Command error: {0}")]
    CommandError(String),
    #[error("Parse error: {0}")]
    ParseError(String),
    #[error("Email not found")]
    NotFound,
    #[error("Crypto error: {0}")]
    CryptoError(String),
}
