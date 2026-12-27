use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ExternalToolDiagnoseReq {
    pub configured_values: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ExternalToolDiagnoseResponse {
    pub runtime_os: String,
    pub supported: bool,
    pub is_mobile_platform: bool,
    pub tools: Vec<ExternalToolDiagnosticItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ExternalToolProbeReq {
    pub tool_id: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ExternalToolProbeResponse {
    pub tool_id: String,
    pub display_name: String,
    pub available: bool,
    pub current_value: String,
    pub resolved_path: Option<String>,
    pub version_line: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct MediaBackendProbeReq {
    pub ffmpeg_path: String,
    pub backend: String,
    pub device: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct MediaBackendProbeResponse {
    pub ffmpeg_available: bool,
    pub ffmpeg_version_line: Option<String>,
    pub backend: String,
    pub encoder_name: Option<String>,
    pub backend_supported: bool,
    pub backend_available: bool,
    pub message: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ExternalToolDiagnosticItem {
    pub tool_id: String,
    pub group: String,
    pub display_name: String,
    pub config_key: String,
    pub status_code: String,
    pub supported: bool,
    pub available: bool,
    pub current_value: Option<String>,
    pub current_value_works: bool,
    pub resolved_path: Option<String>,
    pub suggested_value: Option<String>,
    pub version_line: Option<String>,
    pub suggestion_source: String,
    pub candidates: Vec<String>,
    pub warnings: Vec<String>,
    pub message: String,
    pub recommendation: String,
}

#[derive(Debug, Clone)]
struct ProbeSuccess {
    version_line: Option<String>,
}

#[derive(Clone, Copy)]
struct ToolSpec {
    tool_id: &'static str,
    group: &'static str,
    display_name: &'static str,
    config_key: &'static str,
    probe_args: &'static [&'static str],
}

const TOOL_SPECS: &[ToolSpec] = &[
    ToolSpec {
        tool_id: "vips",
        group: "thumbnail",
        display_name: "libvips",
        config_key: "vfs_storage_hub.thumbnail.tools.vips_path",
        probe_args: &["--version"],
    },
    ToolSpec {
        tool_id: "imagemagick",
        group: "thumbnail",
        display_name: "ImageMagick",
        config_key: "vfs_storage_hub.thumbnail.tools.imagemagick_path",
        probe_args: &["-version"],
    },
    ToolSpec {
        tool_id: "ffmpeg",
        group: "thumbnail",
        display_name: "FFmpeg",
        config_key: "vfs_storage_hub.external_tools.ffmpeg_path",
        probe_args: &["-version"],
    },
    ToolSpec {
        tool_id: "libreoffice",
        group: "thumbnail",
        display_name: "LibreOffice",
        config_key: "vfs_storage_hub.thumbnail.tools.libreoffice_path",
        probe_args: &["--version"],
    },
    ToolSpec {
        tool_id: "latexmk",
        group: "thumbnail",
        display_name: "latexmk",
        config_key: "file_manager_api.latex_preview.latexmk_path",
        probe_args: &["-v"],
    },
    ToolSpec {
        tool_id: "blender",
        group: "thumbnail",
        display_name: "Blender",
        config_key: "vfs_storage_hub.thumbnail.tools.blender_path",
        probe_args: &["--version"],
    },
    ToolSpec {
        tool_id: "7z",
        group: "compression",
        display_name: "7-Zip",
        config_key: "vfs_storage_hub.file_compress.exe_7zip_path",
        probe_args: &["--help"],
    },
];

pub async fn diagnose_external_tools(
    configured_values: &BTreeMap<String, String>,
) -> ExternalToolDiagnoseResponse {
    let runtime_os = normalized_runtime_os();
    let is_mobile_platform = matches!(runtime_os.as_str(), "android" | "ios");
    let supported = !is_mobile_platform;

    let mut tools = Vec::with_capacity(TOOL_SPECS.len());
    for spec in TOOL_SPECS {
        let configured = configured_values
            .get(spec.config_key)
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        tools.push(diagnose_tool(*spec, &runtime_os, supported, configured).await);
    }

    ExternalToolDiagnoseResponse {
        runtime_os,
        supported,
        is_mobile_platform,
        tools,
    }
}

pub async fn probe_external_tool(payload: &ExternalToolProbeReq) -> ExternalToolProbeResponse {
    let runtime_os = normalized_runtime_os();
    let is_mobile_platform = matches!(runtime_os.as_str(), "android" | "ios");
    let value = payload.value.trim().to_string();
    let Some(spec) = TOOL_SPECS
        .iter()
        .find(|spec| spec.tool_id == payload.tool_id.trim())
        .copied()
    else {
        return ExternalToolProbeResponse {
            tool_id: payload.tool_id.trim().to_string(),
            display_name: payload.tool_id.trim().to_string(),
            available: false,
            current_value: value,
            resolved_path: None,
            version_line: None,
            message: "Unsupported tool id".to_string(),
        };
    };

    if is_mobile_platform {
        return ExternalToolProbeResponse {
            tool_id: spec.tool_id.to_string(),
            display_name: spec.display_name.to_string(),
            available: false,
            current_value: value,
            resolved_path: None,
            version_line: None,
            message: format!(
                "{} is not supported on this runtime platform ({})",
                spec.display_name, runtime_os
            ),
        };
    }

    if value.is_empty() {
        return ExternalToolProbeResponse {
            tool_id: spec.tool_id.to_string(),
            display_name: spec.display_name.to_string(),
            available: false,
            current_value: value,
            resolved_path: None,
            version_line: None,
            message: "Executable path is empty".to_string(),
        };
    }

    match probe_executable(value.as_str(), spec.probe_args).await {
        Ok(probe) => {
            let resolved_path = resolve_current_value(value.as_str());
            let version_line = probe.version_line;
            if let Some(version) = version_line.as_deref()
                && !version_looks_expected(spec.tool_id, version)
            {
                return ExternalToolProbeResponse {
                    tool_id: spec.tool_id.to_string(),
                    display_name: spec.display_name.to_string(),
                    available: false,
                    current_value: value,
                    resolved_path,
                    version_line,
                    message: format!(
                        "The command started, but the version banner did not match {}",
                        spec.display_name
                    ),
                };
            }
            ExternalToolProbeResponse {
                tool_id: spec.tool_id.to_string(),
                display_name: spec.display_name.to_string(),
                available: true,
                current_value: value,
                resolved_path: resolved_path.clone(),
                version_line,
                message: format!(
                    "{} is available{}",
                    spec.display_name,
                    resolved_path
                        .as_deref()
                        .map(|path| format!(" at {}", path))
                        .unwrap_or_default()
                ),
            }
        }
        Err(error) => ExternalToolProbeResponse {
            tool_id: spec.tool_id.to_string(),
            display_name: spec.display_name.to_string(),
            available: false,
            current_value: value,
            resolved_path: resolve_current_value(payload.value.trim()),
            version_line: None,
            message: error,
        },
    }
}

pub async fn probe_media_backend(payload: &MediaBackendProbeReq) -> MediaBackendProbeResponse {
    let ffmpeg_path = payload.ffmpeg_path.trim();
    let backend = normalize_backend_name(&payload.backend);
    let device = payload
        .device
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);

    if backend != "none" && backend_encoder_name(&backend).is_none() {
        return MediaBackendProbeResponse {
            ffmpeg_available: false,
            ffmpeg_version_line: None,
            backend,
            encoder_name: None,
            backend_supported: false,
            backend_available: false,
            message:
                "Unsupported hardware backend. Expected one of none|vaapi|qsv|nvenc|videotoolbox|amf."
                    .to_string(),
            warnings: Vec::new(),
        };
    }

    let ffmpeg_probe = probe_executable(ffmpeg_path, &["-version"]).await;
    let (ffmpeg_available, ffmpeg_version_line, ffmpeg_error) = match ffmpeg_probe {
        Ok(probe) => (true, probe.version_line, None),
        Err(error) => (false, None, Some(error)),
    };
    if !ffmpeg_available {
        return MediaBackendProbeResponse {
            ffmpeg_available: false,
            ffmpeg_version_line,
            backend,
            encoder_name: backend_encoder_name(&payload.backend).map(str::to_string),
            backend_supported: false,
            backend_available: false,
            message: format!(
                "FFmpeg is unavailable: {}",
                ffmpeg_error.unwrap_or_else(|| "unknown error".to_string())
            ),
            warnings: Vec::new(),
        };
    }

    if backend == "none" {
        return MediaBackendProbeResponse {
            ffmpeg_available: true,
            ffmpeg_version_line,
            backend,
            encoder_name: Some("libx264".to_string()),
            backend_supported: true,
            backend_available: true,
            message: "FFmpeg is available. Software fallback can be used.".to_string(),
            warnings: Vec::new(),
        };
    }

    let Some(encoder_name) = backend_encoder_name(&backend) else {
        return MediaBackendProbeResponse {
            ffmpeg_available: true,
            ffmpeg_version_line,
            backend,
            encoder_name: None,
            backend_supported: false,
            backend_available: false,
            message:
                "Unsupported hardware backend. Expected one of none|vaapi|qsv|nvenc|videotoolbox|amf."
                    .to_string(),
            warnings: Vec::new(),
        };
    };

    let mut warnings = Vec::new();
    if matches!(backend.as_str(), "vaapi" | "qsv") && device.is_none() {
        warnings.push(format!(
            "{} usually needs an explicit device path such as /dev/dri/renderD128.",
            backend
        ));
    }

    let encoders_output = match capture_command_output(
        ffmpeg_path,
        &["-hide_banner", "-encoders"],
        std::time::Duration::from_secs(5),
    )
    .await
    {
        Ok(output) => output,
        Err(error) => {
            return MediaBackendProbeResponse {
                ffmpeg_available: true,
                ffmpeg_version_line,
                backend,
                encoder_name: Some(encoder_name.to_string()),
                backend_supported: false,
                backend_available: false,
                message: format!("Failed to inspect FFmpeg encoders: {}", error),
                warnings,
            };
        }
    };

    if !encoders_output
        .to_ascii_lowercase()
        .contains(&encoder_name.to_ascii_lowercase())
    {
        return MediaBackendProbeResponse {
            ffmpeg_available: true,
            ffmpeg_version_line,
            backend,
            encoder_name: Some(encoder_name.to_string()),
            backend_supported: false,
            backend_available: false,
            message: format!(
                "FFmpeg does not expose encoder {}. Install an FFmpeg build with {} support.",
                encoder_name, payload.backend
            ),
            warnings,
        };
    }

    match run_media_backend_probe(ffmpeg_path, &backend, device.as_deref(), encoder_name).await {
        Ok(()) => MediaBackendProbeResponse {
            ffmpeg_available: true,
            ffmpeg_version_line,
            backend,
            encoder_name: Some(encoder_name.to_string()),
            backend_supported: true,
            backend_available: true,
            message: format!(
                "FFmpeg encoder {} responded successfully. The {} backend looks available.",
                encoder_name, payload.backend
            ),
            warnings,
        },
        Err(error) => MediaBackendProbeResponse {
            ffmpeg_available: true,
            ffmpeg_version_line,
            backend,
            encoder_name: Some(encoder_name.to_string()),
            backend_supported: true,
            backend_available: false,
            message: format!(
                "FFmpeg found encoder {}, but the backend probe failed: {}",
                encoder_name, error
            ),
            warnings,
        },
    }
}

async fn diagnose_tool(
    spec: ToolSpec,
    runtime_os: &str,
    supported: bool,
    current_value: Option<String>,
) -> ExternalToolDiagnosticItem {
    if !supported {
        return ExternalToolDiagnosticItem {
            tool_id: spec.tool_id.to_string(),
            group: spec.group.to_string(),
            display_name: spec.display_name.to_string(),
            config_key: spec.config_key.to_string(),
            status_code: "unsupported".to_string(),
            supported: false,
            available: false,
            current_value,
            current_value_works: false,
            resolved_path: None,
            suggested_value: None,
            version_line: None,
            suggestion_source: "unsupported".to_string(),
            candidates: Vec::new(),
            warnings: Vec::new(),
            message: format!(
                "{} is not supported on this runtime platform ({})",
                spec.display_name, runtime_os
            ),
            recommendation:
                "This feature should stay disabled on Android and iOS because external desktop binaries are unavailable."
                    .to_string(),
        };
    }

    let mut candidates = Vec::new();
    if let Some(value) = current_value.as_deref() {
        push_unique(&mut candidates, value);
    }

    for alias in tool_aliases(spec.tool_id, runtime_os) {
        for located in locate_executable_candidates(alias) {
            push_unique(&mut candidates, &located);
        }
    }

    for common_path in common_install_paths(spec.tool_id, runtime_os) {
        if is_executable_candidate(common_path.as_path()) {
            push_unique(&mut candidates, &normalize_candidate(&common_path));
        }
    }

    let mut last_error = None;
    let mut resolved_path = None;
    let mut current_value_works = false;
    let mut suggestion_source = "not_found".to_string();
    let mut available = false;
    let mut version_line = None;
    let mut warnings = Vec::new();

    for candidate in &candidates {
        match probe_executable(candidate, spec.probe_args).await {
            Ok(probe) => {
                available = true;
                resolved_path = Some(resolve_candidate_path(candidate));
                current_value_works = current_value.as_deref() == Some(candidate.as_str());
                version_line = probe.version_line;
                suggestion_source = if current_value_works {
                    "configured".to_string()
                } else {
                    "detected".to_string()
                };
                break;
            }
            Err(err) => {
                last_error = Some(err);
            }
        }
    }

    if available {
        if candidates.len() > 1 {
            warnings.push(format!(
                "Multiple executable candidates were found ({}). Autofill the explicit absolute path to avoid PATH drift.",
                candidates.len()
            ));
        }

        if spec.tool_id == "imagemagick" && runtime_os == "windows" {
            let current = current_value
                .as_deref()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            let resolved = resolved_path.as_deref().unwrap_or("").to_ascii_lowercase();
            if current == "convert" || resolved.contains(r"\system32\convert.exe") {
                warnings.push(
                    "On Windows, `convert` may resolve to the built-in disk conversion command. Prefer `magick.exe` or the detected absolute ImageMagick path."
                        .to_string(),
                );
            }
        }

        if let Some(version) = version_line.as_deref()
            && !version_looks_expected(spec.tool_id, version)
        {
            warnings.push(format!(
                "The command started successfully, but the version banner looked unexpected: {}",
                version
            ));
        }
    }

    let suggested_value = resolved_path.clone();
    let status_code = if !available {
        if current_value.is_some() {
            "configured_invalid"
        } else {
            "not_found"
        }
    } else if warnings.is_empty() {
        "ok"
    } else {
        "ok_with_warning"
    };

    let message = if available {
        let path = resolved_path
            .clone()
            .unwrap_or_else(|| "unknown".to_string());
        if warnings.is_empty() {
            format!("{} is available at {}", spec.display_name, path)
        } else {
            format!(
                "{} is available at {}, but there are follow-up checks to review.",
                spec.display_name, path
            )
        }
    } else if let Some(value) = current_value.as_deref() {
        format!(
            "{} could not be started from configured value {}{}",
            spec.display_name,
            value,
            last_error
                .as_deref()
                .map(|err| format!(": {}", err))
                .unwrap_or_default()
        )
    } else {
        format!(
            "{} was not detected in PATH or common install locations{}",
            spec.display_name,
            last_error
                .as_deref()
                .map(|err| format!(": {}", err))
                .unwrap_or_default()
        )
    };

    let recommendation = if available {
        if spec.tool_id == "imagemagick" && runtime_os == "windows" {
            "Prefer `magick.exe` or the detected absolute path on Windows. This avoids conflicts with the built-in `convert` command and makes startup diagnostics more deterministic."
                .to_string()
        } else if warnings
            .iter()
            .any(|warning| warning.contains("unexpected"))
        {
            "Verify the binary version manually before enabling the dependent feature in production. The command responds, but the banner does not clearly match the expected tool."
                .to_string()
        } else if warnings
            .iter()
            .any(|warning| warning.contains("Multiple executable candidates"))
        {
            "Multiple binaries were found. Use autofill to pin the exact absolute path that should be used at runtime."
                .to_string()
        } else {
            match suggestion_source.as_str() {
            "configured" => {
                "Current value already works. You can keep it, or autofill the absolute path for a more explicit configuration."
                    .to_string()
            }
            _ => {
                "Use autofill to write the detected absolute path, which is more stable than relying on PATH lookup."
                    .to_string()
            }
        }
        }
    } else if matches!(spec.tool_id, "imagemagick" | "vips") {
        "Install the package first, then rerun diagnosis. Image and PDF thumbnails need libvips or ImageMagick available."
            .to_string()
    } else if spec.tool_id == "7z" {
        "Install 7-Zip or p7zip to unlock 7z formats, archive browsing, and stronger compression support."
            .to_string()
    } else {
        "Install the desktop dependency and rerun diagnosis, then use autofill to populate the config field."
            .to_string()
    };

    ExternalToolDiagnosticItem {
        tool_id: spec.tool_id.to_string(),
        group: spec.group.to_string(),
        display_name: spec.display_name.to_string(),
        config_key: spec.config_key.to_string(),
        status_code: status_code.to_string(),
        supported: true,
        available,
        current_value,
        current_value_works,
        resolved_path: resolved_path.clone(),
        suggested_value,
        version_line,
        suggestion_source,
        candidates,
        warnings,
        message,
        recommendation,
    }
}

async fn probe_executable(exe: &str, args: &[&str]) -> Result<ProbeSuccess, String> {
    let exe = exe.trim();
    if exe.is_empty() {
        return Err("executable path is empty".to_string());
    }
    let mut cmd = tokio::process::Command::new(exe);
    cmd.args(args);
    let out = tokio::time::timeout(std::time::Duration::from_secs(3), cmd.output()).await;
    match out {
        Err(_) => Err(format!("probe timeout: {} {:?}", exe, args)),
        Ok(Err(err)) => Err(format!("failed to start: {} ({})", exe, err)),
        Ok(Ok(output)) => {
            if output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let stdout = String::from_utf8_lossy(&output.stdout);
                let version_line = stdout
                    .lines()
                    .chain(stderr.lines())
                    .map(str::trim)
                    .find(|line| !line.is_empty())
                    .map(|line| line.to_string());
                Ok(ProbeSuccess { version_line })
            } else {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let stdout = String::from_utf8_lossy(&output.stdout);
                let msg = stderr
                    .lines()
                    .chain(stdout.lines())
                    .map(str::trim)
                    .find(|line| !line.is_empty())
                    .unwrap_or("process exited with non-zero status");
                Err(msg.to_string())
            }
        }
    }
}

fn version_looks_expected(tool_id: &str, line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    match tool_id {
        "ffmpeg" => lower.contains("ffmpeg"),
        "vips" => lower.contains("vips"),
        "imagemagick" => lower.contains("imagemagick") || lower.contains("magick"),
        "libreoffice" => lower.contains("libreoffice") || lower.contains("soffice"),
        "latexmk" => lower.contains("latexmk"),
        "blender" => lower.contains("blender"),
        "7z" => lower.contains("7-zip") || lower.contains("7zip") || lower.contains("p7zip"),
        _ => true,
    }
}

fn normalize_backend_name(backend: &str) -> String {
    backend.trim().to_ascii_lowercase()
}

fn backend_encoder_name(backend: &str) -> Option<&'static str> {
    match normalize_backend_name(backend).as_str() {
        "none" => Some("libx264"),
        "vaapi" => Some("h264_vaapi"),
        "qsv" => Some("h264_qsv"),
        "nvenc" => Some("h264_nvenc"),
        "videotoolbox" => Some("h264_videotoolbox"),
        "amf" => Some("h264_amf"),
        _ => None,
    }
}

async fn run_media_backend_probe(
    ffmpeg_path: &str,
    backend: &str,
    device: Option<&str>,
    encoder_name: &str,
) -> Result<(), String> {
    let mut args = vec![
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-f".to_string(),
        "lavfi".to_string(),
        "-i".to_string(),
        "color=c=black:s=128x128:d=0.2:r=1".to_string(),
        "-frames:v".to_string(),
        "1".to_string(),
        "-an".to_string(),
    ];
    match backend {
        "vaapi" => {
            let device = device.ok_or_else(|| "VAAPI device path is required".to_string())?;
            args.extend([
                "-vaapi_device".to_string(),
                device.to_string(),
                "-vf".to_string(),
                "format=nv12,hwupload".to_string(),
            ]);
        }
        "qsv" => {
            if let Some(device) = device {
                args.extend(["-qsv_device".to_string(), device.to_string()]);
            }
            args.extend(["-vf".to_string(), "format=nv12,hwupload".to_string()]);
        }
        _ => {}
    }
    args.extend([
        "-c:v".to_string(),
        encoder_name.to_string(),
        "-f".to_string(),
        "null".to_string(),
        "-".to_string(),
    ]);
    let arg_refs = args.iter().map(String::as_str).collect::<Vec<_>>();
    capture_command_output(ffmpeg_path, &arg_refs, std::time::Duration::from_secs(8))
        .await
        .map(|_| ())
}

async fn capture_command_output(
    exe: &str,
    args: &[&str],
    timeout: std::time::Duration,
) -> Result<String, String> {
    let exe = exe.trim();
    if exe.is_empty() {
        return Err("executable path is empty".to_string());
    }
    let mut cmd = tokio::process::Command::new(exe);
    cmd.args(args);
    let out = tokio::time::timeout(timeout, cmd.output()).await;
    match out {
        Err(_) => Err(format!("probe timeout: {} {:?}", exe, args)),
        Ok(Err(err)) => Err(format!("failed to start: {} ({})", exe, err)),
        Ok(Ok(output)) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            let merged = [stdout.as_ref(), stderr.as_ref()].join("\n");
            if output.status.success() {
                Ok(merged)
            } else {
                let message = stderr
                    .lines()
                    .chain(stdout.lines())
                    .map(str::trim)
                    .find(|line| !line.is_empty())
                    .unwrap_or("process exited with non-zero status");
                Err(message.to_string())
            }
        }
    }
}

fn normalized_runtime_os() -> String {
    match std::env::consts::OS {
        "macos" | "darwin" => "macos",
        "windows" => "windows",
        "freebsd" => "freebsd",
        "android" => "android",
        "ios" => "ios",
        other => other,
    }
    .to_string()
}

fn tool_aliases(tool_id: &str, runtime_os: &str) -> &'static [&'static str] {
    match (tool_id, runtime_os) {
        ("imagemagick", "windows") => &["magick", "convert"],
        ("imagemagick", _) => &["convert", "magick"],
        ("libreoffice", "windows") => &["soffice.exe", "soffice.com", "soffice"],
        ("libreoffice", _) => &["soffice", "libreoffice"],
        ("latexmk", "windows") => &["latexmk.exe", "latexmk"],
        ("latexmk", _) => &["latexmk"],
        ("blender", "windows") => &["blender.exe", "blender"],
        ("blender", _) => &["blender"],
        ("7z", "windows") => &["7z.exe", "7z"],
        ("7z", _) => &["7z", "7zz", "7za"],
        ("vips", "windows") => &["vips.exe", "vips"],
        ("ffmpeg", "windows") => &["ffmpeg.exe", "ffmpeg"],
        ("ffmpeg", _) => &["ffmpeg"],
        ("vips", _) => &["vips"],
        _ => &[],
    }
}

