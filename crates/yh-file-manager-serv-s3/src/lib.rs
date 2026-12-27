#![allow(unused_imports)]
#![allow(unused_variables)]
pub mod auth;
pub mod config;
pub mod error;
pub mod init;
pub mod launcher;
pub mod types;
pub mod vfs_s3;
pub use config::{S3ConfigManager, get_s3_config_manager};
pub use error::S3Error;
pub use init::init_s3_config;
pub use launcher::{launch, launch_s3_service};

pub const VIRTUAL_BUCKET_NAME: &str = "user-data";
