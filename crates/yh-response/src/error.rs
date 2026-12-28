use crate::Resp;
use axum::{
    Json as AxumJson,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use std::sync::Arc;
use utoipa::ToSchema;
use yh_console_log::yhlog;

#[derive(Debug, Clone, Serialize, ToSchema)]
pub enum ErrorCode {

    InternalError,
    BadRequest,
    Unauthorized,
    Forbidden,
    NotFound,
    ValidationError,
    DatabaseError,
    ConfigReadFailed,
    ConfigWriteFailed,
    ConfigValidationFailed,
    ConfigReloadUnavailable,
    ConfigTemplateUnavailable,
    ConfigReloadFailed,
    MissingRequiredConfig,
    SetupSecurityViolation,
    DatabaseConnectionFailed,
    KvConnectionFailed,
    MultipartParseFailed,
    RequestPayloadTooLarge,
    FileUploadMissing,
    ImapOperationFailed,
    EmailParseFailed,
    EmailMessageNotFound,
    EmailAccountNotFound,
    EmailFolderNotFound,
    EmailAttachmentNotFound,
    ChatDataAccessFailed,
    NotifyDataAccessFailed,
    SessionOperationFailed,
    UserContextMissing,
    UserDataAccessFailed,
    UserOperationFailed,
    EmailDataAccessFailed,
    FileManagerDataAccessFailed,
    SerializationFailed,
    TokenGenerationFailed,
    IntegrationServiceUnavailable,
    FeatureDisabled,

    UserNotFound,
    InvalidPassword,
    UserAlreadyExists,
    TokenExpired,
    RegistrationDisabled,
    CaptchaRequired,
    InvalidCaptcha,
    TooManyAttempts,
    InvalidCredentials,
    TotpRequired,
    TotpInvalid,
    TotpNotEnabled,
    TotpAlreadyEnabled,
    ClientPasswordNotFound,
    ClientPasswordLimitReached,
    InvalidClientPasswordName,
    InvalidUserId,
    PermissionDenied,
    UsernameAlreadyInUse,
    ProfileUpdateFailed,
    SecurityQuestionRequired,
    PasswordMismatch,
    InvalidSecurityAnswer,
    SessionNotFound,
    AccountDisabled,
    VerificationCodeError,
    InvalidTargetType,
    InvalidToken,
    TokenMismatch,
    ShareNotFound,
    PasswordRequired,
    TaskNotFound,
    TaskExecutionFailed,
    AdminAccessRequired,
    InvalidParameter,
    SecurityTimeout,
    MaxDevicesExceeded,
    FileNotFound,
    FileAlreadyExists,
    StorageQuotaExceeded,
    PathTraversalForbidden,
    InvalidPath,
    FileOperationFailed,
    CompressionLevelExceeded,
    CompressionFormatNotSupported,
    ArchiveBrowsingDisabled,
    StorageMaintenanceMode,
    InvalidRangeHeader,
    DirectoryOperationNotAllowed,
    ShareExpired,
    ShareAccessDisabled,
    ShareCredentialInvalid,
    ThumbnailGenerationFailed,
    ThumbnailNotSupported,
    StorageEngineUnavailable,
    FileContentEmpty,
    OperationNotSupported,
    FileIntegrityCheckFailed,

    ChatInviteNotFound,
    ChatInviteExpired,
    ChatInviteRevoked,
    ChatGroupNotFound,
    ChatGroupLimitReached,
    ChatNotGroupMember,
    ChatMessageTooLarge,
    ChatRateLimitExceeded,
    ChatUnauthorized,
}
impl ErrorCode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ErrorCode::InternalError => "INTERNAL_ERROR",
            ErrorCode::BadRequest => "BAD_REQUEST",
            ErrorCode::Unauthorized => "UNAUTHORIZED",
            ErrorCode::Forbidden => "FORBIDDEN",
            ErrorCode::NotFound => "NOT_FOUND",
            ErrorCode::ValidationError => "VALIDATION_ERROR",
            ErrorCode::DatabaseError => "DATABASE_ERROR",
            ErrorCode::ConfigReadFailed => "CONFIG_READ_FAILED",
            ErrorCode::ConfigWriteFailed => "CONFIG_WRITE_FAILED",
            ErrorCode::ConfigValidationFailed => "CONFIG_VALIDATION_FAILED",
            ErrorCode::ConfigReloadUnavailable => "CONFIG_RELOAD_UNAVAILABLE",
            ErrorCode::ConfigTemplateUnavailable => "CONFIG_TEMPLATE_UNAVAILABLE",
            ErrorCode::ConfigReloadFailed => "CONFIG_RELOAD_FAILED",
            ErrorCode::MissingRequiredConfig => "MISSING_REQUIRED_CONFIG",
            ErrorCode::SetupSecurityViolation => "SETUP_SECURITY_VIOLATION",
            ErrorCode::DatabaseConnectionFailed => "DATABASE_CONNECTION_FAILED",
            ErrorCode::KvConnectionFailed => "KV_CONNECTION_FAILED",
            ErrorCode::MultipartParseFailed => "MULTIPART_PARSE_FAILED",
            ErrorCode::RequestPayloadTooLarge => "REQUEST_PAYLOAD_TOO_LARGE",
            ErrorCode::FileUploadMissing => "FILE_UPLOAD_MISSING",
            ErrorCode::ImapOperationFailed => "IMAP_OPERATION_FAILED",
            ErrorCode::EmailParseFailed => "EMAIL_PARSE_FAILED",
            ErrorCode::EmailMessageNotFound => "EMAIL_MESSAGE_NOT_FOUND",
            ErrorCode::EmailAccountNotFound => "EMAIL_ACCOUNT_NOT_FOUND",
            ErrorCode::EmailFolderNotFound => "EMAIL_FOLDER_NOT_FOUND",
            ErrorCode::EmailAttachmentNotFound => "EMAIL_ATTACHMENT_NOT_FOUND",
            ErrorCode::ChatDataAccessFailed => "CHAT_DATA_ACCESS_FAILED",
            ErrorCode::NotifyDataAccessFailed => "NOTIFY_DATA_ACCESS_FAILED",
            ErrorCode::SessionOperationFailed => "SESSION_OPERATION_FAILED",
            ErrorCode::UserContextMissing => "USER_CONTEXT_MISSING",
            ErrorCode::UserDataAccessFailed => "USER_DATA_ACCESS_FAILED",
            ErrorCode::UserOperationFailed => "USER_OPERATION_FAILED",
            ErrorCode::EmailDataAccessFailed => "EMAIL_DATA_ACCESS_FAILED",
            ErrorCode::FileManagerDataAccessFailed => "FILE_MANAGER_DATA_ACCESS_FAILED",
            ErrorCode::SerializationFailed => "SERIALIZATION_FAILED",
            ErrorCode::TokenGenerationFailed => "TOKEN_GENERATION_FAILED",
            ErrorCode::IntegrationServiceUnavailable => "INTEGRATION_SERVICE_UNAVAILABLE",
            ErrorCode::FeatureDisabled => "FEATURE_DISABLED",
            ErrorCode::UserNotFound => "USER_NOT_FOUND",
            ErrorCode::InvalidPassword => "INVALID_PASSWORD",
            ErrorCode::UserAlreadyExists => "USER_ALREADY_EXISTS",
            ErrorCode::TokenExpired => "TOKEN_EXPIRED",
            ErrorCode::RegistrationDisabled => "REGISTRATION_DISABLED",
            ErrorCode::CaptchaRequired => "CAPTCHA_REQUIRED",
            ErrorCode::InvalidCaptcha => "INVALID_CAPTCHA",
            ErrorCode::TooManyAttempts => "TOO_MANY_ATTEMPTS",
            ErrorCode::InvalidCredentials => "INVALID_CREDENTIALS",
            ErrorCode::TotpRequired => "totp_required",
            ErrorCode::TotpInvalid => "totp_invalid",
            ErrorCode::TotpNotEnabled => "totp_not_enabled",
            ErrorCode::TotpAlreadyEnabled => "totp_already_enabled",
            ErrorCode::ClientPasswordNotFound => "client_password_not_found",
            ErrorCode::ClientPasswordLimitReached => "client_password_limit_reached",
            ErrorCode::InvalidClientPasswordName => "invalid_client_password_name",
            ErrorCode::InvalidUserId => "INVALID_USER_ID",
            ErrorCode::PermissionDenied => "PERMISSION_DENIED",
            ErrorCode::UsernameAlreadyInUse => "USERNAME_ALREADY_IN_USE",
            ErrorCode::ProfileUpdateFailed => "PROFILE_UPDATE_FAILED",
            ErrorCode::SecurityQuestionRequired => "SECURITY_QUESTION_REQUIRED",
            ErrorCode::PasswordMismatch => "PASSWORD_MISMATCH",
            ErrorCode::InvalidSecurityAnswer => "INVALID_SECURITY_ANSWER",
            ErrorCode::SessionNotFound => "SESSION_NOT_FOUND",
            ErrorCode::AccountDisabled => "ACCOUNT_DISABLED",
            ErrorCode::VerificationCodeError => "VERIFICATION_CODE_ERROR",
            ErrorCode::InvalidTargetType => "INVALID_TARGET_TYPE",
            ErrorCode::InvalidToken => "INVALID_TOKEN",
            ErrorCode::TokenMismatch => "TOKEN_MISMATCH",
            ErrorCode::ShareNotFound => "SHARE_NOT_FOUND",
            ErrorCode::PasswordRequired => "PASSWORD_REQUIRED",
            ErrorCode::TaskNotFound => "TASK_NOT_FOUND",
            ErrorCode::TaskExecutionFailed => "TASK_EXECUTION_FAILED",
            ErrorCode::AdminAccessRequired => "ADMIN_ACCESS_REQUIRED",
            ErrorCode::InvalidParameter => "INVALID_PARAMETER",
            ErrorCode::SecurityTimeout => "SECURITY_TIMEOUT",
            ErrorCode::MaxDevicesExceeded => "MAX_DEVICES_EXCEEDED",
            ErrorCode::FileNotFound => "FILE_NOT_FOUND",
            ErrorCode::FileAlreadyExists => "FILE_ALREADY_EXISTS",
            ErrorCode::StorageQuotaExceeded => "STORAGE_QUOTA_EXCEEDED",
            ErrorCode::PathTraversalForbidden => "PATH_TRAVERSAL_FORBIDDEN",
            ErrorCode::InvalidPath => "INVALID_PATH",
            ErrorCode::FileOperationFailed => "FILE_OPERATION_FAILED",
            ErrorCode::CompressionLevelExceeded => "COMPRESSION_LEVEL_EXCEEDED",
            ErrorCode::CompressionFormatNotSupported => "COMPRESSION_FORMAT_NOT_SUPPORTED",
            ErrorCode::ArchiveBrowsingDisabled => "ARCHIVE_BROWSING_DISABLED",
            ErrorCode::StorageMaintenanceMode => "STORAGE_MAINTENANCE_MODE",
            ErrorCode::InvalidRangeHeader => "INVALID_RANGE_HEADER",
            ErrorCode::DirectoryOperationNotAllowed => "DIRECTORY_OPERATION_NOT_ALLOWED",
            ErrorCode::ShareExpired => "SHARE_EXPIRED",
            ErrorCode::ShareAccessDisabled => "SHARE_ACCESS_DISABLED",
            ErrorCode::ShareCredentialInvalid => "SHARE_CREDENTIAL_INVALID",
            ErrorCode::ThumbnailGenerationFailed => "THUMBNAIL_GENERATION_FAILED",
            ErrorCode::ThumbnailNotSupported => "THUMBNAIL_NOT_SUPPORTED",
            ErrorCode::StorageEngineUnavailable => "STORAGE_ENGINE_UNAVAILABLE",
            ErrorCode::FileContentEmpty => "FILE_CONTENT_EMPTY",
            ErrorCode::OperationNotSupported => "OPERATION_NOT_SUPPORTED",
            ErrorCode::FileIntegrityCheckFailed => "FILE_INTEGRITY_CHECK_FAILED",
            ErrorCode::ChatInviteNotFound => "CHAT_INVITE_NOT_FOUND",
            ErrorCode::ChatInviteExpired => "CHAT_INVITE_EXPIRED",
            ErrorCode::ChatInviteRevoked => "CHAT_INVITE_REVOKED",
            ErrorCode::ChatGroupNotFound => "CHAT_GROUP_NOT_FOUND",
            ErrorCode::ChatGroupLimitReached => "CHAT_GROUP_LIMIT_REACHED",
            ErrorCode::ChatNotGroupMember => "CHAT_NOT_GROUP_MEMBER",
            ErrorCode::ChatMessageTooLarge => "CHAT_MESSAGE_TOO_LARGE",
            ErrorCode::ChatRateLimitExceeded => "CHAT_RATE_LIMIT_EXCEEDED",
            ErrorCode::ChatUnauthorized => "CHAT_UNAUTHORIZED",
        }
    }
    pub fn http_status(&self) -> StatusCode {
        match self {
            ErrorCode::InternalError
            | ErrorCode::DatabaseError
            | ErrorCode::FileOperationFailed
            | ErrorCode::ProfileUpdateFailed
            | ErrorCode::TaskExecutionFailed
            | ErrorCode::ThumbnailGenerationFailed
            | ErrorCode::ImapOperationFailed
            | ErrorCode::EmailParseFailed
            | ErrorCode::ChatDataAccessFailed
            | ErrorCode::NotifyDataAccessFailed
            | ErrorCode::SessionOperationFailed
            | ErrorCode::UserDataAccessFailed
            | ErrorCode::UserOperationFailed
            | ErrorCode::EmailDataAccessFailed
            | ErrorCode::FileManagerDataAccessFailed
            | ErrorCode::SerializationFailed => StatusCode::INTERNAL_SERVER_ERROR,
            ErrorCode::BadRequest
            | ErrorCode::ValidationError
            | ErrorCode::InvalidPath
            | ErrorCode::InvalidPassword
            | ErrorCode::CaptchaRequired
            | ErrorCode::InvalidCaptcha
            | ErrorCode::InvalidUserId
            | ErrorCode::SecurityQuestionRequired
            | ErrorCode::PasswordMismatch
            | ErrorCode::InvalidSecurityAnswer
            | ErrorCode::SessionNotFound
            | ErrorCode::VerificationCodeError
            | ErrorCode::InvalidTargetType
            | ErrorCode::InvalidToken
            | ErrorCode::CompressionLevelExceeded
            | ErrorCode::CompressionFormatNotSupported
            | ErrorCode::SecurityTimeout
            | ErrorCode::ChatInviteExpired
            | ErrorCode::ChatInviteRevoked
            | ErrorCode::ChatGroupLimitReached
            | ErrorCode::ChatMessageTooLarge
            | ErrorCode::InvalidRangeHeader
            | ErrorCode::DirectoryOperationNotAllowed
            | ErrorCode::ThumbnailNotSupported
            | ErrorCode::FileContentEmpty
            | ErrorCode::OperationNotSupported
            | ErrorCode::FileIntegrityCheckFailed
            | ErrorCode::ConfigValidationFailed
            | ErrorCode::MissingRequiredConfig
            | ErrorCode::SetupSecurityViolation
            | ErrorCode::MultipartParseFailed
            | ErrorCode::TotpNotEnabled
            | ErrorCode::TotpAlreadyEnabled
            | ErrorCode::ClientPasswordLimitReached
            | ErrorCode::InvalidClientPasswordName
            | ErrorCode::InvalidParameter => StatusCode::BAD_REQUEST,
            ErrorCode::TokenGenerationFailed => StatusCode::BAD_REQUEST,
            ErrorCode::Unauthorized
            | ErrorCode::TokenExpired
            | ErrorCode::InvalidCredentials
            | ErrorCode::TotpRequired
            | ErrorCode::TotpInvalid
            | ErrorCode::ChatUnauthorized
            | ErrorCode::ShareCredentialInvalid
            | ErrorCode::UserContextMissing => StatusCode::UNAUTHORIZED,
            ErrorCode::Forbidden
            | ErrorCode::PathTraversalForbidden
            | ErrorCode::StorageQuotaExceeded
            | ErrorCode::RegistrationDisabled
            | ErrorCode::PermissionDenied
            | ErrorCode::AccountDisabled
            | ErrorCode::TokenMismatch
            | ErrorCode::PasswordRequired
            | ErrorCode::AdminAccessRequired
            | ErrorCode::MaxDevicesExceeded
            | ErrorCode::ArchiveBrowsingDisabled
            | ErrorCode::ShareAccessDisabled
            | ErrorCode::ChatNotGroupMember
            | ErrorCode::FeatureDisabled => StatusCode::FORBIDDEN,
            ErrorCode::NotFound
            | ErrorCode::UserNotFound
            | ErrorCode::FileNotFound
            | ErrorCode::ShareNotFound
            | ErrorCode::ChatInviteNotFound
            | ErrorCode::ChatGroupNotFound
            | ErrorCode::TaskNotFound
            | ErrorCode::ClientPasswordNotFound
            | ErrorCode::EmailMessageNotFound
            | ErrorCode::EmailAccountNotFound
            | ErrorCode::EmailFolderNotFound
            | ErrorCode::EmailAttachmentNotFound
            | ErrorCode::FileUploadMissing => StatusCode::NOT_FOUND,
            ErrorCode::ShareExpired => StatusCode::GONE,
            ErrorCode::StorageMaintenanceMode
            | ErrorCode::StorageEngineUnavailable
            | ErrorCode::ConfigReloadUnavailable
            | ErrorCode::ConfigTemplateUnavailable
            | ErrorCode::ConfigReloadFailed
            | ErrorCode::DatabaseConnectionFailed
            | ErrorCode::KvConnectionFailed
            | ErrorCode::IntegrationServiceUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            ErrorCode::RequestPayloadTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            ErrorCode::ConfigReadFailed | ErrorCode::ConfigWriteFailed => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            ErrorCode::UserAlreadyExists
            | ErrorCode::FileAlreadyExists
            | ErrorCode::UsernameAlreadyInUse => StatusCode::CONFLICT,
            ErrorCode::TooManyAttempts | ErrorCode::ChatRateLimitExceeded => {
                StatusCode::TOO_MANY_REQUESTS
            }
        }
    }
}

