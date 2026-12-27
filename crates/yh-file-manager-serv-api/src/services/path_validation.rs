use crate::services::types::FileManagerService;
use std::path::Path;
impl FileManagerService {
    pub fn validate_user_path(&self, path: &str) -> Result<String, Box<dyn std::error::Error>> {
        use percent_encoding::percent_decode_str;

        if path.trim().is_empty() || path.trim() == "/" {
            return Ok("".to_string());
        }

        let decoded_path = percent_decode_str(path).decode_utf8_lossy();
        let mut cleaned_path = decoded_path.trim();

        cleaned_path = match cleaned_path.strip_prefix('/') {
            Some(v) => v,
            None => cleaned_path,
        };

        if cleaned_path.starts_with('\\') || cleaned_path.contains(':') {
            yh_console_log::yhlog(
                "warn",
                &format!("Absolute path attack detected: {}", cleaned_path),
            );
            return Err("Absolute paths not allowed".into());
        }

        if cleaned_path.contains("..") {
            yh_console_log::yhlog("warn", "Path traversal attack detected - '..' not allowed");
            return Err("Invalid path: Path traversal not allowed".into());
        }
        for (index, char) in cleaned_path.char_indices() {
            if char == '<'
                || char == '>'
                || char == ':'
                || char == '"'
                || char == '|'
                || char == '?'
                || char == '*'
                || char == '\0'
            {
                return Err(
                    format!("Invalid character '{}' in path at position {}", char, index).into(),
                );
            }
            let upper_char = char.to_ascii_uppercase();
            if (upper_char == 'C' || upper_char == 'P' || upper_char == 'A' || upper_char == 'N')
                && index == 0
                && cleaned_path.len() == 3
                && cleaned_path.chars().nth(1) == Some('.')
            {
                return Err(format!("Reserved filename not allowed: {}", cleaned_path).into());
            }
        }
        let normalized_separators = cleaned_path.replace('\\', "/");
        let normalized = if normalized_separators.starts_with('/') {
            normalized_separators.trim_start_matches('/').to_string()
        } else {
            normalized_separators.to_string()
        };
        let path_buf = std::path::Path::new(&normalized);
        let normalized_clean = path_buf
            .components()
            .filter(|c| !matches!(c, std::path::Component::ParentDir))
            .collect::<std::path::PathBuf>()
            .to_string_lossy()
            .to_string();

        if normalized_clean.contains("..")
            || normalized_clean.starts_with('/')
            || normalized_clean.contains(':')
        {
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "Path validation failed after normalization: {}",
                    normalized_clean
                ),
            );
            return Err("Invalid path after normalization".into());
        }
        yh_console_log::yhlog(
            "info",
            &format!(
                "validate_user_path: input='{}' -> output='{}'",
                path, normalized_clean
            ),
        );
        Ok(normalized_clean)
    }
    pub async fn is_temp_dir_path(&self, path: &Path) -> bool {
        let path_str = path.to_string_lossy();
        path_str.starts_with(&format!("{}/temp_", self.get_temp_dir().await))
    }
}
