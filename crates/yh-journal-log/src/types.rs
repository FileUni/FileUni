use std::sync::Arc;


#[derive(Debug, PartialEq, Eq)]
pub enum JournalType {

    File,

    User,

    System,

    Security,

    Financial,

    Custom(Arc<str>),
}
impl JournalType {
    pub fn as_str(&self) -> &str {
        match self {
            JournalType::File => "FILE",
            JournalType::User => "USER",
            JournalType::System => "SYSTEM",
            JournalType::Security => "SECURITY",
            JournalType::Financial => "FINANCIAL",
            JournalType::Custom(s) => s,
        }
    }


    pub fn from_action_str(action: &str) -> Self {
        if let Some((prefix, _)) = action.split_once(':') {
            match prefix {
                "FILE" => JournalType::File,
                "USER" => JournalType::User,
                "SYSTEM" => JournalType::System,
                "SECURITY" => JournalType::Security,
                "FINANCIAL" => JournalType::Financial,
                _ => JournalType::Custom(prefix.into()),
            }
        } else {

            JournalType::File
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_journal_type_as_str() {
        assert_eq!(JournalType::File.as_str(), "FILE");
        assert_eq!(JournalType::User.as_str(), "USER");
        assert_eq!(JournalType::System.as_str(), "SYSTEM");
        assert_eq!(JournalType::Security.as_str(), "SECURITY");
        assert_eq!(JournalType::Financial.as_str(), "FINANCIAL");
        assert_eq!(
            JournalType::Custom("CUSTOM_TYPE".into()).as_str(),
            "CUSTOM_TYPE"
        );
    }

    #[test]
    fn test_journal_type_from_action_str_with_prefix() {
        assert_eq!(
            JournalType::from_action_str("FILE:UPLOAD"),
            JournalType::File
        );
        assert_eq!(
            JournalType::from_action_str("USER:LOGIN"),
            JournalType::User
        );
        assert_eq!(
            JournalType::from_action_str("SYSTEM:STARTUP"),
            JournalType::System
        );
        assert_eq!(
            JournalType::from_action_str("SECURITY:ACCESS_DENIED"),
            JournalType::Security
        );
        assert_eq!(
            JournalType::from_action_str("FINANCIAL:PAYMENT"),
            JournalType::Financial
        );
    }

    #[test]
    fn test_journal_type_from_action_str_without_prefix() {

        assert_eq!(JournalType::from_action_str("UPLOAD"), JournalType::File);
        assert_eq!(JournalType::from_action_str("DELETE"), JournalType::File);
    }

    #[test]
    fn test_journal_type_from_action_str_custom() {
        let custom = JournalType::from_action_str("WEBHOOK:CALL");
        assert!(matches!(custom, JournalType::Custom(ref s) if s.as_ref() == "WEBHOOK"));
    }

    #[test]
    fn test_journal_type_equality() {
        assert_eq!(JournalType::File, JournalType::File);
        assert_eq!(JournalType::User, JournalType::User);
        assert_ne!(JournalType::File, JournalType::User);
    }

    #[test]
    fn test_journal_type_debug() {
        let file_type = JournalType::File;
        let debug_str = format!("{:?}", file_type);
        assert!(debug_str.contains("File"));
    }

    #[test]
    fn test_journal_type_custom_equality() {
        let c1 = JournalType::Custom("TYPE_A".into());
        let c2 = JournalType::Custom("TYPE_A".into());
        let c3 = JournalType::Custom("TYPE_B".into());

        assert_eq!(c1, c2);
        assert_ne!(c1, c3);
    }
}