#[derive(Debug)]
pub struct AppError {
    pub code: ErrorCode,
    pub message: String,
    pub request_id: Arc<str>,
    pub client_ip: Arc<str>,
}
impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{:?}] {}", self.code, self.message)
    }
}
impl std::error::Error for AppError {}
impl AppError {
    pub fn new(
        code: ErrorCode,
        message: impl Into<String>,
        request_id: Arc<str>,
        client_ip: Arc<str>,
    ) -> Self {
        Self {
            code,
            message: message.into(),
            request_id,
            client_ip,
        }
    }

    pub fn internal(message: impl Into<String>, request_id: Arc<str>, client_ip: Arc<str>) -> Self {
        Self::new(ErrorCode::InternalError, message, request_id, client_ip)
    }

    pub fn unauthorized(
        message: impl Into<String>,
        request_id: Arc<str>,
        client_ip: Arc<str>,
    ) -> Self {
        Self::new(ErrorCode::Unauthorized, message, request_id, client_ip)
    }
}
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = self.code.http_status();
        if status.is_server_error()
            || matches!(status, StatusCode::FORBIDDEN | StatusCode::CONFLICT)
        {
            let level = if status.is_server_error() {
                "error"
            } else {
                "warn"
            };
            yhlog(
                level,
                &format!(
                    "HTTP error response: status={} code={} request_id={} client_ip={} message={}",
                    status.as_u16(),
                    self.code.as_str(),
                    self.request_id,
                    self.client_ip,
                    self.message
                ),
            );
        }
        let resp = Resp::err_biz(
            status.as_u16(),
            self.code.as_str(),
            self.request_id,
            self.client_ip,
            self.message,
        );
        (status, AxumJson(resp)).into_response()
    }
}


