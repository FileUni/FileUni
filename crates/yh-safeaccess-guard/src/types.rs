use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema, PartialEq)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, utoipa::ToSchema, PartialEq)]
pub enum SubjectType {
    Ip,
    Uid,
    Cid,
    Target,
}
impl std::fmt::Display for SubjectType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SubjectType::Ip => write!(f, "ip"),
            SubjectType::Uid => write!(f, "user_id"),
            SubjectType::Cid => write!(f, "client_id"),
            SubjectType::Target => write!(f, "target"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, utoipa::ToSchema, PartialEq)]
pub enum GuardListType {
    Blacklist,
    HighRisk,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema, PartialEq)]
pub enum AuthRecommendation {
    Allow,
    ChallengeCaptcha,
    DenyBruteForce,
    DenyIpBlocked,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RiskAssessment {
    pub risk_level: RiskLevel,
    pub recommendation: AuthRecommendation,
    pub retry_after_secs: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_subject_type_display() {
        assert_eq!(format!("{}", SubjectType::Ip), "ip");
        assert_eq!(format!("{}", SubjectType::Uid), "user_id");
        assert_eq!(format!("{}", SubjectType::Cid), "client_id");
        assert_eq!(format!("{}", SubjectType::Target), "target");
    }

    #[test]
    fn test_risk_level_serde() -> Result<(), Box<dyn std::error::Error>> {
        let levels = vec![
            RiskLevel::Low,
            RiskLevel::Medium,
            RiskLevel::High,
            RiskLevel::Critical,
        ];
        for level in levels {
            let json = serde_json::to_string(&level)?;
            let decoded: RiskLevel = serde_json::from_str(&json)?;
            assert_eq!(level, decoded);
        }
        Ok(())
    }

    #[test]
    fn test_subject_type_serde() -> Result<(), Box<dyn std::error::Error>> {
        let types = vec![
            SubjectType::Ip,
            SubjectType::Uid,
            SubjectType::Cid,
            SubjectType::Target,
        ];
        for st in types {
            let json = serde_json::to_string(&st)?;
            let decoded: SubjectType = serde_json::from_str(&json)?;
            assert_eq!(st, decoded);
        }
        Ok(())
    }

    #[test]
    fn test_guard_list_type_serde() -> Result<(), Box<dyn std::error::Error>> {
        let list_types = vec![GuardListType::Blacklist, GuardListType::HighRisk];
        for lt in list_types {
            let json = serde_json::to_string(&lt)?;
            let decoded: GuardListType = serde_json::from_str(&json)?;
            assert_eq!(lt, decoded);
        }
        Ok(())
    }

    #[test]
    fn test_auth_recommendation_serde() -> Result<(), Box<dyn std::error::Error>> {
        let recs = vec![
            AuthRecommendation::Allow,
            AuthRecommendation::ChallengeCaptcha,
            AuthRecommendation::DenyBruteForce,
            AuthRecommendation::DenyIpBlocked,
        ];
        for rec in recs {
            let json = serde_json::to_string(&rec)?;
            let decoded: AuthRecommendation = serde_json::from_str(&json)?;
            assert_eq!(rec, decoded);
        }
        Ok(())
    }

    #[test]
    fn test_risk_assessment_serialization() -> Result<(), Box<dyn std::error::Error>> {
        let assessment = RiskAssessment {
            risk_level: RiskLevel::High,
            recommendation: AuthRecommendation::ChallengeCaptcha,
            retry_after_secs: 60,
        };
        let json = serde_json::to_string(&assessment)?;
        assert!(json.contains("High"));
        assert!(json.contains("ChallengeCaptcha"));
        assert!(json.contains("60"));

        let decoded: RiskAssessment = serde_json::from_str(&json)?;
        assert_eq!(decoded.risk_level, RiskLevel::High);
        assert_eq!(decoded.recommendation, AuthRecommendation::ChallengeCaptcha);
        assert_eq!(decoded.retry_after_secs, 60);
        Ok(())
    }

    #[test]
    fn test_risk_level_ordering() {

        assert_ne!(RiskLevel::Low, RiskLevel::Medium);
        assert_ne!(RiskLevel::Medium, RiskLevel::High);
        assert_ne!(RiskLevel::High, RiskLevel::Critical);
    }
}
