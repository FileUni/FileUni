use ammonia::clean;
use chrono::Datelike;

const USER_ID_BASE_YEAR: i32 = 2025;
const USER_ID_DATE_PREFIX: i64 = 50_000;
const USER_ID_MIN_SEQ_WIDTH: usize = 3;
const USER_ID_MAX_LENGTH: usize = 15;
const USER_ID_DATE_CODE_WIDTH: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserIdDateParts {
    pub yy: i32,
    pub ddd: u32,
    pub day_key: String,
}

fn get_user_id_date_parts(date: chrono::NaiveDate) -> Result<UserIdDateParts, String> {
    let yy = date.year() - USER_ID_BASE_YEAR;
    if !(0..=99).contains(&yy) {
        return Err(format!(
            "User ID date year out of supported range: {}",
            date.year()
        ));
    }

    Ok(UserIdDateParts {
        yy,
        ddd: date.ordinal(),
        day_key: format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day()),
    })
}


pub fn sanitize_html(input: &str) -> String {
    clean(input)
}

pub fn parse_user_id(value: &str) -> Result<i64, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("User ID cannot be empty".to_string());
    }
    let parsed = trimmed
        .parse::<i64>()
        .map_err(|_| format!("Invalid user ID format: {}", trimmed))?;
    if parsed <= 0 {
        return Err(format!("Invalid user ID value: {}", trimmed));
    }
    Ok(parsed)
}

pub fn build_user_day_key(date: chrono::NaiveDate) -> Result<String, String> {
    Ok(get_user_id_date_parts(date)?.day_key)
}

pub fn build_user_id_from_date_and_seq(date: chrono::NaiveDate, seq: i64) -> Result<i64, String> {
    if seq < 1 {
        return Err(format!("User sequence must be a positive integer: {}", seq));
    }

    let parts = get_user_id_date_parts(date)?;
    let date_code = USER_ID_DATE_PREFIX + i64::from(parts.ddd) * 100 + i64::from(parts.yy);
    let plain_seq = seq.to_string();
    let seq_width = std::cmp::max(USER_ID_MIN_SEQ_WIDTH, plain_seq.len());
    let max_seq_width = USER_ID_MAX_LENGTH - USER_ID_DATE_CODE_WIDTH;
    if seq_width > max_seq_width {
        return Err(format!(
            "User sequence width exceeds {} digits: {}",
            max_seq_width, seq
        ));
    }

    let modulus = 10_i64.pow(seq_width as u32);
    let plain = format!("{:0width$}", seq, width = seq_width);
    let reversed = plain.chars().rev().collect::<String>();
    let key_shift = ((i64::from(parts.ddd) + i64::from(parts.yy)) % 10) as u8;
    let mut encoded_seq = String::with_capacity(reversed.len());
    for ch in reversed.bytes() {
        let digit = ch.saturating_sub(b'0');
        let encoded = (digit + key_shift) % 10;
        encoded_seq.push(char::from(b'0' + encoded));
    }
    let encoded_seq = encoded_seq
        .parse::<i64>()
        .map_err(|e| format!("Failed to encode user sequence: {}", e))?;
    let user_id = date_code
        .checked_mul(modulus)
        .and_then(|v| v.checked_add(encoded_seq))
        .ok_or_else(|| "User ID overflow".to_string())?;
    Ok(user_id)
}

pub fn encode_user_id(date: chrono::NaiveDate, seq: i64) -> Result<i64, String> {
    build_user_id_from_date_and_seq(date, seq)
}

pub fn parse_user_id_date_code(date_code: i64) -> Result<UserIdDateParts, String> {
    let raw = date_code - USER_ID_DATE_PREFIX;
    if raw < 0 {
        return Err(format!("Invalid user ID date code: {}", date_code));
    }

    let yy = (raw % 100) as i32;
    let ddd = (raw / 100) as u32;
    let year = USER_ID_BASE_YEAR + yy;
    let date = chrono::NaiveDate::from_yo_opt(year, ddd)
        .ok_or_else(|| format!("Invalid user ID date code: {}", date_code))?;

    Ok(UserIdDateParts {
        yy,
        ddd,
        day_key: format!("{:04}-{:02}-{:02}", year, date.month(), date.day()),
    })
}

