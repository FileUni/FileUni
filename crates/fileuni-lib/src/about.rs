use semver::Version;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[cfg(debug_assertions)]
use utoipa::ToSchema;

const PUBLIC_RELEASES_JSON_URL: &str = "https://fileuni.com/api/downloads/releases";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(debug_assertions, derive(ToSchema))]
pub struct RuntimeVersionInfo {
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(debug_assertions, derive(ToSchema))]
pub struct ReleaseChannelInfo {
    pub channel: String,
    pub version: String,
    pub has_update: bool,
    pub release_page_url: String,
    pub target_download_url: Option<String>,
    pub published_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(debug_assertions, derive(ToSchema))]
pub struct LatestReleaseInfo {
    pub current_version: String,
    pub current_channel: String,
    pub artifact_kind: String,
    pub target_os: String,
    pub target_arch: String,
    pub target_libc: Option<String>,
    pub install_source: InstallSourceInfo,
    pub has_update: bool,
    pub stable: Option<ReleaseChannelInfo>,
    pub prerelease: Option<ReleaseChannelInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(debug_assertions, derive(ToSchema))]
pub struct InstallSourceInfo {
    pub source: String,
    pub confidence: String,
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub enum ReleaseArtifactKind {
    Cli,
    Gui,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PublicReleaseCatalog {
    stable: Option<RemoteReleaseSummary>,
    prerelease: Option<RemoteReleaseSummary>,
    target_asset_urls: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteReleaseSummary {
    version: String,
    html_url: String,
    published_at: Option<String>,
}

pub fn get_runtime_version_info() -> RuntimeVersionInfo {
    RuntimeVersionInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
    }
}

pub async fn check_latest_release(
    current_version: &str,
    artifact_kind: ReleaseArtifactKind,
) -> Result<LatestReleaseInfo, String> {
    let current_channel = infer_release_channel(current_version);
    let install_source = detect_install_source();
    let client = reqwest::Client::builder()
        .build()
        .map_err(|error| format!("Failed to initialize update client: {error}"))?;

    let response = client
        .get(PUBLIC_RELEASES_JSON_URL)
        .send()
        .await
        .map_err(|error| format!("Failed to fetch release catalog: {error}"))?;

    if !response.status().is_success() {
        return Err(format!(
            "Release catalog request failed with status {}",
            response.status()
        ));
    }

    let catalog = response
        .json::<PublicReleaseCatalog>()
        .await
        .map_err(|error| format!("Failed to decode release catalog: {error}"))?;

    let normalized_current_version = normalize_version(current_version);
    let stable = build_channel_release_info(
        &normalized_current_version,
        artifact_kind,
        &catalog,
        "stable",
        catalog.stable.as_ref(),
    );
    let prerelease = build_channel_release_info(
        &normalized_current_version,
        artifact_kind,
        &catalog,
        "prerelease",
        catalog.prerelease.as_ref(),
    );

    if stable.is_none() && prerelease.is_none() {
        return Err("No matching release found in release catalog".to_string());
    }

    let has_update = if current_channel == "prerelease" {
        prerelease
            .as_ref()
            .map(|info| info.has_update)
            .unwrap_or(false)
    } else {
        stable.as_ref().map(|info| info.has_update).unwrap_or(false)
    };

    Ok(LatestReleaseInfo {
        current_version: normalized_current_version,
        current_channel: current_channel.to_string(),
        artifact_kind: artifact_kind.as_str().to_string(),
        target_os: current_download_os().to_string(),
        target_arch: current_download_arch().to_string(),
        target_libc: current_download_libc().map(str::to_string),
        install_source,
        has_update,
        stable,
        prerelease,
    })
}

fn build_channel_release_info(
    current_version: &str,
    artifact_kind: ReleaseArtifactKind,
    catalog: &PublicReleaseCatalog,
    channel: &str,
    release: Option<&RemoteReleaseSummary>,
) -> Option<ReleaseChannelInfo> {
    let release = release?;
    let normalized_version = normalize_version(&release.version);
    let target_key = build_target_asset_key(artifact_kind, channel);
    let target_download_url = catalog
        .target_asset_urls
        .get(&target_key)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());

    Some(ReleaseChannelInfo {
        channel: channel.to_string(),
        version: normalized_version.clone(),
        has_update: has_newer_version(current_version, &normalized_version),
        release_page_url: release.html_url.clone(),
        target_download_url,
        published_at: release.published_at.clone(),
    })
}

fn detect_install_source() -> InstallSourceInfo {
    let evidence = std::env::current_exe()
        .ok()
        .map(|path| vec![format!("exe_path:{}", path.display())])
        .unwrap_or_default();

    InstallSourceInfo {
        source: "unknown".to_string(),
        confidence: "low".to_string(),
        evidence,
    }
}

fn normalize_version(version: &str) -> String {
    version
        .trim()
        .trim_start_matches("FileUni-v")
        .trim_start_matches("fileuni-v")
        .trim_start_matches('v')
        .to_string()
}

fn infer_release_channel(version: &str) -> &'static str {
    let lowered = version.to_ascii_lowercase();
    if lowered.contains("alpha")
        || lowered.contains("beta")
        || lowered.contains("rc")
        || lowered.contains("pre")
        || lowered.contains("preview")
    {
        return "prerelease";
    }

    "stable"
}

fn has_newer_version(current_version: &str, latest_version: &str) -> bool {
    let parsed_current = Version::parse(current_version);
    let parsed_latest = Version::parse(latest_version);

    match (parsed_current, parsed_latest) {
        (Ok(current), Ok(latest)) => latest > current,
        _ => latest_version != current_version,
    }
}

fn build_target_asset_key(artifact_kind: ReleaseArtifactKind, channel: &str) -> String {
    let mut parts = vec![
        artifact_kind.as_str().to_string(),
        current_download_os().to_string(),
        current_download_arch().to_string(),
    ];

    if let Some(libc) = current_download_libc() {
        parts.push(libc.to_string());
    }

    format!("{}.{}", parts.join("-"), channel)
}

fn current_download_os() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else if cfg!(target_os = "freebsd") {
        "freebsd"
    } else {
        "linux"
    }
}

fn current_download_arch() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else if cfg!(target_arch = "arm") {
        "armv7"
    } else if cfg!(target_arch = "x86") {
        "i686"
    } else {
        "x86_64"
    }
}

fn current_download_libc() -> Option<&'static str> {
    if cfg!(target_os = "windows") {
        Some("msvc")
    } else if cfg!(target_os = "macos") {
        Some("darwin")
    } else if cfg!(target_os = "android") || cfg!(target_os = "ios") {
        Some("app")
    } else if cfg!(target_os = "freebsd") {
        Some("freebsd")
    } else if cfg!(all(target_os = "linux", target_env = "musl")) {
        Some("musl")
    } else if cfg!(target_os = "linux") {
        Some("gnu")
    } else {
        None
    }
}

impl ReleaseArtifactKind {
    fn as_str(self) -> &'static str {
        match self {
            ReleaseArtifactKind::Cli => "cli",
            ReleaseArtifactKind::Gui => "gui",
        }
    }
}
