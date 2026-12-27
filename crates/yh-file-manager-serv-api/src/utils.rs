use axum::http::HeaderValue;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use std::path::Path;


pub async fn fs_canonicalize_async(
    path: &std::path::Path,
) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let path = path.to_path_buf();
    let canonical = tokio::task::spawn_blocking(move || std::fs::canonicalize(path)).await??;
    Ok(canonical)
}

pub fn fs_canonicalize(
    path: &std::path::Path,
) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {

    let canonical = std::fs::canonicalize(path)?;
    Ok(canonical)
}


pub fn is_text_file(path: &Path) -> bool {
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    mime.type_() == "text"
        || mime.subtype() == "json"
        || mime.subtype() == "xml"
        || mime.subtype() == "javascript"
        || mime.subtype() == "x-yaml"
        || mime.subtype() == "yaml"
}


pub fn get_mime_type(path: &Path) -> String {
    mime_guess::from_path(path)
        .first_or_octet_stream()
        .to_string()
}


pub fn is_safe_path(path: &str) -> bool {
    let path = Path::new(path);

    for component in path.components() {
        if component == std::path::Component::ParentDir {
            return false;
        }
    }
    true
}


pub fn normalize_logical_path(path: &str) -> String {
    if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{}", path)
    }
}

pub fn normalize_logical_path_without_trailing_slash(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed == "/" {
        return "/".to_string();
    }
    normalize_logical_path(trimmed)
        .trim_end_matches('/')
        .to_string()
}

pub fn escape_html(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

pub fn encode_path_for_url(path: &str) -> String {
    let trimmed = path.trim_matches('/');
    if trimmed.is_empty() {
        return String::new();
    }
    trimmed
        .split('/')
        .map(|segment| utf8_percent_encode(segment, NON_ALPHANUMERIC).to_string())
        .collect::<Vec<_>>()
        .join("/")
}

fn ascii_download_filename(filename: &str, fallback: &str) -> String {
    let mut sanitized = String::with_capacity(filename.len());
    for ch in filename.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-' | ' ' | '(' | ')' | '[' | ']')
        {
            sanitized.push(ch);
        } else {
            sanitized.push('_');
        }
    }
    let sanitized = sanitized.trim().trim_matches('.').to_string();
    if sanitized.is_empty() {
        fallback.to_string()
    } else {
        sanitized
    }
}

pub fn build_content_disposition_value(
    disposition: &str,
    filename: &str,
    fallback: &str,
) -> Option<HeaderValue> {
    let ascii = ascii_download_filename(filename, fallback);
    let encoded = utf8_percent_encode(filename, NON_ALPHANUMERIC).to_string();
    HeaderValue::from_str(
        format!(
            "{}; filename=\"{}\"; filename*=UTF-8''{}",
            disposition, ascii, encoded
        )
        .as_str(),
    )
    .ok()
}


