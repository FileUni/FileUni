use rand::Rng;
use rand::distributions::Alphanumeric;
use sha2::{Digest, Sha256};
#[cfg(any(windows, test))]
use std::borrow::Cow;
use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::RwLock;
use std::sync::atomic::{AtomicU8, Ordering};
use zeroize::Zeroize;

#[derive(Debug, Clone)]
pub struct AllocatorRuntimeState {
    pub compiled: Arc<str>,
    pub effective: Arc<str>,
}

static HARDWARE_PROFILE_CODE: AtomicU8 = AtomicU8::new(0);
static RUNTIME_DIR: RwLock<Option<Arc<str>>> = RwLock::new(None);
static TEMP_DIR: RwLock<Option<Arc<str>>> = RwLock::new(None);
static ALLOCATOR_RUNTIME_STATE: RwLock<Option<AllocatorRuntimeState>> = RwLock::new(None);

const PRIMARY_RUNTIME_DIR_TOKEN: &str = "{RUNTIMEDIR}";
const PRIMARY_TEMP_DIR_TOKEN: &str = "{TEMPDIR}";

fn normalize_ip_literal(input: &str) -> &str {
    input
        .trim()
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .unwrap_or_else(|| input.trim())
}

pub fn parse_ip_addr(input: &str) -> Result<IpAddr, String> {
    let normalized = normalize_ip_literal(input);
    normalized
        .parse::<IpAddr>()
        .map_err(|e| format!("invalid IP address '{}': {}", input.trim(), e))
}

pub fn socket_addr_from_ip_port(ip: &str, port: u16) -> Result<SocketAddr, String> {
    let parsed_ip = parse_ip_addr(ip)?;
    Ok(SocketAddr::new(parsed_ip, port))
}

pub fn ip_addr_to_url_host(ip: &str) -> Result<String, String> {
    let parsed_ip = parse_ip_addr(ip)?;
    Ok(match parsed_ip {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => format!("[{}]", v6),
    })
}

pub fn localhost_for_bind_ip(ip: &str) -> Result<String, String> {
    let parsed_ip = parse_ip_addr(ip)?;
    Ok(match parsed_ip {
        IpAddr::V4(v4) if v4.is_unspecified() => "127.0.0.1".to_string(),
        IpAddr::V6(v6) if v6.is_unspecified() => "::1".to_string(),
        _ => parsed_ip.to_string(),
    })
}

fn hardware_profile_code_from_str(profile: &str) -> Option<u8> {
    match profile.trim().to_ascii_lowercase().as_str() {
        "low_memory" => Some(1),
        "balanced" => Some(2),
        "throughput" => Some(3),
        _ => None,
    }
}

pub fn set_current_hardware_profile(profile: &str) -> Result<(), String> {
    let code = hardware_profile_code_from_str(profile).ok_or_else(|| {
        format!(
            "Invalid hardware profile '{}': expected one of [low_memory, balanced, throughput]",
            profile
        )
    })?;
    HARDWARE_PROFILE_CODE.store(code, Ordering::Relaxed);
    Ok(())
}

pub fn set_runtime_dir(path: &str) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("runtime directory cannot be empty".to_string());
    }
    let normalized = path_to_string(PathBuf::from(trimmed));
    let mut guard = RUNTIME_DIR
        .write()
        .map_err(|_| "runtime directory lock poisoned".to_string())?;
    *guard = Some(Arc::from(normalized));
    Ok(())
}

pub fn set_temp_dir(path: &str) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("temp directory cannot be empty".to_string());
    }
    let normalized = path_to_string(PathBuf::from(trimmed));
    let mut guard = TEMP_DIR
        .write()
        .map_err(|_| "temp directory lock poisoned".to_string())?;
    *guard = Some(Arc::from(normalized));
    Ok(())
}

#[cfg(any(windows, test))]
fn looks_like_windows_drive_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

#[cfg(any(windows, test))]
fn strip_windows_verbatim_prefix(path: &str) -> Cow<'_, str> {
    if let Some(stripped) = path.strip_prefix(r"\\?\UNC\") {
        return Cow::Owned(format!(r"\\{}", stripped));
    }
    if let Some(stripped) = path.strip_prefix(r"\\?\")
        && looks_like_windows_drive_path(stripped)
    {
        return Cow::Borrowed(stripped);
    }
    Cow::Borrowed(path)
}

