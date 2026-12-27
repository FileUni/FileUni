use serde_json::Value;

pub struct DnsProbeConfig {
    pub allow_insecure_tls: bool,
    pub timeout_sec: u64,
}

pub async fn build_http_client(cfg: &DnsProbeConfig) -> Result<reqwest::Client, String> {
    crate::ensure_tls_crypto_provider()?;
    reqwest::Client::builder()
        .danger_accept_invalid_certs(cfg.allow_insecure_tls)
        .timeout(std::time::Duration::from_secs(cfg.timeout_sec))
        .build()
        .map_err(|e| format!("build doh http client failed: {}", e))
}

async fn doh_query(
    client: &reqwest::Client,
    server: &str,
    fqdn: &str,
    rr_type: &str,
) -> Result<Vec<String>, String> {
    let url = reqwest::Url::parse_with_params(server, &[("name", fqdn), ("type", rr_type)])
        .map_err(|e| format!("doh url build failed: {}", e))?;
    let resp = client
        .get(url)
        .header("Accept", "application/dns-json")
        .send()
        .await
        .map_err(|e| format!("doh request failed: {}", e))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("doh returned status {}", status));
    }
    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("doh response parse failed: {}", e))?;
    let mut values = Vec::new();
    if let Some(arr) = body.get("Answer").and_then(|v| v.as_array()) {
        for row in arr {
            let data = row.get("data").and_then(|v| v.as_str()).unwrap_or("");
            let trimmed = data.trim();
            if !trimmed.is_empty() {
                values.push(trimmed.to_string());
            }
        }
    }
    Ok(values)
}

pub async fn resolve_first_success(
    client: &reqwest::Client,
    servers: &[String],
    fqdn: &str,
    rr_type: &str,
) -> Result<(Vec<String>, String), String> {
    let mut last_err = None;
    for s in servers {
        match doh_query(client, s, fqdn, rr_type).await {
            Ok(values) => return Ok((values, s.to_string())),
            Err(e) => last_err = Some(format!("{}: {}", s, e)),
        }
    }
    Err(last_err.unwrap_or_else(|| "no doh server configured".to_string()))
}

pub async fn wait_for_txt_value(
    client: &reqwest::Client,
    servers: &[String],
    fqdn: &str,
    expected: &str,
    wait_sec: u64,
    poll_interval_sec: u64,
) -> Result<bool, String> {
    if servers.is_empty() || wait_sec == 0 {
        return Ok(false);
    }
    let expected_trim = expected.trim().trim_matches('"');
    if expected_trim.is_empty() {
        return Ok(false);
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(wait_sec);
    let interval = std::time::Duration::from_secs(poll_interval_sec.max(1));
    let mut last_err: Option<String> = None;

    while std::time::Instant::now() < deadline {
        for s in servers {
            match doh_query(client, s, fqdn, "TXT").await {
                Ok(values) => {
                    if values
                        .iter()
                        .map(|v| v.trim().trim_matches('"'))
                        .any(|v| v == expected_trim)
                    {
                        return Ok(true);
                    }
                }
                Err(e) => last_err = Some(format!("{}: {}", s, e)),
            }
        }
        tokio::time::sleep(interval).await;
    }
    if let Some(e) = last_err {
        return Err(e);
    }
    Ok(false)
}
