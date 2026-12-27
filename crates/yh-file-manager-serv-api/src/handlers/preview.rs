use axum::{Extension, Json, response::IntoResponse};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::process::Command;
use utoipa::ToSchema;
use yh_api_middlewares::request_context::RequestContext;
use yh_response::{AppError, Resp, error::ErrorCode};
#[derive(Debug, Deserialize, ToSchema)]
pub struct LatexRenderRequest {
    pub path: String,
    pub content: String,
}
#[derive(Debug, Serialize, ToSchema)]
pub struct LatexRenderResponse {
    pub content_base64: String,
    pub content_type: String,
    pub log: Option<String>,
}
fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}
fn build_latex_source(content: &str) -> String {
    let mut packages: Vec<&str> = Vec::new();
    let has_ctex = content
        .lines()
        .any(|line| line.trim_start().starts_with("\\documentclass") && line.contains("ctex"))
        || content.contains("\\usepackage{ctex");
    if !has_ctex && contains_cjk(content) {
        packages.push("ctex");
    }
    if !content.contains("\\usepackage{amsmath}") && content.contains("\\text") {
        packages.push("amsmath");
    }
    if packages.is_empty() {
        return content.to_string();
    }
    if let Some(idx) = content
        .lines()
        .position(|line| line.trim_start().starts_with("\\documentclass"))
    {
        let mut out = String::new();
        for (line_idx, line) in content.lines().enumerate() {
            out.push_str(line);
            out.push('\n');
            if line_idx == idx {
                for pkg in &packages {
                    out.push_str("\\usepackage{");
                    out.push_str(pkg);
                    out.push_str("}\n");
                }
            }
        }
        return out;
    }
    let mut out = String::from("\\documentclass{article}\n");
    for pkg in &packages {
        out.push_str("\\usepackage{");
        out.push_str(pkg);
        out.push_str("}\n");
    }
    out.push_str("\\begin{document}\n");
    out.push_str(content);
    if !content.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("\\end{document}\n");
    out
}