pub fn extract_user_id_date_code(user_id: i64) -> Result<i64, String> {
    let user_id_str = user_id.to_string();
    if user_id_str.len() < USER_ID_DATE_CODE_WIDTH + USER_ID_MIN_SEQ_WIDTH {
        return Err(format!("Invalid user ID length: {}", user_id));
    }

    user_id_str[..USER_ID_DATE_CODE_WIDTH]
        .parse::<i64>()
        .map_err(|e| format!("Invalid user ID date code: {}", e))
}

pub fn decode_user_id_to_seq(user_id: i64) -> Result<i64, String> {
    let user_id_str = user_id.to_string();
    if user_id_str.len() < USER_ID_DATE_CODE_WIDTH + USER_ID_MIN_SEQ_WIDTH {
        return Err(format!("Invalid user ID length: {}", user_id));
    }

    let date_code = extract_user_id_date_code(user_id)?;
    let seq_code = &user_id_str[USER_ID_DATE_CODE_WIDTH..];
    let parts = parse_user_id_date_code(date_code)?;
    let key_shift = ((i64::from(parts.ddd) + i64::from(parts.yy)) % 10) as i32;

    let mut reversed_plain = String::with_capacity(seq_code.len());
    for ch in seq_code.chars() {
        let digit = ch
            .to_digit(10)
            .ok_or_else(|| format!("Invalid user ID digit: {}", ch))? as i32;
        let decoded = (digit - key_shift + 10) % 10;
        reversed_plain.push(char::from(b'0' + decoded as u8));
    }

    reversed_plain
        .chars()
        .rev()
        .collect::<String>()
        .parse::<i64>()
        .map_err(|e| format!("Invalid decoded user sequence: {}", e))
}

pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}


pub fn normalize_phone(phone: &str) -> String {
    let trimmed = phone.trim();
    if let Ok(parsed) = phonenumber::parse(None, trimmed) {
        parsed.format().mode(phonenumber::Mode::E164).to_string()
    } else {

        trimmed
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '+')
            .collect()
    }
}

pub fn normalize_phone_strict(phone: &str) -> Result<String, String> {
    let trimmed = phone.trim();
    if trimmed.is_empty() {
        return Err("Phone number cannot be empty".to_string());
    }
    phonenumber::parse(None, trimmed)
        .map(|parsed| parsed.format().mode(phonenumber::Mode::E164).to_string())
        .map_err(|_| format!("Invalid phone number format: {}", trimmed))
}


pub fn normalize_phone_list_strict(phones: &[String]) -> Result<Vec<String>, String> {
    if phones.len() > 10 {
        return Err("At most 10 other phone numbers can be added".to_string());
    }
    let mut normalized: Vec<String> = Vec::with_capacity(phones.len());
    for phone in phones {
        let parsed = normalize_phone_strict(phone)?;
        if !normalized.iter().any(|p| p == &parsed) {
            normalized.push(parsed);
        }
    }
    Ok(normalized)
}

