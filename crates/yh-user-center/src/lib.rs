#![allow(unused_imports)]
#![allow(unused_variables)]
pub mod admin_account_utils;
pub mod check_user_by_password;
pub mod handlers;
pub mod matrix_bridge;
pub mod models;
pub mod nextcloud;
pub mod openapi;
pub mod password_policy;
pub mod registration;
pub mod router;
pub mod services;
pub mod utils;

pub mod config;
pub mod consts;

pub mod builder;
pub use admin_account_utils::{
    DEFAULT_ADMIN_PASSWORD, DEFAULT_ADMIN_USERNAME, EnsureFirstAdminAction,
    EnsureFirstAdminOutcome, ResetAdminByUsernameAction, ResetAdminByUsernameOutcome,
    ResetAdminTargetInspection, ResetAdminTargetKind, create_admin_account,
    ensure_first_admin_account, generate_random_password, get_admin_account,
    inspect_admin_reset_target, reset_admin_password, upsert_admin_account_by_username,
};
pub use check_user_by_password::CheckUserByPasswordService;
pub use yh_captcha_code::{
    SendCaptchaCodeResult, TargetType, VerificationCodeService, VerifyCaptchaCodeResult,
};

pub use openapi::UserApiDoc;
