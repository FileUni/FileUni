#[cfg(test)]
mod s3_types_tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn test_storage_class_default() {
        let sc = StorageClass::Standard;
        match sc {
            StorageClass::Standard => {}
            StorageClass::StandardIa => {}
            StorageClass::Glacier => {}
            StorageClass::DeepArchive => {}
        }
    }

    #[test]
    fn test_object_metadata_default() {
        let meta = ObjectMetadata::default();
        assert_eq!(meta.key, String::new());
        assert_eq!(meta.content_length, 0);
        assert_eq!(meta.content_type, None);
        assert_eq!(meta.etag, String::new());
        assert_eq!(meta.storage_class, StorageClass::Standard);
        assert!(meta.user_metadata.is_empty());
    }

    #[test]
    fn test_object_metadata_has_correct_defaults() {
        let meta = ObjectMetadata::default();
        assert!(meta.key.is_empty());
        assert_eq!(meta.content_length, 0);
        assert_eq!(meta.content_type, None);
        assert!(meta.etag.is_empty());
        assert_eq!(meta.storage_class, StorageClass::Standard);
        assert!(meta.user_metadata.is_empty());
    }

    #[test]
    fn test_bucket_info_creation() {
        let bucket = BucketInfo {
            name: "test-bucket".to_string(),
            creation_date: match Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).single() {
                Some(v) => v,
                None => panic!("invalid fixed datetime for bucket creation"),
            },
        };

        assert_eq!(bucket.name, "test-bucket");
    }

    #[test]
    fn test_bucket_info_serialization() {
        let bucket = BucketInfo {
            name: "user-data".to_string(),
            creation_date: Utc::now(),
        };

        let json = match serde_json::to_string(&bucket) {
            Ok(v) => v,
            Err(e) => panic!("serialize BucketInfo failed: {e}"),
        };
        assert!(json.contains("user-data"));
    }

    #[test]
    fn test_location_constraint_default() {
        let loc = LocationConstraint::default();
        assert_eq!(loc.location, Some("us-east-1".to_string()));
    }

    #[test]
    fn test_object_key_parsing() {

        let keys = vec![
            "simple.txt",
            "path/to/file.txt",
            "multiple/dots.in.name.txt",
            "unicode/文件.txt",
            "with spaces/file.txt",
            "emoji/📁/file.txt",
        ];

        for key in keys {
            let meta = ObjectMetadata {
                key: key.to_string(),
                last_modified: Utc::now(),
                content_length: 100,
                content_type: None,
                etag: "test".to_string(),
                storage_class: StorageClass::Standard,
                user_metadata: HashMap::new(),
            };
            assert_eq!(meta.key, key);
        }
    }

    #[test]
    fn test_owner_serialization() {
        let owner = Owner {
            display_name: Some("test-user".to_string()),
            id: Some("user123".to_string()),
        };

        let json = match serde_json::to_string(&owner) {
            Ok(v) => v,
            Err(e) => panic!("serialize Owner failed: {e}"),
        };
        assert!(json.contains("test-user"));
        assert!(json.contains("user123"));
    }

    #[test]
    fn test_list_objects_result_construction() {
        let result = ListObjectsResult {
            is_truncated: false,
            next_continuation_token: None,
            prefix: None,
            delimiter: None,
            bucket: "test-bucket".to_string(),
            contents: vec![],
            common_prefixes: vec![],
        };
        assert!(!result.is_truncated);
        assert!(result.next_continuation_token.is_none());
        assert!(result.contents.is_empty());
        assert!(result.common_prefixes.is_empty());
        assert_eq!(result.bucket, "test-bucket");
    }

    #[test]
    fn test_object_info_serialization() {
        let info = ObjectInfo {
            key: "test/key.txt".to_string(),
            last_modified: Utc::now(),
            etag: "abc123".to_string(),
            size: 2048,
            storage_class: StorageClass::Glacier,
            owner: Some(Owner {
                display_name: Some("owner".to_string()),
                id: Some("id".to_string()),
            }),
        };

        let json = match serde_json::to_string(&info) {
            Ok(v) => v,
            Err(e) => panic!("serialize ObjectInfo failed: {e}"),
        };
        assert!(json.contains("glacier"));
    }

    #[test]
    fn test_common_prefix_serialization() {
        let prefix = CommonPrefix {
            prefix: "folder/".to_string(),
        };

        let json = match serde_json::to_string(&prefix) {
            Ok(v) => v,
            Err(e) => panic!("serialize CommonPrefix failed: {e}"),
        };
        assert!(json.contains("folder/"));
    }

    #[test]
    fn test_part_info_serialization() {
        let part = PartInfo {
            part_number: 1,
            etag: "part-etag".to_string(),
            last_modified: Utc::now(),
            size: 5242880,
        };

        let json = match serde_json::to_string(&part) {
            Ok(v) => v,
            Err(e) => panic!("serialize PartInfo failed: {e}"),
        };
        assert!(json.contains("part-etag"));
    }

    #[test]
    fn test_cors_rule_defaults() {
        let rule = CORSRule {
            allowed_origins: vec!["*".to_string()],
            allowed_methods: vec!["GET".to_string(), "PUT".to_string()],
            allowed_headers: vec!["*".to_string()],
            exposed_headers: vec![],
            max_age_seconds: Some(3600),
        };

        assert_eq!(rule.allowed_origins.len(), 1);
        assert_eq!(rule.max_age_seconds, Some(3600));
    }
}