use yh_external_process_manager::TaskPriority;
#[utoipa::path(
    post,
    path = "/api/v1/file/preview/latex",
    request_body = LatexRenderRequest,
    responses(
        (status = 200, description = "LaTeX rendered successfully", body = LatexRenderResponse),
        (status = 400, description = "Invalid request or render failed", body = Resp),
        (status = 401, description = "Unauthorized", body = Resp),
    ),
    security(("jwt" = [])),
    tag = "File Manager Preview"
)]
pub async fn preview_latex(
    Extension(ctx): Extension<RequestContext>,
    Json(req): Json<LatexRenderRequest>,
) -> Result<impl IntoResponse, AppError> {
    let req_id = ctx.request_id.to_owned();
    let cip = ctx.client_ip.to_owned();
    let user_id = ctx
        .user_info
        .as_ref()
        .map(|u| u.user_id.as_ref())
        .ok_or_else(|| {
            AppError::new(
                ErrorCode::Unauthorized,
                "user info missing",
                req_id.to_owned(),
                cip.to_owned(),
            )
        })?;
    let config_manager = crate::config::get_file_manager_config_manager().ok_or_else(|| {
        AppError::new(
            ErrorCode::FeatureDisabled,
            "config manager missing",
            req_id.to_owned(),
            cip.to_owned(),
        )
    })?;
    let config_arc = config_manager.get_config_arc();
    let read = config_arc.read().await;
    let latex_cfg = read.file_manager_api.get_latex_preview();
    if !latex_cfg.is_enable_latexmk() {
        return Err(AppError::new(
            ErrorCode::FeatureDisabled,
            "latexmk is disabled in configuration",
            req_id,
            cip,
        ));
    }
    let temp_manager = yh_config_infra::config_require_manager!(
        yh_filemanager_vfs_storage_hub::utils::get_global_temp_manager().await,
        "vfs_storage_hub"
    );
    let (temp_dir, _guard) = temp_manager
        .create_user_temp_dir(user_id, "latex")
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::IntegrationServiceUnavailable,
                e.to_string(),
                req_id.to_owned(),
                cip.to_owned(),
            )
        })?;
    let latexmk_path = latex_cfg.get_latexmk_path().to_string();
    let timeout_secs = latex_cfg.get_latexmk_timeout_secs();
    let max_input_size = latex_cfg.get_max_input_size_mb() * 1024 * 1024;
    let max_output_size_mb = latex_cfg.get_max_output_size_mb();
    let max_output_size = max_output_size_mb * 1024 * 1024;
    let allow_shell_escape = latex_cfg.is_allow_shell_escape();
    if req.content.len() as u64 > max_input_size {
        return Err(AppError::new(
            ErrorCode::BadRequest,
            "Latex source exceeds size limit",
            req_id,
            cip,
        ));
    }
    let content = build_latex_source(&req.content);
    let manager = yh_config_infra::config_require_manager!(
        yh_external_process_manager::get_global_manager(),
        "external_process_manager"
    );
    let render_result = manager
        .run_with_permit(TaskPriority::High, || async move {
            let input_path = temp_dir.join("main.tex");
            tokio::fs::write(&input_path, content.as_bytes())
                .await
                .map_err(|e| anyhow::anyhow!(e))?;
            let job_name = "rs_preview";
            let output_pdf = temp_dir.join(format!("{}.pdf", job_name));
            let mut cmd = Command::new(&latexmk_path);
            cmd.current_dir(&temp_dir)
                .arg("-pdf")
                .arg("-xelatex")
                .arg("-interaction=nonstopmode")
                .arg("-halt-on-error")
                .arg("-file-line-error")
                .arg(format!("-jobname={}", job_name))
                .arg(format!("-outdir={}", temp_dir.display()))
                .arg(format!("-auxdir={}", temp_dir.display()))
                .arg("main.tex");
            if allow_shell_escape {
                cmd.arg("-shell-escape");
            } else {
                cmd.arg("-no-shell-escape");
            }
            let output = tokio::time::timeout(Duration::from_secs(timeout_secs), cmd.output())
                .await
                .map_err(|_| anyhow::anyhow!("Latex render timeout"))??;
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let stdout = String::from_utf8_lossy(&output.stdout);
                let msg = format!(
                    "Latex render failed. Stdout: {}. Stderr: {}",
                    stdout, stderr
                );
                return Err(anyhow::anyhow!(msg));
            }
            let meta = tokio::fs::metadata(&output_pdf)
                .await
                .map_err(|e| anyhow::anyhow!(e))?;
            if meta.len() > max_output_size {
                return Err(anyhow::anyhow!("Latex output exceeds size limit"));
            }
            let bytes = tokio::fs::read(&output_pdf)
                .await
                .map_err(|e| anyhow::anyhow!(e))?;
            Ok((bytes, String::from_utf8_lossy(&output.stderr).to_string()))
        })
        .await
        .map_err(|e| {
            AppError::new(
                ErrorCode::FileOperationFailed,
                e.to_string(),
                req_id.to_owned(),
                cip.to_owned(),
            )
        })?;
    let (pdf_bytes, log) = render_result;
    let base64_pdf = base64::engine::general_purpose::STANDARD.encode(pdf_bytes);
    let resp = LatexRenderResponse {
        content_base64: base64_pdf,
        content_type: "application/pdf".to_string(),
        log: if log.trim().is_empty() {
            None
        } else {
            Some(log)
        },
    };
    let data = serde_json::to_value(resp).map_err(|e| {
        AppError::new(
            ErrorCode::SerializationFailed,
            e.to_string(),
            req_id.to_owned(),
            cip.to_owned(),
        )
    })?;
    Ok(Json(Resp::ok(req_id, cip, data)).into_response())
}
