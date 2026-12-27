pub mod captcha_service;
pub mod config;
pub mod error;
pub mod risk_policy;
pub mod verification_code_service;
pub use captcha_service::CaptchaService;
pub use config::{get_captcha_code_config_manager, init_captcha_code_config};
pub use error::CaptchaError;
pub use risk_policy::{
    CaptchaPolicyDecision, CaptchaPolicyInput, RiskTargetType, evaluate_captcha_policy,
    normalize_identifier, risk_to_difficulty,
};
pub use verification_code_service::{
    SendCaptchaCodeResult, TargetType, VerificationCodeService, VerifyCaptchaCodeResult,
};
pub async fn get_captcha_code_config()
-> Option<std::sync::Arc<tokio::sync::RwLock<std::sync::Arc<config::CaptchaCodeAppConfig>>>> {
    config::get_captcha_code_config_manager().map(|m| m.get_config_arc())
}