pub fn parse_range_header(
    range: &str,
    file_size: u64,
) -> Result<Option<(u64, u64)>, std::io::Error> {

    if !range.starts_with("bytes=") {
        return Ok(None);
    }
    let range_part = if let Some(v) = range.strip_prefix("bytes=") {
        v
    } else {
        return Ok(None);
    };
    if let Some(suffix_str) = range_part.strip_prefix('-') {
        if suffix_str.is_empty() {
            return Ok(None);
        }
        let suffix_len = suffix_str.parse::<u64>().map_err(|_| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("Invalid suffix length: {}", suffix_str),
            )
        })?;
        if suffix_len == 0 || file_size == 0 {
            return Ok(None);
        }
        let start = file_size.saturating_sub(suffix_len);
        return Ok(Some((start, file_size - 1)));
    }

    if range_part.ends_with('-') {
        let start_str = range_part.trim_end_matches('-');
        if start_str.is_empty() {
            return Ok(None);
        }
        let start = start_str.parse::<u64>().map_err(|_| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("Invalid start byte: {}", start_str),
            )
        })?;
        if start >= file_size {
            return Ok(None);
        }
        return Ok(Some((start, file_size - 1)));
    }

    let mut parts = range_part.splitn(3, '-');
    let start_raw = if let Some(v) = parts.next() {
        v
    } else {
        return Ok(None);
    };
    let end_raw = if let Some(v) = parts.next() {
        v
    } else {
        return Ok(None);
    };
    if parts.next().is_some() {
        return Ok(None);
    }
    let start = start_raw.parse::<u64>().map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("Invalid start byte: {}", start_raw),
        )
    })?;
    let end = end_raw.parse::<u64>().map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("Invalid end byte: {}", end_raw),
        )
    })?;
    if start > end || start >= file_size {
        return Ok(None);
    }
    let actual_end = if end >= file_size { file_size - 1 } else { end };
    Ok(Some((start, actual_end)))
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn test_normalize_logical_path_already_absolute() {
        let path = "/folder/file.txt";
        let result = normalize_logical_path(path);
        assert_eq!(result, "/folder/file.txt");
    }

    #[test]
    fn test_normalize_logical_path_relative() {
        let path = "folder/file.txt";
        let result = normalize_logical_path(path);
        assert_eq!(result, "/folder/file.txt");
    }

    #[test]
    fn test_normalize_logical_path_single_component() {
        let path = "file.txt";
        let result = normalize_logical_path(path);
        assert_eq!(result, "/file.txt");
    }

    #[test]
    fn test_normalize_logical_path_without_trailing_slash_root() {
        let result = normalize_logical_path_without_trailing_slash(" /");
        assert_eq!(result, "/");
    }

    #[test]
    fn test_normalize_logical_path_without_trailing_slash_nested() {
        let result = normalize_logical_path_without_trailing_slash(" folder/file.txt// ");
        assert_eq!(result, "/folder/file.txt");
    }

    #[test]
    fn build_content_disposition_escapes_special_filename() {
        let value = build_content_disposition_value("attachment", "bad\";name.txt", "download")
            .expect("content disposition header");
        let rendered = value.to_str().expect("header to str");
        assert!(rendered.contains("attachment;"));
        assert!(rendered.contains("filename*=UTF-8''"));
        assert!(!rendered.contains("bad\";name"));
    }

    #[test]
    fn escape_html_escapes_special_characters() {
        assert_eq!(
            escape_html("<tag attr='1'>&\""),
            "&lt;tag attr=&#39;1&#39;&gt;&amp;&quot;"
        );
    }


    #[test]
    fn test_is_safe_path_valid() {
        assert!(is_safe_path("/folder/file.txt"));
        assert!(is_safe_path("/a/b/c"));
        assert!(is_safe_path("file.txt"));
        assert!(is_safe_path("/"));
    }

    #[test]
    fn test_is_safe_path_traversal_attempt() {
        assert!(!is_safe_path("../etc/passwd"));
        assert!(!is_safe_path("/folder/../../etc/passwd"));
        assert!(!is_safe_path("folder/..//etc/passwd"));
    }


    #[test]
    fn test_parse_range_header_valid_full() {
        let result = parse_range_header("bytes=0-1023", 2048);
        assert!(matches!(result, Ok(Some((0, 1023)))));
    }

    #[test]
    fn test_parse_range_header_valid_suffix() {
        let result = parse_range_header("bytes=0-", 2048);
        assert!(matches!(result, Ok(Some((0, 2047)))));
    }

    #[test]
    fn test_parse_range_header_invalid_format() {
        let result = parse_range_header("invalid", 2048);
        assert!(matches!(result, Ok(None)));
    }

    #[test]
    fn test_parse_range_header_start_exceeds_file() {
        let result = parse_range_header("bytes=3000-", 2048);
        assert!(matches!(result, Ok(None)));
    }

    #[test]
    fn test_parse_range_header_start_greater_than_end() {
        let result = parse_range_header("bytes=100-50", 2048);
        assert!(matches!(result, Ok(None)));
    }

    #[test]
    fn test_parse_range_header_end_exceeds_file() {
        let result = parse_range_header("bytes=0-3000", 2048);
        assert!(matches!(result, Ok(Some((0, 2047)))));
    }

    #[test]
    fn test_parse_range_header_empty_start() {
        let result = parse_range_header("bytes=-500", 2048);
        assert!(matches!(result, Ok(Some((1548, 2047)))));
    }

    #[test]
    fn test_parse_range_header_suffix_larger_than_file_size() {
        let result = parse_range_header("bytes=-99999", 2048);
        assert!(matches!(result, Ok(Some((0, 2047)))));
    }

    #[test]
    fn test_parse_range_header_suffix_zero_is_invalid() {
        let result = parse_range_header("bytes=-0", 2048);
        assert!(matches!(result, Ok(None)));
    }


    #[test]
    fn test_is_text_file_txt() {
        assert!(is_text_file(Path::new("test.txt")));
    }

    #[test]
    fn test_is_text_file_md() {
        assert!(is_text_file(Path::new("readme.md")));
    }

    #[test]
    fn test_is_text_file_json() {
        assert!(is_text_file(Path::new("data.json")));
    }

    #[test]
    fn test_is_text_file_binary() {
        assert!(!is_text_file(Path::new("image.jpg")));
    }


    #[test]
    fn test_get_mime_type_txt() {
        let mime = get_mime_type(Path::new("document.txt"));
        assert!(mime.contains("text/plain"));
    }

    #[test]
    fn test_get_mime_type_html() {
        let mime = get_mime_type(Path::new("page.html"));
        assert!(mime.contains("text/html"));
    }
}
