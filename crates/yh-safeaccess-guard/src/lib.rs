pub mod config;
pub mod service;
pub mod types;
pub use config::{
    SafeAccessGuardAppConfig, SafeAccessGuardConfig, get_safeaccess_guard_config,
    get_safeaccess_guard_config_manager, init_safeaccess_guard_config,
};
use once_cell::sync::OnceCell;
pub use service::SafeAccessGuardService;
use std::sync::Arc;
pub use types::{AuthRecommendation, GuardListType, RiskAssessment, RiskLevel, SubjectType};
static GLOBAL_SAFEACCESS_GUARD_SERVICE: OnceCell<Arc<SafeAccessGuardService>> = OnceCell::new();

pub fn set_global_service(service: Arc<SafeAccessGuardService>) {
    let _ = GLOBAL_SAFEACCESS_GUARD_SERVICE.set(service);
}

pub fn get_global_service() -> Option<Arc<SafeAccessGuardService>> {
    GLOBAL_SAFEACCESS_GUARD_SERVICE.get().cloned()
}
