use crate::auth::ForwardedUser;
use base64::Engine;
use reqwest::Client;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct HostBridge {
    client: Client,
    pub host_api_base_url: String,
    pub host_api_token: String,
    pub plugin_id: String,
}

#[derive(Debug, Clone, Deserialize)]
struct HostResp<T> {
    data: T,
}

#[derive(Debug, Clone, Deserialize)]
struct HostSqliteEnsureResponse {
    dsn: String,
}

#[derive(Debug, Clone, Deserialize)]
struct HostPluginConfigEnsureResponse {
    config_file: String,
}

#[derive(Debug, Clone, Deserialize)]
struct HostIdentityResponse {
    user_id: String,
    username: Option<String>,
    role_id: i16,
}

#[derive(Debug, Clone, Serialize)]
struct HostNavItemUpsertRequest<'a> {
    plugin_id: &'a str,
    item_key: &'a str,
    label: &'a str,
    route: &'a str,
    icon: &'a str,
    visibility: &'a str,
    sort_order: i32,
}

#[derive(Debug, Clone, Serialize)]
struct HostSqliteEnsureRequest<'a> {
    plugin_id: &'a str,
    database_name: &'a str,
}

#[derive(Debug, Clone, Serialize)]
struct HostPluginConfigEnsureRequest<'a> {
    plugin_id: &'a str,
    file_name: &'a str,
}

#[derive(Debug, Clone, Serialize)]
struct HostNotificationSendRequest {
    title: String,
    content: String,
    msg_type: String,
    level: String,
    recipient_ids: Vec<String>,
    extra_data: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize)]
struct HostVfsWriteBytesRequest<'a> {
    logical_path: &'a str,
    content_base64: String,
}

#[derive(Debug, Clone, Serialize)]
struct HostTaskUpsertRequest<'a> {
    plugin_id: &'a str,
    task_key: &'a str,
    mode: &'a str,
    status: &'a str,
    cron: Option<String>,
    last_error: Option<String>,
}

impl HostBridge {
    pub fn from_env() -> Self {
        Self {
            client: Client::new(),
            host_api_base_url: std::env::var("FILEUNI_PLUGIN_HOST_API_BASE_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:19000/api/v1/plugin-host".to_string()),
            host_api_token: std::env::var("FILEUNI_PLUGIN_HOST_API_TOKEN").unwrap_or_default(),
            plugin_id: std::env::var("FILEUNI_PLUGIN_ID")
                .unwrap_or_else(|_| "com.fileuni.email-manager".to_string()),
        }
    }