pub fn sanitize_username_candidate(input: &str) -> String {
    input
        .trim()
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

pub fn derive_username_candidate_from_email(email: &str) -> String {
    sanitize_username_candidate(&normalize_email(email))
}

pub fn derive_username_candidate_from_phone(phone: &str) -> Result<String, String> {
    normalize_phone_strict(phone).map(|normalized| sanitize_username_candidate(&normalized))
}

pub fn mask_identifier(input: &str) -> String {
    if input.is_empty() {
        return "".to_string();
    }
    if input.contains('@') {

        if let Some((name, domain)) = input.split_once('@') {
            if name.len() <= 2 {
                return format!("{}***@{}", &name[..1], domain);
            } else {
                return format!("{}***{}@{}", &name[..1], &name[name.len() - 1..], domain);
            }
        }
    } else if input.chars().all(|c| c.is_ascii_digit()) && input.len() == 11 {
        return format!("{}****{}", &input[..3], &input[input.len() - 4..]);
    }

    if input.len() <= 2 {
        format!("{}*", &input[..1])
    } else {
        format!("{}***{}", &input[..1], &input[input.len() - 1..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;


    #[test]
    fn test_sanitize_html_removes_script_tags() {
        let input = "<script>alert('xss')</script>Hello";
        let result = sanitize_html(input);
        assert!(!result.contains("<script>"));
        assert!(result.contains("Hello"));
    }

    #[test]
    fn test_sanitize_html_removes_onclick() {
        let input = "<div onclick=\"alert('xss')\">Click me</div>";
        let result = sanitize_html(input);
        assert!(!result.contains("onclick"));
        assert!(result.contains("Click me"));
    }

    #[test]
    fn test_sanitize_html_removes_javascript_protocol() {
        let input = "<a href=\"javascript:alert('xss')\">Link</a>";
        let result = sanitize_html(input);
        assert!(!result.contains("javascript:"));
    }

    #[test]
    fn test_sanitize_html_preserves_safe_tags() {
        let input = "<p>Hello <strong>World</strong></p>";
        let result = sanitize_html(input);
        assert!(result.contains("<p>"));
        assert!(result.contains("<strong>"));
        assert!(result.contains("Hello"));
        assert!(result.contains("World"));
    }

    #[test]
    fn test_sanitize_html_empty_input() {
        assert_eq!(sanitize_html(""), "");
    }

    #[test]
    fn test_sanitize_html_plain_text() {
        let input = "Just plain text without HTML";
        assert_eq!(sanitize_html(input), input);
    }


    #[test]
    fn test_normalize_email_lowercase() {
        assert_eq!(normalize_email("TEST@EXAMPLE.COM"), "test@example.com");
    }

    #[test]
    fn test_normalize_email_trim_whitespace() {
        assert_eq!(normalize_email("  user@example.com  "), "user@example.com");
    }

    #[test]
    fn test_normalize_email_combined() {
        assert_eq!(normalize_email("  TEST@Example.COM  "), "test@example.com");
    }

    #[test]
    fn test_normalize_email_preserves_local_plus() {
        assert_eq!(
            normalize_email("User+Tag@Example.COM"),
            "user+tag@example.com"
        );
    }

    #[test]
    fn test_parse_user_id() {
        assert_eq!(parse_user_id("62101952"), Ok(62_101_952));
        assert!(parse_user_id("").is_err());
        assert!(parse_user_id("abc").is_err());
        assert!(parse_user_id("0").is_err());
    }

    #[test]
    fn test_build_user_day_key() {
        let date = NaiveDate::from_ymd_opt(2026, 5, 1).expect("valid date");
        assert_eq!(build_user_day_key(date), Ok("2026-05-01".to_string()));
    }

    #[test]
    fn test_encode_user_id() {
        let date = NaiveDate::from_ymd_opt(2026, 5, 1).expect("valid date");
        assert_eq!(encode_user_id(date, 37), Ok(62_101_952));
    }

    #[test]
    fn test_build_user_id_from_date_and_seq() {
        let date = NaiveDate::from_ymd_opt(2026, 5, 1).expect("valid date");
        assert_eq!(build_user_id_from_date_and_seq(date, 37), Ok(62_101_952));
    }

    #[test]
    fn test_parse_user_id_date_code() {
        let parts = parse_user_id_date_code(62_101).expect("date code should parse");
        assert_eq!(parts.yy, 1);
        assert_eq!(parts.ddd, 121);
        assert_eq!(parts.day_key, "2026-05-01");
    }

    #[test]
    fn test_decode_user_id_to_seq() {
        assert_eq!(decode_user_id_to_seq(62_101_952), Ok(37));
    }

    #[test]
    fn test_encode_user_id_rejects_zero_seq() {
        let date = NaiveDate::from_ymd_opt(2026, 5, 1).expect("valid date");
        assert!(encode_user_id(date, 0).is_err());
    }


    #[test]
    fn test_normalize_phone_chinese_mobile() {

        let result = normalize_phone("+8613812345678");
        assert!(result.starts_with('+') || result.starts_with("86"));
        assert!(result.contains("13812345678"));
    }

    #[test]
    fn test_normalize_phone_digits_only() {
        let result = normalize_phone("13812345678");

        assert!(result.chars().all(|c| c.is_ascii_digit() || c == '+'));
    }

    #[test]
    fn test_normalize_phone_with_spaces() {
        let result = normalize_phone("  138 1234 5678  ");

        assert!(result.chars().all(|c| c.is_ascii_digit() || c == '+'));
    }

    #[test]
    fn test_normalize_phone_international() {

        let result = normalize_phone("+12125551234");
        assert!(result.starts_with('+'));
        assert!(result.contains("2125551234"));
    }


    #[test]
    fn test_normalize_phone_strict_empty_error() {
        let result = normalize_phone_strict("");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("empty"));
    }

    #[test]
    fn test_normalize_phone_strict_valid() {
        let result = normalize_phone_strict("+8613812345678");
        assert!(result.is_ok());
        let phone = match result {
            Ok(v) => v,
            Err(e) => panic!("normalize_phone_strict failed: {}", e),
        };
        assert!(phone.starts_with('+'));
    }

    #[test]
    fn test_normalize_phone_strict_invalid_format() {
        let result = normalize_phone_strict("not-a-phone");
        assert!(result.is_err());
    }


    #[test]
    fn test_normalize_phone_list_strict_exceeds_limit() {
        let phones: Vec<String> = (0..11).map(|i| format!("+861381234567{}", i)).collect();
        let result = normalize_phone_list_strict(&phones);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("10"));
    }

    #[test]
    fn test_normalize_phone_list_strict_dedup() {
        let phones = vec![
            "+8613812345678".to_string(),
            "+8613812345678".to_string(),
        ];
        let result = normalize_phone_list_strict(&phones);
        assert!(result.is_ok());
        let normalized = match result {
            Ok(v) => v,
            Err(e) => panic!("normalize_phone_list_strict failed: {}", e),
        };
        assert_eq!(normalized.len(), 1);
    }

    #[test]
    fn test_normalize_phone_list_strict_valid() {
        let phones = vec!["+8613812345678".to_string(), "+8613912345678".to_string()];
        let result = normalize_phone_list_strict(&phones);
        assert!(result.is_ok());
        let normalized = match result {
            Ok(v) => v,
            Err(e) => panic!("normalize_phone_list_strict failed: {}", e),
        };
        assert_eq!(normalized.len(), 2);
    }

    #[test]
    fn test_sanitize_username_candidate() {
        assert_eq!(sanitize_username_candidate(" User.Name+1 "), "username1");
    }

    #[test]
    fn test_derive_username_candidate_from_email() {
        assert_eq!(
            derive_username_candidate_from_email("Hello.World+Tag@example.com"),
            "helloworldtagexamplecom"
        );
    }

    #[test]
    fn test_derive_username_candidate_from_phone() {
        let candidate = derive_username_candidate_from_phone("+86 138-1234-5678");
        assert!(candidate.is_ok());
        assert_eq!(candidate.unwrap_or_default(), "8613812345678");
    }


    #[test]
    fn test_mask_identifier_email() {
        let result = mask_identifier("testuser@example.com");
        assert!(result.contains("***"));
        assert!(result.contains("@example.com"));
        assert!(!result.contains("testuser"));
    }

    #[test]
    fn test_mask_identifier_email_short_name() {
        let result = mask_identifier("ab@example.com");
        assert!(result.contains("***"));
        assert!(result.contains("@example.com"));
    }

    #[test]
    fn test_mask_identifier_phone_11_digits() {
        let result = mask_identifier("13812345678");
        assert!(result.contains("****"));
        assert!(result.starts_with("138"));
        assert!(result.ends_with("5678"));
    }

    #[test]
    fn test_mask_identifier_empty() {
        assert_eq!(mask_identifier(""), "");
    }

    #[test]
    fn test_mask_identifier_short_username() {
        let result = mask_identifier("ab");
        assert!(result.contains('*'));
    }

    #[test]
    fn test_mask_identifier_normal_username() {
        let result = mask_identifier("johndoe");
        assert!(result.contains("***"));
        assert!(result.starts_with('j'));
        assert!(result.ends_with('e'));
    }
}
