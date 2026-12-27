use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistrationMethod {
    Username,
    Email,
    Phone,
}

impl RegistrationMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Username => "username",
            Self::Email => "email",
            Self::Phone => "phone",
        }
    }

    pub fn parse_str(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "username" => Some(Self::Username),
            "email" => Some(Self::Email),
            "phone" => Some(Self::Phone),
            _ => None,
        }
    }

    pub fn from_register_request(
        method: Option<&str>,
        username: Option<&str>,
        email: Option<&str>,
        phone: Option<&str>,
    ) -> Result<Self, String> {
        if let Some(raw_method) = method {
            return Self::parse_str(raw_method)
                .ok_or_else(|| format!("Unsupported registration method: {}", raw_method));
        }
        if username.is_some() {
            return Ok(Self::Username);
        }
        if email.is_some() {
            return Ok(Self::Email);
        }
        if phone.is_some() {
            return Ok(Self::Phone);
        }
        Err("Registration method is required".to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema, Default)]
pub struct RegistrationMethodCapabilities {
    pub username: bool,
    pub email: bool,
    pub phone: bool,
    pub email_configured: bool,
    pub phone_configured: bool,
}

impl RegistrationMethodCapabilities {
    pub fn any_enabled(&self) -> bool {
        self.username || self.email || self.phone
    }

    pub fn is_enabled(&self, method: RegistrationMethod) -> bool {
        match method {
            RegistrationMethod::Username => self.username,
            RegistrationMethod::Email => self.email,
            RegistrationMethod::Phone => self.phone,
        }
    }
}

async fn email_registration_configured() -> bool {
    let Some(config_arc) = yh_outbound_pusher::config::get_outbound_pusher_config() else {
        return false;
    };
    let guard = config_arc.read().await;
    matches!(guard.outbound_pusher.email.enabled, Some(true))
}

async fn phone_registration_configured() -> bool {
    let Some(config_arc) = yh_outbound_pusher::config::get_outbound_pusher_config() else {
        return false;
    };
    let guard = config_arc.read().await;
    matches!(guard.outbound_pusher.sms_webhook.enabled, Some(true))
}

pub async fn get_registration_method_capabilities() -> RegistrationMethodCapabilities {
    let Some(config_arc) = crate::config::get_user_center_config() else {
        return RegistrationMethodCapabilities::default();
    };
    let (registration_allowed, username_enabled, email_enabled, phone_enabled) = {
        let guard = config_arc.read().await;
        let user_center = &guard.user_center;
        (
            user_center.is_enable_registration(),
            user_center.is_enable_username_registration(),
            user_center.is_enable_email_registration(),
            user_center.is_enable_phone_registration(),
        )
    };
    let email_configured = email_registration_configured().await;
    let phone_configured = phone_registration_configured().await;

    RegistrationMethodCapabilities {
        username: registration_allowed && username_enabled,
        email: registration_allowed && email_enabled && email_configured,
        phone: registration_allowed && phone_enabled && phone_configured,
        email_configured,
        phone_configured,
    }
}

pub async fn registration_enabled() -> bool {
    get_registration_method_capabilities().await.any_enabled()
}

pub fn method_unavailable_message(
    method: RegistrationMethod,
    capabilities: &RegistrationMethodCapabilities,
) -> String {
    if !capabilities.any_enabled() {
        return "User registration is disabled".to_string();
    }
    match method {
        RegistrationMethod::Username => {
            "Username registration is disabled by configuration".to_string()
        }
        RegistrationMethod::Email => {
            if !capabilities.email_configured {
                "Email registration is unavailable because SMTP is not configured".to_string()
            } else {
                "Email registration is disabled by configuration".to_string()
            }
        }
        RegistrationMethod::Phone => {
            if !capabilities.phone_configured {
                "Phone registration is unavailable because SMS webhook is not configured"
                    .to_string()
            } else {
                "Phone registration is disabled by configuration".to_string()
            }
        }
    }
}