    async fn post_json<TReq, TResp>(&self, path: &str, body: &TReq) -> Result<TResp, String>
    where
        TReq: Serialize + ?Sized,
        TResp: for<'de> Deserialize<'de>,
    {
        let url = format!(
            "{}/{}",
            self.host_api_base_url.trim_end_matches('/'),
            path.trim_start_matches('/')
        );
        let response = self
            .client
            .post(url)
            .header("Authorization", format!("Bearer {}", self.host_api_token))
            .json(body)
            .send()
            .await
            .map_err(|error| format!("host request failed: {}", error))?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            if status == reqwest::StatusCode::FORBIDDEN {
                return Err(format!(
                    "Permission denied. The plugin does not have the required permission for this operation. \
                    Please check plugin.json and ensure the necessary permissions are declared. Details: {}",
                    body
                ));
            }
            return Err(format!("host request returned {}: {}", status, body));
        }
        response
            .json::<HostResp<TResp>>()
            .await
            .map(|value| value.data)
            .map_err(|error| format!("host response decode failed: {}", error))
    }

    pub async fn ensure_sqlite_dsn(&self, database_name: &str) -> Result<String, String> {
        let payload = HostSqliteEnsureRequest {
            plugin_id: &self.plugin_id,
            database_name,
        };
        let response: HostSqliteEnsureResponse =
            self.post_json("db/sqlite/ensure", &payload).await?;
        Ok(response.dsn)
    }

    pub async fn ensure_config_file(&self, file_name: &str) -> Result<String, String> {
        let payload = HostPluginConfigEnsureRequest {
            plugin_id: &self.plugin_id,
            file_name,
        };
        let response: HostPluginConfigEnsureResponse =
            self.post_json("config/ensure", &payload).await?;
        Ok(response.config_file)
    }

    pub async fn register_nav_item(&self) -> Result<(), String> {
        let payload = HostNavItemUpsertRequest {
            plugin_id: &self.plugin_id,
            item_key: "main",
            label: "Email",
            route: "/",
            icon: "Mail",
            visibility: "user",
            sort_order: 120,
        };
        let _: serde_json::Value = self.post_json("nav/upsert", &payload).await?;
        Ok(())
    }

    pub async fn upsert_task_status(
        &self,
        task_key: &str,
        status: &str,
        cron: Option<String>,
        last_error: Option<String>,
    ) -> Result<(), String> {
        let payload = HostTaskUpsertRequest {
            plugin_id: &self.plugin_id,
            task_key,
            mode: "internal-loop",
            status,
            cron,
            last_error,
        };
        let _: serde_json::Value = self.post_json("tasks/upsert", &payload).await?;
        Ok(())
    }

    pub async fn send_new_mail_notification(
        &self,
        user: &ForwardedUser,
        account_address: &str,
        new_count: usize,
    ) -> Result<(), String> {
        let payload = HostNotificationSendRequest {
            title: format!("New email in {}", account_address),
            content: format!("{} new message(s) were synced.", new_count),
            msg_type: "plugin.email".to_string(),
            level: "info".to_string(),
            recipient_ids: vec![user.user_id.clone()],
            extra_data: Some(serde_json::json!({
                "action": {
                    "target": {
                        "plugin_id": self.plugin_id,
                        "plugin_route": "/"
                    }
                }
            })),
        };
        let _: serde_json::Value = self.post_json("notifications/send", &payload).await?;
        Ok(())
    }

    pub async fn write_vfs_bytes(
        &self,
        logical_path: &str,
        content: &[u8],
        user: &ForwardedUser,
    ) -> Result<(), String> {
        let url = format!(
            "{}/{}",
            self.host_api_base_url.trim_end_matches('/'),
            "vfs/write-bytes"
        );
        let payload = HostVfsWriteBytesRequest {
            logical_path,
            content_base64: base64::engine::general_purpose::STANDARD.encode(content),
        };
        let mut request = self
            .client
            .post(url)
            .header("Authorization", format!("Bearer {}", self.host_api_token))
            .header("X-Plugin-User-ID", user.user_id.as_str())
            .header("X-Plugin-User-Role", user.role_id.to_string())
            .json(&payload);
        if let Some(username) = user.username.as_deref() {
            request = request.header("X-Plugin-User-Name", username);
        }
        let response = request
            .send()
            .await
            .map_err(|error| format!("host vfs write request failed: {}", error))?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            if status == reqwest::StatusCode::FORBIDDEN {
                return Err(format!(
                    "Permission denied. The plugin does not have the required permission for this operation. \
                    Please check plugin.json and ensure the necessary permissions are declared. Details: {}",
                    body
                ));
            }
            return Err(format!("host vfs write returned {}: {}", status, body));
        }
        Ok(())
    }

    pub async fn resolve_user_from_access_token(
        &self,
        access_token: &str,
    ) -> Result<ForwardedUser, String> {
        let url = format!(
            "{}/{}",
            self.host_api_base_url.trim_end_matches('/'),
            "identity"
        );
        let response = self
            .client
            .get(url)
            .header("Authorization", format!("Bearer {}", access_token))
            .send()
            .await
            .map_err(|error| format!("host identity request failed: {}", error))?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            if status == reqwest::StatusCode::FORBIDDEN {
                return Err(format!(
                    "Permission denied. The plugin does not have the required permission for this operation. \
                    Please check plugin.json and ensure the necessary permissions are declared. Details: {}",
                    body
                ));
            }
            return Err(format!("host identity returned {}: {}", status, body));
        }
        let payload = response
            .json::<HostResp<HostIdentityResponse>>()
            .await
            .map_err(|error| format!("host identity decode failed: {}", error))?
            .data;
        Ok(ForwardedUser {
            user_id: payload.user_id,
            username: payload.username,
            role_id: payload.role_id,
        })
    }
}
