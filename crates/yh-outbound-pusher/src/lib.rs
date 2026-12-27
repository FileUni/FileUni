pub mod config;
mod delivery;

use async_trait::async_trait;
use std::sync::Arc;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub enum MsgTarget {
    Email(String),
    Phone(String),
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct VerificationMessage {
    pub target: MsgTarget,
    pub code: Arc<str>,
    pub scene: Arc<str>,
    pub user_id: Option<Arc<str>>,
    pub client_ip: Option<Arc<str>>,
    pub client_id: Option<Arc<str>>,
    pub expires_in_secs: u64,
}

#[async_trait]
pub trait SystemMsgProvider: Send + Sync {
    async fn send_verification_code(&self, message: &VerificationMessage) -> Result<(), String>;
}

pub struct ConsoleMsgProvider;

#[async_trait]
impl SystemMsgProvider for ConsoleMsgProvider {
    async fn send_verification_code(&self, message: &VerificationMessage) -> Result<(), String> {
        let target = mask_target(&message.target);
        yh_console_log::yhlog(
            "info",
            &format!(
                "[SYSTEM-MSG] scene={} target={} code={} expires_in_secs={}",
                message.scene, target, message.code, message.expires_in_secs
            ),
        );
        Ok(())
    }
}

pub struct DefaultMsgProvider;

#[async_trait]
impl SystemMsgProvider for DefaultMsgProvider {
    async fn send_verification_code(&self, message: &VerificationMessage) -> Result<(), String> {
        let Some(config_arc) = config::get_outbound_pusher_config() else {
            return ConsoleMsgProvider.send_verification_code(message).await;
        };
        let read = config_arc.read().await;
        let cfg = &read.outbound_pusher;
        match &message.target {
            MsgTarget::Email(_) => {
                if !cfg.email.is_enabled() {
                    return Err("Outbound email delivery is disabled".to_string());
                }
                delivery::deliver_email(&cfg.email, message).await
            }
            MsgTarget::Phone(_) => {
                if !cfg.sms_webhook.is_enabled() {
                    return Err("Outbound SMS webhook delivery is disabled".to_string());
                }
                delivery::deliver_sms_webhook(&cfg.sms_webhook, message).await
            }
        }
    }
}

fn mask_target(target: &MsgTarget) -> String {
    match target {
        MsgTarget::Email(email) => {
            if let Some((name, domain)) = email.split_once('@') {
                if name.len() <= 2 {
                    format!("{}***@{}", &name[..1], domain)
                } else {
                    format!("{}***{}@{}", &name[..1], &name[name.len() - 1..], domain)
                }
            } else {
                "***".to_string()
            }
        }
        MsgTarget::Phone(phone) => {
            if phone.len() > 6 {
                format!("{}****{}", &phone[..3], &phone[phone.len() - 3..])
            } else {
                "***".to_string()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_msg_target_serde_roundtrip() {
        let target = MsgTarget::Email("user@example.com".to_string());
        let encoded = serde_json::to_string(&target).expect("serialize email target");
        let decoded: MsgTarget = serde_json::from_str(&encoded).expect("deserialize email target");
        assert_eq!(decoded, target);
    }

    #[test]
    fn test_phone_target_serde_roundtrip() {
        let target = MsgTarget::Phone("+8613800000000".to_string());
        let encoded = serde_json::to_string(&target).expect("serialize phone target");
        let decoded: MsgTarget = serde_json::from_str(&encoded).expect("deserialize phone target");
        assert_eq!(decoded, target);
    }

    #[tokio::test]
    async fn test_console_msg_provider() {
        let provider = ConsoleMsgProvider;
        let message = VerificationMessage {
            target: MsgTarget::Email("test@example.com".to_string()),
            code: Arc::from("123456"),
            scene: Arc::from("register_email"),
            user_id: None,
            client_ip: Some(Arc::from("127.0.0.1")),
            client_id: Some(Arc::from("web")),
            expires_in_secs: 300,
        };
        let result = provider.send_verification_code(&message).await;
        assert!(result.is_ok());
    }
}