use chrono::{DateTime, Utc};
use std::collections::HashMap;

#[derive(Debug, serde::Serialize, serde::Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum StorageClass {
    Standard,
    StandardIa,
    Glacier,
    DeepArchive,
}

#[derive(Debug, Clone)]
pub struct ObjectMetadata {

    pub key: String,

    pub last_modified: DateTime<Utc>,

    pub content_length: u64,

    pub content_type: Option<String>,

    pub etag: String,

    pub storage_class: StorageClass,

    pub user_metadata: HashMap<String, String>,
}
impl Default for ObjectMetadata {
    fn default() -> Self {
        Self {
            key: String::new(),
            last_modified: Utc::now(),
            content_length: 0,
            content_type: None,
            etag: String::new(),
            storage_class: StorageClass::Standard,
            user_metadata: HashMap::new(),
        }
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListObjectsResult {

    pub is_truncated: bool,

    pub next_continuation_token: Option<String>,

    pub prefix: Option<String>,

    pub delimiter: Option<String>,

    pub bucket: String,

    pub contents: Vec<ObjectInfo>,

    pub common_prefixes: Vec<CommonPrefix>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListObjectsV2Result {

    pub is_truncated: bool,

    pub next_continuation_token: Option<String>,

    pub prefix: Option<String>,

    pub delimiter: Option<String>,

    pub bucket: String,

    pub contents: Vec<ObjectInfo>,

    pub common_prefixes: Vec<CommonPrefix>,

    pub key_count: usize,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectInfo {

    pub key: String,

    pub last_modified: DateTime<Utc>,

    pub etag: String,

    pub size: u64,

    pub storage_class: StorageClass,

    pub owner: Option<Owner>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommonPrefix {

    pub prefix: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Owner {

    pub display_name: Option<String>,

    pub id: Option<String>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BucketInfo {

    pub name: String,

    pub creation_date: DateTime<Utc>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationConstraint {

    #[serde(rename = "LocationConstraint", skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}
impl Default for LocationConstraint {
    fn default() -> Self {
        Self {
            location: Some("us-east-1".to_string()),
        }
    }
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBucketConfiguration {

    #[serde(rename = "LocationConstraint", skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationConfiguration {

    pub topic_configurations: Vec<TopicConfiguration>,

    pub queue_configurations: Vec<QueueConfiguration>,

    pub lambda_configurations: Vec<LambdaConfiguration>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicConfiguration {

    pub id: Option<String>,

    pub events: Vec<String>,

    pub topic_arn: String,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueConfiguration {

    pub id: Option<String>,

    pub events: Vec<String>,

    pub queue_arn: String,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LambdaConfiguration {

    pub id: Option<String>,

    pub events: Vec<String>,

    pub lambda_function_arn: String,
}

#[derive(Debug, serde::Serialize, serde:: Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersioningConfiguration {

    pub status: Option<String>,

    pub mfa_delete: Option<String>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CORSConfiguration {

    pub cors_rules: Vec<CORSRule>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CORSRule {

    pub allowed_origins: Vec<String>,

    pub allowed_methods: Vec<String>,

    pub allowed_headers: Vec<String>,

    pub exposed_headers: Vec<String>,

    pub max_age_seconds: Option<i32>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LifecycleConfiguration {

    pub rules: Vec<Rule>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {

    pub id: Option<String>,

    pub status: String,

    pub filter: Option<Filter>,

    pub transitions: Vec<Transition>,

    pub expiration: Option<Expiration>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filter {

    pub prefix: Option<String>,

    pub tags: HashMap<String, String>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transition {

    pub days: Option<i32>,

    pub date: Option<DateTime<Utc>>,

    pub storage_class: StorageClass,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Expiration {

    pub days: Option<i32>,

    pub date: Option<DateTime<Utc>>,
}

pub type UploadId = String;

pub type PartNumber = i32;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartInfo {

    pub part_number: PartNumber,

    pub etag: String,

    pub last_modified: DateTime<Utc>,

    pub size: u64,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMultipartUploadResult {

    pub bucket: String,

    pub key: String,

    pub upload_id: UploadId,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompleteMultipartUploadRequest {

    pub parts: Vec<PartETag>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartETag {

    pub part_number: PartNumber,

    pub etag: String,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompleteMultipartUploadResult {

    pub bucket: String,

    pub key: String,

    pub location: Option<String>,

    pub etag: String,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadPartResult {

    pub etag: String,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListPartsResult {

    pub bucket: String,

    pub key: String,

    pub upload_id: UploadId,

    pub part_number_marker: Option<PartNumber>,

    pub next_part_number_marker: Option<PartNumber>,

    pub max_parts: Option<usize>,

    pub is_truncated: bool,

    pub parts: Vec<PartInfo>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListMultipartUploadsResult {

    pub bucket: String,

    pub encoding_type: Option<String>,

    pub key_marker: Option<String>,

    pub next_key_marker: Option<String>,

    pub upload_id_marker: Option<UploadId>,

    pub next_upload_id_marker: Option<UploadId>,

    pub max_uploads: Option<usize>,

    pub is_truncated: bool,

    pub uploads: Vec<MultipartUpload>,

    pub common_prefixes: Vec<CommonPrefix>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MultipartUpload {

    pub key: String,

    pub upload_id: UploadId,

    pub initiator: Initiator,

    pub storage_class: StorageClass,

    pub created: DateTime<Utc>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Initiator {

    pub id: String,

    pub display_name: String,
}

pub type VersionId = String;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectVersion {

    pub key: String,

    pub version_id: VersionId,

    pub is_latest: bool,

    pub last_modified: DateTime<Utc>,

    pub etag: String,

    pub size: u64,

    pub storage_class: StorageClass,

    pub owner: Option<Owner>,

    pub is_delete_marker: bool,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListObjectVersionsResult {

    pub bucket: String,

    pub encoding_type: Option<String>,

    pub prefix: Option<String>,

    pub key_marker: Option<String>,

    pub version_id_marker: Option<String>,

    pub max_keys: Option<usize>,

    pub is_truncated: bool,

    pub next_key_marker: Option<String>,

    pub next_version_id_marker: Option<String>,

    pub versions: Vec<ObjectVersion>,

    pub common_prefixes: Vec<CommonPrefix>,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CORSResponse {

    pub access_control_allow_origin: String,

    pub access_control_allow_methods: String,

    pub access_control_allow_headers: String,

    pub access_control_expose_headers: String,

    pub access_control_max_age: Option<i32>,
}