pub fn path_to_string(path: impl AsRef<Path>) -> String {
    #[cfg(windows)]
    {
        let raw = path.as_ref().as_os_str().to_string_lossy();
        strip_windows_verbatim_prefix(raw.as_ref()).into_owned()
    }

    #[cfg(not(windows))]
    {
        path.as_ref().to_string_lossy().to_string()
    }
}

fn sqlite_query_separator_index(raw_path: &str) -> Option<usize> {
    if let Some(stripped) = raw_path.strip_prefix(r"\\?\UNC\") {
        return stripped.find('?').map(|idx| idx + r"\\?\UNC\".len());
    }
    if let Some(stripped) = raw_path.strip_prefix(r"\\?\") {
        return stripped.find('?').map(|idx| idx + r"\\?\".len());
    }
    raw_path.find('?')
}

pub fn split_sqlite_dsn_path_and_query(dsn: &str) -> Option<(&str, Option<&str>)> {
    let raw_path = dsn
        .strip_prefix("sqlite://")
        .or_else(|| dsn.strip_prefix("sqlite:"))?;
    let Some(query_index) = sqlite_query_separator_index(raw_path) else {
        return Some((raw_path, None));
    };
    let query = raw_path
        .get(query_index + 1..)
        .filter(|value| !value.is_empty());
    Some((&raw_path[..query_index], query))
}

pub fn get_runtime_dir() -> Option<Arc<str>> {
    RUNTIME_DIR
        .read()
        .ok()
        .and_then(|guard| guard.as_ref().map(Arc::clone))
}

pub fn get_temp_dir() -> Option<Arc<str>> {
    TEMP_DIR
        .read()
        .ok()
        .and_then(|guard| guard.as_ref().map(Arc::clone))
}

pub fn set_allocator_runtime_state(compiled: &str, effective: &str) -> Result<(), String> {
    let mut guard = ALLOCATOR_RUNTIME_STATE
        .write()
        .map_err(|_| "allocator runtime state lock poisoned".to_string())?;
    *guard = Some(AllocatorRuntimeState {
        compiled: Arc::from(compiled.trim()),
        effective: Arc::from(effective.trim()),
    });
    Ok(())
}

pub fn get_allocator_runtime_state() -> Option<AllocatorRuntimeState> {
    ALLOCATOR_RUNTIME_STATE
        .read()
        .ok()
        .and_then(|guard| guard.as_ref().cloned())
}

fn replace_runtime_dir_token(input: &str, token: &str, runtime_dir: &str) -> String {
    if !input.contains(token) {
        return input.to_string();
    }
    let mut output = String::with_capacity(input.len() + runtime_dir.len());
    let mut cursor = 0usize;
    while let Some(found) = input[cursor..].find(token) {
        let absolute = cursor + found;
        output.push_str(&input[cursor..absolute]);
        let next_index = absolute + token.len();
        let next_char = input[next_index..].chars().next();
        let base = runtime_dir.trim_end_matches(['/', '\\']);
        output.push_str(base);
        if let Some(ch) = next_char
            && ch != '/'
            && ch != '\\'
        {
            output.push(std::path::MAIN_SEPARATOR);
        }
        cursor = next_index;
    }
    output.push_str(&input[cursor..]);
    output
}

fn replace_runtime_dir_placeholders(input: &str, runtime_dir: &str) -> String {
    replace_runtime_dir_token(input, PRIMARY_RUNTIME_DIR_TOKEN, runtime_dir)
}

fn replace_temp_dir_placeholders(input: &str, temp_dir: &str) -> String {
    replace_runtime_dir_token(input, PRIMARY_TEMP_DIR_TOKEN, temp_dir)
}

pub fn expand_runtime_dir_placeholders(value: &mut serde_json::Value) {
    let Some(runtime_dir) = get_runtime_dir() else {
        return;
    };
    let temp_dir = get_temp_dir();
    fn recurse_with_temp(value: &mut serde_json::Value, runtime_dir: &str, temp_dir: Option<&str>) {
        match value {
            serde_json::Value::String(text) => {
                *text = replace_runtime_dir_placeholders(text, runtime_dir);
                if let Some(temp_dir) = temp_dir {
                    *text = replace_temp_dir_placeholders(text, temp_dir);
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    recurse_with_temp(item, runtime_dir, temp_dir);
                }
            }
            serde_json::Value::Object(table) => {
                for (_, child) in table.iter_mut() {
                    recurse_with_temp(child, runtime_dir, temp_dir);
                }
            }
            _ => {}
        }
    }
    recurse_with_temp(value, runtime_dir.as_ref(), temp_dir.as_deref());
}

pub fn resolve_sqlite_dsn_against_runtime_dir(dsn: &str) -> String {
    let Some((raw_path, query)) = split_sqlite_dsn_path_and_query(dsn) else {
        return dsn.to_string();
    };

    if raw_path.is_empty() || raw_path == ":memory:" {
        return dsn.to_string();
    }

    let build_dsn = |path: String| match query {
        Some(query) => format!("sqlite://{}?{}", path, query),
        None => format!("sqlite://{}", path),
    };


    if raw_path.contains(PRIMARY_RUNTIME_DIR_TOKEN) {
        let Some(runtime_dir) = get_runtime_dir() else {
            return dsn.to_string();
        };
        let expanded = replace_runtime_dir_placeholders(raw_path, runtime_dir.as_ref());
        return build_dsn(path_to_string(Path::new(&expanded)));
    }

    if raw_path.contains(PRIMARY_TEMP_DIR_TOKEN) {
        let Some(temp_dir) = get_temp_dir() else {
            return dsn.to_string();
        };
        let expanded = replace_temp_dir_placeholders(raw_path, temp_dir.as_ref());
        return build_dsn(path_to_string(Path::new(&expanded)));
    }

    let path = Path::new(raw_path);
    if path.is_absolute() {
        return build_dsn(path_to_string(path));
    }

    let Some(runtime_dir) = get_runtime_dir() else {
        return dsn.to_string();
    };

    let normalized_relative = raw_path
        .strip_prefix("./")
        .or_else(|| raw_path.strip_prefix(".\\"))
        .unwrap_or(raw_path);
    let absolute_path = Path::new(runtime_dir.as_ref()).join(normalized_relative);
    build_dsn(path_to_string(&absolute_path))
}

pub fn default_runtime_dir() -> Result<std::path::PathBuf, String> {
    let base = dirs::config_dir()
        .ok_or_else(|| "Failed to resolve platform runtime directory base".to_string())?;
    Ok(base.join("fileuni"))
}

fn normalize_runtime_dir_arg(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|v| !v.is_empty())
}

pub fn resolve_runtime_dir(runtime_dir: Option<&str>) -> Result<std::path::PathBuf, String> {
    match normalize_runtime_dir_arg(runtime_dir) {
        Some(runtime_dir) => Ok(std::path::PathBuf::from(runtime_dir)),
        None => default_runtime_dir(),
    }
}

pub fn resolve_runtime_dirs(
    runtime_dir: Option<&str>,
    legacy_runtime_dir_from_config_dir: Option<&str>,
    legacy_runtime_dir_from_app_data_dir: Option<&str>,
) -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
    let runtime_dir = normalize_runtime_dir_arg(runtime_dir)
        .or_else(|| normalize_runtime_dir_arg(legacy_runtime_dir_from_app_data_dir))
        .or_else(|| normalize_runtime_dir_arg(legacy_runtime_dir_from_config_dir));
    let runtime_dir = match runtime_dir {
        Some(runtime_dir) => std::path::PathBuf::from(runtime_dir),
        None => default_runtime_dir()?,
    };
    Ok((runtime_dir.clone(), runtime_dir))
}

