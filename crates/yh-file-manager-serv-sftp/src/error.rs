use russh_sftp::protocol::StatusCode;
use thiserror::Error;
use yh_filemanager_vfs_storage_hub::VfsError;
use yh_filemanager_vfs_storage_hub::business::VfsCommonError;

#[derive(Error, Debug)]
pub enum SftpError {

    #[error("Unauthorized")]
    Unauthorized,

    #[error("Authentication failed")]
    AuthFailed,

    #[error("Invalid session")]
    InvalidSession,

    #[error("Path not found: {0}")]
    PathNotFound(String),

    #[error("Access denied: {0}")]
    AccessDenied(String),

    #[error("IO error: {0}")]
    IO(String),

    #[error("Database error: {0}")]
    Database(String),

    #[error("Protocol error: {0}")]
    Protocol(String),

    #[error("SSH error: {0}")]
    Ssh(String),

    #[error("Key error: {0}")]
    Key(String),

    #[error("Invalid parameter: {0}")]
    InvalidParameter(String),

    #[error("Internal error: {0}")]
    Internal(String),

    #[error("Connection error: {0}")]
    Connection(String),

    #[error("File exists: {0}")]
    FileExists(String),

    #[error("Not a directory: {0}")]
    NotDirectory(String),

    #[error("Is a directory: {0}")]
    IsDirectory(String),
}

pub type Result<T> = std::result::Result<T, SftpError>;
impl From<std::io::Error> for SftpError {
    fn from(err: std::io::Error) -> Self {
        match err.kind() {
            std::io::ErrorKind::NotFound => SftpError::PathNotFound(err.to_string()),
            std::io::ErrorKind::PermissionDenied => SftpError::AccessDenied(err.to_string()),
            std::io::ErrorKind::AlreadyExists => SftpError::FileExists(err.to_string()),
            _ => SftpError::IO(err.to_string()),
        }
    }
}
impl From<std::str::Utf8Error> for SftpError {
    fn from(err: std::str::Utf8Error) -> Self {
        SftpError::Protocol(err.to_string())
    }
}
impl From<yh_rust_crypto::russh::Error> for SftpError {
    fn from(err: yh_rust_crypto::russh::Error) -> Self {
        SftpError::Ssh(err.to_string())
    }
}
impl From<ssh_key::Error> for SftpError {
    fn from(err: ssh_key::Error) -> Self {
        SftpError::Key(err.to_string())
    }
}
impl From<sea_orm::DbErr> for SftpError {
    fn from(err: sea_orm::DbErr) -> Self {
        SftpError::Database(err.to_string())
    }
}
impl From<VfsCommonError> for SftpError {
    fn from(err: VfsCommonError) -> Self {
        match err {
            VfsCommonError::Database(e) => SftpError::Database(e.to_string()),
            VfsCommonError::Internal(s) => SftpError::Internal(s),
        }
    }
}
impl SftpError {

    pub fn to_sftp_status(&self) -> StatusCode {
        match self {
            SftpError::PathNotFound(_) => StatusCode::NoSuchFile,
            SftpError::AccessDenied(_) | SftpError::Unauthorized | SftpError::AuthFailed => {
                StatusCode::PermissionDenied
            }
            SftpError::FileExists(_) => StatusCode::Failure,
            SftpError::NotDirectory(_) => StatusCode::Failure,
            SftpError::IsDirectory(_) => StatusCode::Failure,
            SftpError::InvalidParameter(_) => StatusCode::BadMessage,
            SftpError::Protocol(_) => StatusCode::BadMessage,
            SftpError::IO(s) if s.contains("Quota exceeded") => StatusCode::PermissionDenied,
            SftpError::IO(_) => StatusCode::Failure,
            _ => StatusCode::Failure,
        }
    }
}
pub trait VfsErrorToSftpStatus {
    fn to_sftp_status(&self) -> StatusCode;
}
impl VfsErrorToSftpStatus for VfsError {
    fn to_sftp_status(&self) -> StatusCode {
        match self {
            VfsError::NotFound(_) => StatusCode::NoSuchFile,
            VfsError::PermissionDenied(_) => StatusCode::PermissionDenied,
            VfsError::QuotaExceeded => StatusCode::PermissionDenied,
            _ => StatusCode::Failure,
        }
    }
}