fn common_install_paths(tool_id: &str, runtime_os: &str) -> Vec<PathBuf> {
    match (tool_id, runtime_os) {
        ("ffmpeg", "windows") => vec![
            PathBuf::from(r"C:\ffmpeg\bin\ffmpeg.exe"),
            PathBuf::from(r"C:\Program Files\ffmpeg\bin\ffmpeg.exe"),
            PathBuf::from(r"C:\Program Files (x86)\ffmpeg\bin\ffmpeg.exe"),
        ],
        ("imagemagick", "windows") => vec![
            PathBuf::from(r"C:\Program Files\ImageMagick-7.1.1-Q16-HDRI\magick.exe"),
            PathBuf::from(r"C:\Program Files\ImageMagick-7.1.1-Q16\magick.exe"),
            PathBuf::from(r"C:\Program Files\ImageMagick-7.0.11-Q16\magick.exe"),
            PathBuf::from(r"C:\Program Files\ImageMagick-7.1.1-Q16-HDRI\convert.exe"),
            PathBuf::from(r"C:\Program Files\ImageMagick-7.1.1-Q16\convert.exe"),
        ],
        ("libreoffice", "windows") => vec![
            PathBuf::from(r"C:\Program Files\LibreOffice\program\soffice.exe"),
            PathBuf::from(r"C:\Program Files (x86)\LibreOffice\program\soffice.exe"),
        ],
        ("latexmk", "windows") => vec![
            PathBuf::from(r"C:\texlive\2024\bin\windows\latexmk.exe"),
            PathBuf::from(r"C:\texlive\2023\bin\windows\latexmk.exe"),
            PathBuf::from(r"C:\Program Files\MiKTeX\miktex\bin\x64\latexmk.exe"),
        ],
        ("blender", "windows") => vec![
            PathBuf::from(r"C:\Program Files\Blender Foundation\Blender 4.1\blender.exe"),
            PathBuf::from(r"C:\Program Files\Blender Foundation\Blender 4.0\blender.exe"),
            PathBuf::from(r"C:\Program Files\Blender Foundation\Blender 3.6\blender.exe"),
        ],
        ("vips", "windows") => vec![
            PathBuf::from(r"C:\Program Files\vips-dev\bin\vips.exe"),
            PathBuf::from(r"C:\vips-dev\bin\vips.exe"),
        ],
        ("7z", "windows") => vec![
            PathBuf::from(r"C:\Program Files\7-Zip\7z.exe"),
            PathBuf::from(r"C:\Program Files (x86)\7-Zip\7z.exe"),
        ],
        ("ffmpeg", "macos") => vec![
            PathBuf::from("/opt/homebrew/bin/ffmpeg"),
            PathBuf::from("/usr/local/bin/ffmpeg"),
        ],
        ("imagemagick", "macos") => vec![
            PathBuf::from("/opt/homebrew/bin/magick"),
            PathBuf::from("/opt/homebrew/bin/convert"),
            PathBuf::from("/usr/local/bin/magick"),
            PathBuf::from("/usr/local/bin/convert"),
        ],
        ("libreoffice", "macos") => vec![
            PathBuf::from("/Applications/LibreOffice.app/Contents/MacOS/soffice"),
            PathBuf::from("/Applications/LibreOffice.app/Contents/program/soffice"),
            PathBuf::from("/opt/homebrew/bin/soffice"),
            PathBuf::from("/usr/local/bin/soffice"),
        ],
        ("latexmk", "macos") => vec![
            PathBuf::from("/Library/TeX/texbin/latexmk"),
            PathBuf::from("/opt/homebrew/bin/latexmk"),
            PathBuf::from("/usr/local/bin/latexmk"),
        ],
        ("blender", "macos") => vec![
            PathBuf::from("/Applications/Blender.app/Contents/MacOS/Blender"),
            PathBuf::from("/opt/homebrew/bin/blender"),
            PathBuf::from("/usr/local/bin/blender"),
        ],
        ("vips", "macos") => vec![
            PathBuf::from("/opt/homebrew/bin/vips"),
            PathBuf::from("/usr/local/bin/vips"),
        ],
        ("7z", "macos") => vec![
            PathBuf::from("/opt/homebrew/bin/7z"),
            PathBuf::from("/opt/homebrew/bin/7zz"),
            PathBuf::from("/usr/local/bin/7z"),
            PathBuf::from("/usr/local/bin/7zz"),
        ],
        ("ffmpeg", _) => vec![
            PathBuf::from("/usr/bin/ffmpeg"),
            PathBuf::from("/usr/local/bin/ffmpeg"),
            PathBuf::from("/snap/bin/ffmpeg"),
        ],
        ("imagemagick", _) => vec![
            PathBuf::from("/usr/bin/convert"),
            PathBuf::from("/usr/bin/magick"),
            PathBuf::from("/usr/local/bin/convert"),
            PathBuf::from("/usr/local/bin/magick"),
        ],
        ("libreoffice", _) => vec![
            PathBuf::from("/usr/bin/soffice"),
            PathBuf::from("/usr/local/bin/soffice"),
            PathBuf::from("/snap/bin/libreoffice"),
            PathBuf::from("/snap/bin/soffice"),
        ],
        ("latexmk", _) => vec![
            PathBuf::from("/usr/bin/latexmk"),
            PathBuf::from("/usr/local/bin/latexmk"),
            PathBuf::from("/Library/TeX/texbin/latexmk"),
        ],
        ("blender", _) => vec![
            PathBuf::from("/usr/bin/blender"),
            PathBuf::from("/usr/local/bin/blender"),
            PathBuf::from("/snap/bin/blender"),
        ],
        ("vips", _) => vec![
            PathBuf::from("/usr/bin/vips"),
            PathBuf::from("/usr/local/bin/vips"),
        ],
        ("7z", _) => vec![
            PathBuf::from("/usr/bin/7z"),
            PathBuf::from("/usr/local/bin/7z"),
            PathBuf::from("/usr/bin/7zz"),
            PathBuf::from("/usr/local/bin/7zz"),
            PathBuf::from("/usr/bin/7za"),
            PathBuf::from("/usr/local/bin/7za"),
        ],
        _ => Vec::new(),
    }
}

