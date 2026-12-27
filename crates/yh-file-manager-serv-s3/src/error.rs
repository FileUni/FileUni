use thiserror::Error;
pub type Result<T, E = S3Error> = std::result::Result<T, E>;

#[derive(Error, Debug)]
pub enum S3Error {
    #[error("Invalid bucket name: {0}")]
    InvalidBucketName(String),
    #[error("Access denied: {0}")]
    AccessDenied(String),
    #[error("Bucket already exists")]
    BucketAlreadyExists,
    #[error("Bucket not found: {0}")]
    BucketNotFound(String),
    #[error("Object not found: {0}")]
    ObjectNotFound(String),
    #[error("Invalid object key: {0}")]
    InvalidObjectKey(String),
    #[error("Invalid request: {0}")]
    InvalidRequest(String),
    #[error("Internal error: {0}")]
    Internal(String),
    #[error("Invalid argument: {0}")]
    InvalidArgument(String),
    #[error("Request timeout")]
    Timeout,
    #[error("Service unavailable: {0}")]
    ServiceUnavailable(String),
    #[error("Unauthorized")]
    Unauthorized,
    #[error("Invalid MD5 checksum")]
    BadDigest,
    #[error("Missing content length")]
    MissingContentLength,
    #[error("Content too large: {0}")]
    EntityTooLarge(String),
    #[error("Invalid upload ID: {0}")]
    InvalidUploadId(String),
    #[error("Invalid part number: {0}")]
    InvalidPartNumber(String),
    #[error("Invalid part: {0}")]
    InvalidPart(String),
}
impl S3Error {

    pub fn status_code(&self) -> u16 {
        match self {
            S3Error::InvalidBucketName(_) => 400,
            S3Error::AccessDenied(_) => 403,
            S3Error::BucketAlreadyExists => 409,
            S3Error::BucketNotFound(_) => 404,
            S3Error::ObjectNotFound(_) => 404,
            S3Error::InvalidObjectKey(_) => 400,
            S3Error::InvalidRequest(_) => 400,
            S3Error::Internal(_) => 500,
            S3Error::InvalidArgument(_) => 400,
            S3Error::Timeout => 408,
            S3Error::ServiceUnavailable(_) => 503,
            S3Error::Unauthorized => 401,
            S3Error::BadDigest => 400,
            S3Error::MissingContentLength => 411,
            S3Error::EntityTooLarge(_) => 413,
            S3Error::InvalidUploadId(_) => 404,
            S3Error::InvalidPartNumber(_) => 400,
            S3Error::InvalidPart(_) => 400,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            S3Error::InvalidBucketName(_) => "InvalidBucketName",
            S3Error::AccessDenied(_) => "AccessDenied",
            S3Error::BucketAlreadyExists => "BucketAlreadyExists",
            S3Error::BucketNotFound(_) => "NoSuchBucket",
            S3Error::ObjectNotFound(_) => "NoSuchKey",
            S3Error::InvalidObjectKey(_) => "InvalidObjectKey",
            S3Error::InvalidRequest(_) => "InvalidRequest",
            S3Error::Internal(_) => "InternalError",
            S3Error::InvalidArgument(_) => "InvalidArgument",
            S3Error::Timeout => "RequestTimeout",
            S3Error::ServiceUnavailable(_) => "ServiceUnavailable",
            S3Error::Unauthorized => "Unauthorized",
            S3Error::BadDigest => "BadDigest",
            S3Error::MissingContentLength => "MissingContentLength",
            S3Error::EntityTooLarge(_) => "EntityTooLarge",
            S3Error::InvalidUploadId(_) => "NoSuchUpload",
            S3Error::InvalidPartNumber(_) => "InvalidPartNumber",
            S3Error::InvalidPart(_) => "InvalidPart",
        }
    }

    pub fn message(&self) -> String {
        match self {
            S3Error::InvalidBucketName(msg) => msg.to_string(),
            S3Error::AccessDenied(msg) => msg.to_string(),
            S3Error::BucketAlreadyExists => {
                "The bucket you tried to create already exists".to_string()
            }
            S3Error::BucketNotFound(name) => {
                format!("The specified bucket does not exist: {}", name)
            }
            S3Error::ObjectNotFound(key) => format!("The specified key does not exist: {}", key),
            S3Error::InvalidObjectKey(key) => {
                format!("The specified object key is invalid: {}", key)
            }
            S3Error::InvalidRequest(msg) => msg.to_string(),
            S3Error::Internal(msg) => msg.to_string(),
            S3Error::InvalidArgument(msg) => msg.to_string(),
            S3Error::Timeout => "The request timed out".to_string(),
            S3Error::ServiceUnavailable(msg) => msg.to_string(),
            S3Error::Unauthorized => "The request requires authentication".to_string(),
            S3Error::BadDigest => {
                "The Content-MD5 you specified did not match what we received".to_string()
            }
            S3Error::MissingContentLength => {
                "You must provide the Content-Length HTTP header".to_string()
            }
            S3Error::EntityTooLarge(size) => format!(
                "Your proposed upload exceeds the maximum allowed object size: {}",
                size
            ),
            S3Error::InvalidUploadId(id) => {
                format!("The specified upload ID does not exist: {}", id)
            }
            S3Error::InvalidPartNumber(num) => {
                format!("The specified part number is invalid: {}", num)
            }
            S3Error::InvalidPart(msg) => format!("The specified part is invalid: {}", msg),
        }
    }
}

#[derive(Debug, serde::Serialize)]
pub struct S3ErrorResponse {
    #[serde(rename = "Code")]
    pub code: String,
    #[serde(rename = "Message")]
    pub message: String,
    #[serde(rename = "RequestId", skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    #[serde(rename = "HostId", skip_serializing_if = "Option::is_none")]
    pub host_id: Option<String>,
}
impl S3ErrorResponse {

    pub fn new(error: &S3Error, request_id: Option<String>) -> Self {
        Self {
            code: error.code().to_string(),
            message: error.message(),
            request_id,
            host_id: None,
        }
    }
}