pub async fn atomic_write_file_with_backup(
    path: impl AsRef<Path>,
    content: &str,
) -> Result<(), String> {
    let target_path = path.as_ref();

    if tokio::fs::metadata(target_path).await.is_ok() {
        let backup_path = format!(
            "{}.{}",
            target_path.to_string_lossy(),
            chrono::Local::now().format("%Y%m%d%H%M%S%3f")
        );

        let _ = tokio::fs::copy(target_path, &backup_path).await;
    }

    let tmp_path = PathBuf::from(format!("{}.tmp", target_path.to_string_lossy()));
    tokio::fs::write(&tmp_path, content)
        .await
        .map_err(|e| format!("Failed to write temporary file: {}", e))?;

    if let Err(e) = tokio::fs::rename(&tmp_path, target_path).await {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(format!("Failed to replace file: {}", e));
    }

    Ok(())
}


pub fn generate_random_string(len: usize) -> String {
    rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(len)
        .map(char::from)
        .collect()
}


pub fn normalize_and_hash_secret(secret_opt: &mut Option<Arc<str>>) -> Result<[u8; 32], String> {
    if let Some(s) = secret_opt.as_ref() {
        if &**s == "<REDACTED>" {
            return Err("Secret is already redacted, cannot re-hash".to_string());
        }
        if s.len() <= 3 {
            return Err("Secret is too short, must be more than 3 characters".to_string());
        }
    } else {
        return Err("Secret is missing".to_string());
    }

    let s_arc = secret_opt
        .take()
        .ok_or_else(|| "Secret disappeared unexpectedly".to_string())?;
    *secret_opt = Some(Arc::from("<REDACTED>"));


    let mut s_buf = s_arc.to_string();


    let mut hasher = Sha256::new();
    hasher.update(s_buf.as_bytes());
    let hash_result = hasher.finalize();
    let key_array: [u8; 32] = hash_result.into();


    s_buf.zeroize();
    drop(s_buf);
    Ok(key_array)
}
pub fn current_hardware_profile() -> &'static str {
    match HARDWARE_PROFILE_CODE.load(Ordering::Relaxed) {
        1 => "low_memory",
        3 => "throughput",
        _ => "balanced",
    }
}