fn locate_executable_candidates(command: &str) -> Vec<String> {
    if command.trim().is_empty() {
        return Vec::new();
    }

    let path = Path::new(command);
    if path.is_absolute() || command.contains(std::path::MAIN_SEPARATOR) || command.contains('/') {
        return if is_executable_candidate(path) {
            vec![normalize_candidate(path)]
        } else {
            Vec::new()
        };
    }

    let Some(path_os) = std::env::var_os("PATH") else {
        return Vec::new();
    };

    let mut output = Vec::new();
    for dir in std::env::split_paths(&path_os) {
        for candidate in expand_command_candidates(&dir, command) {
            if is_executable_candidate(candidate.as_path()) {
                push_unique(&mut output, &normalize_candidate(&candidate));
            }
        }
    }
    output
}

fn resolve_current_value(command: &str) -> Option<String> {
    let command = command.trim();
    if command.is_empty() {
        return None;
    }
    let path = Path::new(command);
    if path.is_absolute() || command.contains(std::path::MAIN_SEPARATOR) || command.contains('/') {
        return Some(normalize_candidate(path));
    }
    locate_executable_candidates(command).into_iter().next()
}

fn expand_command_candidates(dir: &Path, command: &str) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    candidates.push(dir.join(command));

    if cfg!(windows) {
        let pathext: Vec<OsString> = std::env::var_os("PATHEXT")
            .map(|value| {
                value
                    .to_string_lossy()
                    .split(';')
                    .filter(|item| !item.trim().is_empty())
                    .map(OsString::from)
                    .collect()
            })
            .unwrap_or_else(|| {
                vec![
                    OsString::from(".EXE"),
                    OsString::from(".CMD"),
                    OsString::from(".BAT"),
                ]
            });

        let command_lower = command.to_ascii_lowercase();
        let has_known_ext = pathext
            .iter()
            .any(|ext| command_lower.ends_with(&ext.to_string_lossy().to_ascii_lowercase()));
        if !has_known_ext {
            for ext in pathext {
                let mut with_ext = command.to_string();
                with_ext.push_str(&ext.to_string_lossy());
                candidates.push(dir.join(with_ext));
            }
        }
    }

    candidates
}

fn is_executable_candidate(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }

    #[cfg(not(unix))]
    {
        true
    }
}

fn resolve_candidate_path(candidate: &str) -> String {
    let path = Path::new(candidate);
    if (path.is_absolute()
        || candidate.contains(std::path::MAIN_SEPARATOR)
        || candidate.contains('/'))
        && let Ok(canonical) = std::fs::canonicalize(path)
    {
        return yh_config_infra::utils::path_to_string(&canonical);
    }

    locate_executable_candidates(candidate)
        .into_iter()
        .next()
        .unwrap_or_else(|| candidate.to_string())
}

fn normalize_candidate(path: &Path) -> String {
    match std::fs::canonicalize(path) {
        Ok(canonical) => yh_config_infra::utils::path_to_string(&canonical),
        Err(_) => yh_config_infra::utils::path_to_string(path),
    }
}

fn push_unique(values: &mut Vec<String>, value: &str) {
    if !values.iter().any(|existing| existing == value) {
        values.push(value.to_string());
    }
}
