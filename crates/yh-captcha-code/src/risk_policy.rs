use crate::captcha_service::CaptchaDifficulty;
use crate::verification_code_service::{TargetType, VerificationCodeService};
use yh_safeaccess_guard::{AuthRecommendation, RiskLevel, SafeAccessGuardService, SubjectType};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiskTargetType {
    Identifier,
    Email,
    Phone,
}
impl RiskTargetType {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_lowercase().as_str() {
            "identifier" => Some(Self::Identifier),
            "email" => Some(Self::Email),
            "phone" => Some(Self::Phone),
            _ => None,
        }
    }

    pub fn normalize(self, raw_value: &str) -> String {
        match self {
            Self::Identifier => normalize_identifier(raw_value),
            Self::Email => VerificationCodeService::normalize_target(raw_value, &TargetType::Email),
            Self::Phone => VerificationCodeService::normalize_target(raw_value, &TargetType::Phone),
        }
    }
}
#[derive(Debug, Clone)]
pub struct CaptchaPolicyDecision {
    pub require_captcha: bool,
    pub deny_request: bool,
    pub risk_level: RiskLevel,
    pub difficulty: CaptchaDifficulty,
}
#[derive(Debug, Clone, Copy)]
pub struct CaptchaPolicyInput<'a> {
    pub sentinel: &'a SafeAccessGuardService,
    pub client_ip: &'a str,
    pub client_id: Option<&'a str>,
    pub action: &'a str,
    pub identifier: Option<&'a str>,
    pub user_id: Option<&'a str>,
    pub risk_target: Option<&'a str>,
    pub risk_target_type: Option<RiskTargetType>,
}
fn risk_rank(risk: &RiskLevel) -> u8 {
    match risk {
        RiskLevel::Low => 0,
        RiskLevel::Medium => 1,
        RiskLevel::High => 2,
        RiskLevel::Critical => 3,
    }
}
fn merge_risk(current: &mut RiskLevel, candidate: RiskLevel) {
    if risk_rank(&candidate) > risk_rank(current) {
        *current = candidate;
    }
}
pub fn risk_to_difficulty(risk: &RiskLevel) -> CaptchaDifficulty {
    match risk {
        RiskLevel::Low => CaptchaDifficulty::Easy,
        RiskLevel::Medium => CaptchaDifficulty::Medium,
        RiskLevel::High | RiskLevel::Critical => CaptchaDifficulty::Hard,
    }
}

pub fn normalize_identifier(identifier: &str) -> String {
    let trimmed = identifier.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.contains('@') {
        return trimmed.to_lowercase();
    }
    if let Ok(uid) = uuid::Uuid::parse_str(trimmed) {
        return uid.to_string();
    }
    let is_phone_char = |c: char| c.is_ascii_digit() || c == '+';
    if trimmed.chars().all(is_phone_char) && trimmed.len() > 5 {
        return VerificationCodeService::normalize_target(trimmed, &TargetType::Phone);
    }
    trimmed.to_string()
}

pub async fn evaluate_captcha_policy(input: CaptchaPolicyInput<'_>) -> CaptchaPolicyDecision {
    let CaptchaPolicyInput {
        sentinel,
        client_ip,
        client_id,
        action,
        identifier,
        user_id,
        risk_target,
        risk_target_type,
    } = input;
    let normalized_identifier = identifier.map(normalize_identifier);
    let sentinel_identity = normalized_identifier.as_deref().unwrap_or("anonymous");
    let assessment = sentinel
        .pre_auth_check(client_ip, sentinel_identity, action)
        .await;
    let mut risk_level = assessment.risk_level;
    let mut require_captcha = matches!(
        assessment.recommendation,
        AuthRecommendation::ChallengeCaptcha
    );
    let deny_request = matches!(
        assessment.recommendation,
        AuthRecommendation::DenyBruteForce | AuthRecommendation::DenyIpBlocked
    );
    merge_risk(
        &mut risk_level,
        sentinel.check_access_risk(SubjectType::Ip, client_ip).await,
    );
    if let Some(cid) = client_id {
        merge_risk(
            &mut risk_level,
            sentinel.check_access_risk(SubjectType::Cid, cid).await,
        );
    }
    if let Some(uid) = user_id {
        merge_risk(
            &mut risk_level,
            sentinel.check_access_risk(SubjectType::Uid, uid).await,
        );
    }
    if let Some(identifier_value) = normalized_identifier.as_deref()
        && let Ok(identifier_uuid) = uuid::Uuid::parse_str(identifier_value)
    {
        let identifier_uid = identifier_uuid.to_string();
        merge_risk(
            &mut risk_level,
            sentinel
                .check_access_risk(SubjectType::Uid, &identifier_uid)
                .await,
        );
    }
    if let Some(raw_target) = risk_target {
        let normalized_target = if let Some(target_type) = risk_target_type {
            target_type.normalize(raw_target)
        } else {
            normalize_identifier(raw_target)
        };
        if !normalized_target.is_empty() {
            merge_risk(
                &mut risk_level,
                sentinel
                    .check_access_risk(SubjectType::Target, &normalized_target)
                    .await,
            );
        }
    }
    if matches!(risk_level, RiskLevel::High | RiskLevel::Critical) {
        require_captcha = true;
    }
    let difficulty = risk_to_difficulty(&risk_level);
    CaptchaPolicyDecision {
        require_captcha,
        deny_request,
        risk_level,
        difficulty,
    }
}