pub fn generate_error_codes_ts() -> String {
    let variants: &[(i32, &str, &str)] = &[
        (10000, "InternalError", "Internal server error"),
        (10001, "BadRequest", "Bad request"),
        (10002, "Unauthorized", "Unauthorized"),
        (10003, "Forbidden", "Forbidden"),
        (10004, "NotFound", "Not found"),
        (10005, "ValidationError", "Validation error"),
        (10006, "DatabaseError", "Database error"),
        (10007, "ConfigReadFailed", "Config read failed"),
        (10008, "ConfigWriteFailed", "Config write failed"),
        (10009, "ConfigValidationFailed", "Config validation failed"),
        (10010, "ConfigReloadUnavailable", "Config reload unavailable"),
        (10011, "ConfigTemplateUnavailable", "Config template unavailable"),
        (10012, "ConfigReloadFailed", "Config reload failed"),
        (10013, "MissingRequiredConfig", "Missing required config"),
        (10014, "SetupSecurityViolation", "Setup security violation"),
        (10015, "DatabaseConnectionFailed", "Database connection failed"),
        (10016, "KvConnectionFailed", "KV connection failed"),
        (10017, "MultipartParseFailed", "Multipart parse failed"),
        (10018, "RequestPayloadTooLarge", "Request payload too large"),
        (10019, "FileUploadMissing", "File upload missing"),
        (10020, "ImapOperationFailed", "IMAP operation failed"),
        (10021, "EmailParseFailed", "Email parse failed"),
        (10022, "EmailMessageNotFound", "Email message not found"),
        (10023, "EmailAccountNotFound", "Email account not found"),
        (10024, "EmailFolderNotFound", "Email folder not found"),
        (10025, "EmailAttachmentNotFound", "Email attachment not found"),
        (10026, "ChatDataAccessFailed", "Chat data access failed"),
        (10027, "NotifyDataAccessFailed", "Notify data access failed"),
        (10028, "SessionOperationFailed", "Session operation failed"),
        (10029, "UserContextMissing", "User context missing"),
        (10030, "UserDataAccessFailed", "User data access failed"),
        (10031, "UserOperationFailed", "User operation failed"),
        (10032, "EmailDataAccessFailed", "Email data access failed"),
        (10033, "FileManagerDataAccessFailed", "File manager data access failed"),
        (10034, "SerializationFailed", "Serialization failed"),
        (10035, "TokenGenerationFailed", "Token generation failed"),
        (10036, "IntegrationServiceUnavailable", "Integration service unavailable"),
        (10037, "FeatureDisabled", "Feature disabled"),
        (11000, "UserNotFound", "User not found"),
        (11001, "InvalidPassword", "Invalid password"),
        (11002, "UserAlreadyExists", "User already exists"),
        (11003, "TokenExpired", "Token expired"),
        (11004, "RegistrationDisabled", "Registration disabled"),
        (11005, "CaptchaRequired", "Captcha required"),
        (11006, "InvalidCaptcha", "Invalid captcha"),
        (11007, "TotpRequired", "Authenticator code required"),
        (11008, "TotpInvalid", "Invalid authenticator or backup code"),
        (11009, "TotpNotEnabled", "Authenticator is not enabled"),
        (11010, "TotpAlreadyEnabled", "Authenticator is already enabled"),
        (11011, "ClientPasswordNotFound", "Client password not found"),
        (11012, "ClientPasswordLimitReached", "Client password limit reached"),
        (11013, "InvalidClientPasswordName", "Invalid client password name"),
        (12000, "FileNotFound", "File not found"),
        (12001, "FileAlreadyExists", "File already exists"),
        (12002, "FileAccessDenied", "File access denied"),
        (12003, "FileTooLarge", "File too large"),
        (12004, "FileOperationFailed", "File operation failed"),
        (12005, "FileStorageFull", "File storage full"),
        (12006, "FileQuotaExceeded", "File quota exceeded"),
        (12007, "FileNameInvalid", "File name invalid"),
        (12008, "FileTypeNotAllowed", "File type not allowed"),
        (12009, "FileEncryptionFailed", "File encryption failed"),
        (12010, "FileDecryptionFailed", "File decryption failed"),
        (12011, "FileVersionNotFound", "File version not found"),
        (12012, "FileLocked", "File locked"),
        (12013, "FilePathTraversal", "File path traversal detected"),
        (13000, "ShareNotFound", "Share not found"),
        (13001, "ShareExpired", "Share expired"),
        (13002, "ShareAccessDenied", "Share access denied"),
        (14000, "WebdavOperationFailed", "WebDAV operation failed"),
        (15000, "S3OperationFailed", "S3 operation failed"),
        (15001, "S3BucketNotFound", "S3 bucket not found"),
        (16000, "FtpOperationFailed", "FTP operation failed"),
        (16001, "FtpConnectionFailed", "FTP connection failed"),
        (17000, "SftpOperationFailed", "SFTP operation failed"),
        (17001, "SftpConnectionFailed", "SFTP connection failed"),
        (18000, "NextcloudOperationFailed", "Nextcloud operation failed"),
        (19000, "PluginOperationFailed", "Plugin operation failed"),
        (19001, "PluginNotFound", "Plugin not found"),
        (19002, "PluginAlreadyInstalled", "Plugin already installed"),
        (19003, "PluginInstallFailed", "Plugin install failed"),
        (20000, "ExtensionOperationFailed", "Extension operation failed"),
        (21000, "TaskOperationFailed", "Task operation failed"),
        (22000, "BackupOperationFailed", "Backup operation failed"),
        (24000, "ZeroTierOperationFailed", "ZeroTier operation failed"),
    ];

    let mut lines = vec!["export const ErrorCode = {".to_string()];
    for (code, name, _desc) in variants {
        lines.push(format!("  {}: {} as const,", name, code));
    }
    lines.push("} as const;".to_string());
    lines.push(String::new());
    lines.push("export type ErrorCodeType = (typeof ErrorCode)[keyof typeof ErrorCode];".to_string());
    lines.push(String::new());
    lines.push("export const ErrorMessages: Record<number, string> = {".to_string());
    for (code, _, desc) in variants {
        lines.push(format!("  [{}]: \"{}\",", code, desc));
    }
    lines.push("};".to_string());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;
    #[test]
    fn test_error_code_mapping() {
        assert_eq!(
            ErrorCode::InternalError.http_status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(ErrorCode::NotFound.http_status(), StatusCode::NOT_FOUND);
        assert_eq!(
            ErrorCode::Unauthorized.http_status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(ErrorCode::Forbidden.http_status(), StatusCode::FORBIDDEN);
        assert_eq!(ErrorCode::BadRequest.http_status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            ErrorCode::UserAlreadyExists.http_status(),
            StatusCode::CONFLICT
        );
        assert_eq!(
            ErrorCode::TooManyAttempts.http_status(),
            StatusCode::TOO_MANY_REQUESTS
        );
    }
    #[test]
    fn test_app_error_creation() {
        let req_id: Arc<str> = "req-1".into();
        let cip: Arc<str> = "127.0.0.1".into();
        let err = AppError::new(ErrorCode::NotFound, "Resource not found", req_id, cip);
        assert_eq!(err.code.as_str(), "NOT_FOUND");
        assert_eq!(err.message, "Resource not found");
        assert_eq!(err.request_id.as_ref(), "req-1");
        assert_eq!(err.client_ip.as_ref(), "127.0.0.1");
    }
    #[test]
    fn test_app_error_helpers() {
        let internal_err = AppError::internal(
            "something broke",
            Arc::<str>::from("req-2"),
            Arc::<str>::from("127.0.0.1"),
        );
        assert_eq!(internal_err.code.as_str(), "INTERNAL_ERROR");
        let unauthorized_err = AppError::unauthorized(
            "no login",
            Arc::<str>::from("req-2"),
            Arc::<str>::from("127.0.0.1"),
        );
        assert_eq!(unauthorized_err.code.as_str(), "UNAUTHORIZED");
    }
    #[test]
    fn test_error_code_as_str() {
        assert_eq!(ErrorCode::InternalError.as_str(), "INTERNAL_ERROR");
        assert_eq!(ErrorCode::BadRequest.as_str(), "BAD_REQUEST");
        assert_eq!(ErrorCode::Unauthorized.as_str(), "UNAUTHORIZED");
        assert_eq!(ErrorCode::Forbidden.as_str(), "FORBIDDEN");
        assert_eq!(ErrorCode::NotFound.as_str(), "NOT_FOUND");
        assert_eq!(ErrorCode::UserNotFound.as_str(), "USER_NOT_FOUND");
        assert_eq!(ErrorCode::FileNotFound.as_str(), "FILE_NOT_FOUND");
        assert_eq!(ErrorCode::TokenExpired.as_str(), "TOKEN_EXPIRED");
    }
    #[test]
    fn test_app_error_display() {
        let req_id: Arc<str> = "req-display".into();
        let cip: Arc<str> = "127.0.0.1".into();
        let err = AppError::new(
            ErrorCode::ValidationError,
            "Invalid input data",
            req_id,
            cip,
        );
        let display_string = format!("{}", err);
        assert!(display_string.contains("ValidationError"));
        assert!(display_string.contains("Invalid input data"));
    }
}