#[cfg(test)]
#[allow(clippy::assertions_on_constants)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_random_string() {
        let s = generate_random_string(16);
        assert_eq!(s.len(), 16);
        assert!(s.chars().all(|c| c.is_ascii_alphanumeric()));
    }

    #[test]
    fn test_resolve_runtime_dirs_prefers_primary_runtime_dir() -> Result<(), String> {
        let (resolved_runtime_dir, mirrored_runtime_dir) = resolve_runtime_dirs(
            Some("/tmp/fileuni-runtime"),
            Some("/tmp/legacy-config"),
            Some("/tmp/legacy-app-data"),
        )?;
        assert_eq!(resolved_runtime_dir, PathBuf::from("/tmp/fileuni-runtime"));
        assert_eq!(mirrored_runtime_dir, PathBuf::from("/tmp/fileuni-runtime"));
        Ok(())
    }

    #[test]
    fn test_resolve_runtime_dirs_accepts_legacy_runtime_inputs() -> Result<(), String> {
        let (resolved_runtime_dir, mirrored_runtime_dir) =
            resolve_runtime_dirs(None, Some("/tmp/fileuni-runtime"), None)?;
        assert_eq!(resolved_runtime_dir, PathBuf::from("/tmp/fileuni-runtime"));
        assert_eq!(mirrored_runtime_dir, PathBuf::from("/tmp/fileuni-runtime"));
        Ok(())
    }

    #[test]
    fn test_normalize_and_hash_secret() -> Result<(), String> {
        let mut secret = Some(Arc::from("test-secret-key123"));
        let key = normalize_and_hash_secret(&mut secret)?;
        assert_eq!(key.len(), 32);
        assert_eq!(secret.as_deref(), Some("<REDACTED>"));
        Ok(())
    }

    #[test]
    fn test_normalize_and_hash_secret_too_short() {
        let mut secret = Some(Arc::from("abc"));
        let result = normalize_and_hash_secret(&mut secret);
        assert!(result.is_err());
        if let Err(e) = result {
            assert!(e.contains("too short"));
        }
    }

    #[test]
    fn test_normalize_and_hash_secret_already_redacted() {
        let mut secret = Some(Arc::from("<REDACTED>"));
        let result = normalize_and_hash_secret(&mut secret);
        assert!(result.is_err());
        if let Err(e) = result {
            assert!(e.contains("already redacted"));
        }
    }

    #[test]
    fn test_normalize_and_hash_secret_missing() {
        let mut secret: Option<Arc<str>> = None;
        let result = normalize_and_hash_secret(&mut secret);
        assert!(result.is_err());
        if let Err(e) = result {
            assert!(e.contains("missing"));
        }
    }

    #[test]
    fn test_replace_runtime_dir_token_inserts_separator_when_missing() {
        let input = "sqlite://{RUNTIMEDIR}fileuni-database.db";
        let replaced =
            replace_runtime_dir_token(input, PRIMARY_RUNTIME_DIR_TOKEN, "/var/lib/fileuni/");
        assert_eq!(replaced, "sqlite:///var/lib/fileuni/fileuni-database.db");
    }

    #[test]
    fn test_replace_runtime_dir_token_preserves_existing_separator() {
        let input = "{RUNTIMEDIR}/logs/fileuni.log";
        let replaced =
            replace_runtime_dir_token(input, PRIMARY_RUNTIME_DIR_TOKEN, "/var/lib/fileuni/");
        assert_eq!(replaced, "/var/lib/fileuni/logs/fileuni.log");
    }

    #[test]
    fn test_expand_runtime_dir_placeholders_recurses_nested_values() -> Result<(), String> {
        set_runtime_dir("/opt/fileuni")?;

        let mut value: serde_json::Value = serde_json::json!({
            "database": { "dsn": "sqlite://{RUNTIMEDIR}fileuni-database.db" },
            "system_backup": {
                "config_files": ["{RUNTIMEDIR}/config.yml"],
                "include_dirs": ["{RUNTIMEDIR}/uploads"]
            },
            "log": { "log_file": "{RUNTIMEDIR}/logs/fileuni.log" }
        });

        expand_runtime_dir_placeholders(&mut value);

        let database_dsn = value
            .get("database")
            .and_then(|v| v.get("dsn"))
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| "missing database.dsn".to_string())?;
        assert_eq!(database_dsn, "sqlite:///opt/fileuni/fileuni-database.db");

        let log_file = value
            .get("log")
            .and_then(|v| v.get("log_file"))
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| "missing log.log_file".to_string())?;
        assert_eq!(log_file, "/opt/fileuni/logs/fileuni.log");

        let first_config = value
            .get("system_backup")
            .and_then(|v| v.get("config_files"))
            .and_then(serde_json::Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| "missing system_backup.config_files[0]".to_string())?;
        assert_eq!(first_config, "/opt/fileuni/config.yml");

        Ok(())
    }

    #[test]
    fn test_resolve_sqlite_dsn_against_runtime_dir_for_relative_path() -> Result<(), String> {
        set_runtime_dir("/opt/fileuni-data")?;
        let resolved = resolve_sqlite_dsn_against_runtime_dir("sqlite://./fileuni-database.db");
        assert_eq!(resolved, "sqlite:///opt/fileuni-data/fileuni-database.db");
        Ok(())
    }

    #[test]
    fn test_resolve_sqlite_dsn_against_runtime_dir_expands_runtime_token() -> Result<(), String> {
        set_runtime_dir("/opt/fileuni-data")?;
        let resolved =
            resolve_sqlite_dsn_against_runtime_dir("sqlite://{RUNTIMEDIR}/fileuni-database.db");
        assert_eq!(resolved, "sqlite:///opt/fileuni-data/fileuni-database.db");
        Ok(())
    }

    #[test]
    fn test_split_sqlite_dsn_path_and_query_preserves_windows_verbatim_prefix() {
        let parsed = split_sqlite_dsn_path_and_query(r"sqlite://\\?\C:\data\fileuni.db?mode=rwc");
        assert_eq!(parsed, Some((r"\\?\C:\data\fileuni.db", Some("mode=rwc"))));
    }

    #[test]
    fn test_split_sqlite_dsn_path_and_query_preserves_windows_verbatim_unc_prefix() {
        let parsed = split_sqlite_dsn_path_and_query(
            r"sqlite://\\?\UNC\server\share\fileuni.db?cache=shared",
        );
        assert_eq!(
            parsed,
            Some((r"\\?\UNC\server\share\fileuni.db", Some("cache=shared"),))
        );
    }

    #[test]
    fn test_resolve_sqlite_dsn_against_runtime_dir_preserves_query_string() -> Result<(), String> {
        set_runtime_dir("/opt/fileuni-data")?;
        let resolved =
            resolve_sqlite_dsn_against_runtime_dir("sqlite://./fileuni-database.db?mode=rwc");
        assert_eq!(
            resolved,
            "sqlite:///opt/fileuni-data/fileuni-database.db?mode=rwc"
        );
        Ok(())
    }

    #[test]
    fn test_strip_windows_verbatim_prefix_handles_drive_and_unc() {
        assert_eq!(
            strip_windows_verbatim_prefix(r"\\?\C:\data\runtime").as_ref(),
            r"C:\data\runtime"
        );
        assert_eq!(
            strip_windows_verbatim_prefix(r"\\?\UNC\server\share\runtime").as_ref(),
            r"\\server\share\runtime"
        );
        assert_eq!(
            strip_windows_verbatim_prefix(r"\\?\Volume{abc}\runtime").as_ref(),
            r"\\?\Volume{abc}\runtime"
        );
    }

    #[test]
    fn test_resolve_sqlite_dsn_against_runtime_dir_keeps_absolute_path() -> Result<(), String> {
        set_runtime_dir("/opt/fileuni-data")?;
        let resolved =
            resolve_sqlite_dsn_against_runtime_dir("sqlite:///var/lib/fileuni/fileuni-database.db");
        assert_eq!(resolved, "sqlite:///var/lib/fileuni/fileuni-database.db");
        Ok(())
    }
}
