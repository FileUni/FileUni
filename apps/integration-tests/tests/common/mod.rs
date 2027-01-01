#![allow(dead_code)]

use std::fs::{File, OpenOptions};
use std::io::Read;
use std::net::TcpListener;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Output;
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use bytes::Bytes;
use fileuni_lib::{apply_settings_center, reset_admin_by_username};
use futures::stream::BoxStream;
use reqwest::{Client, Method, Response, StatusCode};
use sea_orm::{ConnectionTrait, Database, DbBackend, Statement};
use serde_json::{Value, json};
use tempfile::TempDir;

pub const ADMIN_USERNAME: &str = "admin";

pub fn frontend_password_digest(password: &str) -> String {
    yh_user_center::password_policy::derive_frontend_password_digest(password)
}
pub const INITIAL_ADMIN_PASSWORD: &str = "Admin12345!";
pub const UPDATED_ADMIN_PASSWORD: &str = "Admin12345!updated";
pub const FALLBACK_ADMIN_PASSWORD: &str = "admin888";
pub const WEBDAV_MOUNT_PATH: &str = "/dav";
pub const S3_BUCKET_NAME: &str = "user-data";

const TEST_SFTP_HOST_KEY: &str = "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQAAAAAAAAABAAAAMwAAAAtzc2gtZW\nQyNTUxOQAAACChNEgRM882AJQo/HlmdrY/oHXJTCLWIVbvEcsAPDhnZQAAAJDWBZPt1gWT\n7QAAAAtzc2gtZWQyNTUxOQAAACChNEgRM882AJQo/HlmdrY/oHXJTCLWIVbvEcsAPDhnZQ\nAAAECPSECdnoVK4oDBLn0sJp8J/A7xu1WxJjEj9yh0WKIAE6E0SBEzzzYAlCj8eWZ2tj+g\ndclMItYhVu8RywA8OGdlAAAAC3lAdGhpbmtib29rAQI=\n-----END OPENSSH PRIVATE KEY-----";

const STARTUP_TIMEOUT: Duration = Duration::from_secs(90);
static FILEUNI_TEST_BINARY_CACHE: OnceLock<Result<PathBuf, String>> = OnceLock::new();
static FILEUNI_CLI_BINARY_CACHE: OnceLock<Result<PathBuf, String>> = OnceLock::new();

#[derive(Clone, Copy)]
enum TestScenario {
    WebApi,
    UserLifecycle,
    FeatureModules,
    WebDav,
    Sftp,
    Ftp,
    S3,
}

#[derive(Clone)]
pub struct TestServerOptions {
    scenario: TestScenario,
    default_quota_bytes: i64,
    wal_min_size_bytes: u64,
    upload_max_file_size: u64,
    client_timeout_secs: u64,
    low_resource_mode: bool,
    enable_webdav_override: Option<bool>,
    enable_feature_modules_override: Option<bool>,
    enable_file_compress: bool,
    extra_storage_backends: Vec<Value>,
}

impl Default for TestServerOptions {
    fn default() -> Self {
        Self {
            scenario: TestScenario::WebApi,
            default_quota_bytes: 1_073_741_824,
            wal_min_size_bytes: 1_024,
            upload_max_file_size: 1_024,
            client_timeout_secs: 30,
            low_resource_mode: false,
            enable_webdav_override: None,
            enable_feature_modules_override: None,
            enable_file_compress: false,
            extra_storage_backends: Vec::new(),
        }
    }
}

impl TestServerOptions {
    pub fn web_api() -> Self {
        Self::default()
    }

    pub fn feature_modules() -> Self {
        Self {
            scenario: TestScenario::FeatureModules,
            ..Self::default()
        }
    }

    pub fn webdav() -> Self {
        Self {
            scenario: TestScenario::WebDav,
            ..Self::default()
        }
    }

    pub fn web_api_and_webdav() -> Self {
        Self::webdav()
    }

    pub fn with_default_quota_bytes(mut self, default_quota_bytes: i64) -> Self {
        self.default_quota_bytes = default_quota_bytes;
        self
    }

    pub fn with_wal_min_size_bytes(mut self, wal_min_size_bytes: u64) -> Self {
        self.wal_min_size_bytes = wal_min_size_bytes;
        self
    }

    pub fn with_upload_max_file_size(mut self, upload_max_file_size: u64) -> Self {
        self.upload_max_file_size = upload_max_file_size;
        self
    }

    pub fn with_client_timeout_secs(mut self, client_timeout_secs: u64) -> Self {
        self.client_timeout_secs = client_timeout_secs;
        self
    }

    pub fn with_low_resource_mode(mut self) -> Self {
        self.low_resource_mode = true;
        self
    }

    pub fn with_enable_webdav(mut self, enabled: bool) -> Self {
        self.enable_webdav_override = Some(enabled);
        self
    }

    pub fn with_enable_file_compress(mut self, enabled: bool) -> Self {
        self.enable_file_compress = enabled;
        self
    }

    pub fn with_extra_storage_backends(mut self, backends: Vec<Value>) -> Self {
        self.extra_storage_backends = backends;
        self
    }

    pub fn with_enable_feature_modules(mut self, enabled: bool) -> Self {
        self.enable_feature_modules_override = Some(enabled);
        self
    }
}

#[derive(Clone, Copy, Default)]
struct TestPorts {
    http_port: u16,
    sftp_port: Option<u16>,
    ftp_port: Option<u16>,
    ftp_passive_ports: Option<(u16, u16)>,
    s3_port: Option<u16>,
}

#[derive(Clone, Copy, Default)]
enum TestDbBackend {
    #[default]
    Sqlite,
    Postgres,
}

#[derive(Clone, Copy, Default)]
enum TestKvBackend {
    #[default]
    DashMap,
    Database,
    Redis,
    Valkey,
    KeyDB,
}

#[derive(Default)]
struct BackendSelection {
    db_backend: TestDbBackend,
    kv_backend: TestKvBackend,
    postgres_dsn: Option<String>,
    redis_url: Option<String>,
}

#[derive(Clone, Default)]
struct EffectiveBackendConfig {
    db_backend: TestDbBackend,
    kv_backend: TestKvBackend,
    postgres_dsn: Option<String>,
    redis_url: Option<String>,
}

pub struct TestServer {
    _workspace: TempDir,
    runtime_dir: PathBuf,
    base_url: String,
    client: Client,
    child: Child,
    fileuni_binary: PathBuf,
    stdout_log_path: PathBuf,
    stderr_log_path: PathBuf,
    sftp_port: Option<u16>,
    ftp_port: Option<u16>,
    s3_port: Option<u16>,
    effective_backend: EffectiveBackendConfig,
}

pub async fn apply_test_runtime_config(
    runtime_dir: &Path,
    options: TestServerOptions,
) -> Result<(), String> {
    yh_rust_crypto::install_default_provider()
        .map_err(|e| format!("failed to install rustls crypto provider for tests: {e}"))?;

    std::fs::create_dir_all(runtime_dir).map_err(|e| {
        format!(
            "failed to create runtime dir '{}': {e}",
            runtime_dir.display()
        )
    })?;

    let backend = build_effective_backend_config(runtime_dir)?;
    ensure_postgres_test_database(&backend).await?;
    reset_external_test_backends(&backend).await?;

    let ports = allocate_test_ports(options.scenario)?;
    let config = build_test_config(runtime_dir, ports, options.scenario, options, &backend)?;
    let config_path = runtime_dir.join("config.yml");
    let config_path_str = config_path.to_string_lossy().to_string();

    apply_settings_center(&config_path_str, &config, INITIAL_ADMIN_PASSWORD)
        .await
        .map_err(|e| format!("failed to apply integration-test config: {e:?}"))?;
    let install_lock_path = runtime_dir.join("install.lock");
    tokio::fs::write(&install_lock_path, b"completed\n")
        .await
        .map_err(|e| {
            format!(
                "failed to write integration-test install.lock '{}': {e}",
                install_lock_path.display()
            )
        })?;
    reset_admin_by_username(&config_path_str, ADMIN_USERNAME, INITIAL_ADMIN_PASSWORD)
        .await
        .map_err(|e| format!("failed to enforce integration-test admin password: {e}"))?;

    yh_captcha_code::config::update_captcha_code_cached_key()
        .await
        .map_err(|e| format!("failed to update captcha cached key for tests: {e}"))
}

pub fn resolve_fileuni_binary_path() -> Result<PathBuf, String> {
    resolve_fileuni_binary()
}

pub fn resolve_fileuni_cli_binary_path() -> Result<PathBuf, String> {
    resolve_fileuni_cli_binary()
}

pub fn run_fileuni_command(args: &[&str]) -> Result<Output, String> {
    run_fileuni_command_with_envs(args, &[])
}

pub fn run_fileuni_command_with_envs(
    args: &[&str],
    envs: &[(&str, &str)],
) -> Result<Output, String> {
    let binary = resolve_fileuni_cli_binary()?;
    let mut command = Command::new(&binary);
    command.args(args).env("FILEUNI_DEV_SYNC_OPENAPI", "0");
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().map_err(|e| {
        format!(
            "failed to run fileuni command '{}' from '{}': {e}",
            args.join(" "),
            binary.display()
        )
    })
}

impl TestServer {
    pub async fn start() -> Result<Self, String> {
        Self::start_with_options(TestServerOptions::default()).await
    }

    pub async fn start_with_options(options: TestServerOptions) -> Result<Self, String> {
        Self::start_with_scenario(options.scenario, options).await
    }

    pub async fn start_with_default_quota_bytes(default_quota_bytes: i64) -> Result<Self, String> {
        Self::start_with_options(
            TestServerOptions::default().with_default_quota_bytes(default_quota_bytes),
        )
        .await
    }

    pub async fn start_with_forced_wal() -> Result<Self, String> {
        Self::start_with_options(TestServerOptions::default().with_wal_min_size_bytes(1)).await
    }

    pub async fn start_webdav() -> Result<Self, String> {
        Self::start_with_scenario(
            TestScenario::WebDav,
            TestServerOptions {
                scenario: TestScenario::WebDav,
                ..TestServerOptions::default()
            },
        )
        .await
    }

    pub async fn start_web_api_and_webdav() -> Result<Self, String> {
        Self::start_with_options(TestServerOptions::web_api_and_webdav()).await
    }

    pub async fn start_user_lifecycle() -> Result<Self, String> {
        Self::start_with_scenario(
            TestScenario::UserLifecycle,
            TestServerOptions {
                scenario: TestScenario::UserLifecycle,
                ..TestServerOptions::default()
            },
        )
        .await
    }

    pub async fn start_feature_modules() -> Result<Self, String> {
        Self::start_with_options(TestServerOptions::feature_modules()).await
    }

    pub async fn start_sftp() -> Result<Self, String> {
        Self::start_with_scenario(
            TestScenario::Sftp,
            TestServerOptions {
                scenario: TestScenario::Sftp,
                ..TestServerOptions::default()
            },
        )
        .await
    }

    pub async fn start_ftp() -> Result<Self, String> {
        Self::start_with_scenario(
            TestScenario::Ftp,
            TestServerOptions {
                scenario: TestScenario::Ftp,
                ..TestServerOptions::default()
            },
        )
        .await
    }

    pub async fn start_s3() -> Result<Self, String> {
        Self::start_with_scenario(
            TestScenario::S3,
            TestServerOptions {
                scenario: TestScenario::S3,
                ..TestServerOptions::default()
            },
        )
        .await
    }

    async fn start_with_scenario(
        scenario: TestScenario,
        options: TestServerOptions,
    ) -> Result<Self, String> {
        yh_rust_crypto::install_default_provider()
            .map_err(|e| format!("failed to install rustls crypto provider for tests: {e}"))?;

        let workspace =
            tempfile::tempdir().map_err(|e| format!("failed to create temp dir: {e}"))?;
        let runtime_dir = workspace.path().join("runtime");
        std::fs::create_dir_all(&runtime_dir).map_err(|e| {
            format!(
                "failed to create runtime dir '{}': {e}",
                runtime_dir.display()
            )
        })?;

        let effective_backend = build_effective_backend_config(&runtime_dir)?;
        ensure_postgres_test_database(&effective_backend).await?;
        let ports = allocate_test_ports(scenario)?;
        reset_external_test_backends(&effective_backend).await?;
        let config = build_test_config(&runtime_dir, ports, scenario, options.clone(), &effective_backend)?;
        let config_path = runtime_dir.join("config.yml");
        let config_path_str = config_path.to_string_lossy().to_string();

        apply_settings_center(&config_path_str, &config, INITIAL_ADMIN_PASSWORD)
            .await
            .map_err(|e| format!("failed to apply integration-test config: {e:?}"))?;
        let install_lock_path = runtime_dir.join("install.lock");
        tokio::fs::write(&install_lock_path, b"completed\n")
            .await
            .map_err(|e| {
                format!(
                    "failed to write integration-test install.lock '{}': {e}",
                    install_lock_path.display()
                )
            })?;
        reset_admin_by_username(&config_path_str, ADMIN_USERNAME, INITIAL_ADMIN_PASSWORD)
            .await
            .map_err(|e| format!("failed to enforce integration-test admin password: {e}"))?;

        yh_captcha_code::config::update_captcha_code_cached_key()
            .await
            .map_err(|e| format!("failed to update captcha cached key for tests: {e}"))?;

        let stdout_log_path = runtime_dir.join("server.stdout.log");
        let stderr_log_path = runtime_dir.join("server.stderr.log");
        File::create(&stdout_log_path).map_err(|e| {
            format!(
                "failed to create stdout log file '{}': {e}",
                stdout_log_path.display()
            )
        })?;
        File::create(&stderr_log_path).map_err(|e| {
            format!(
                "failed to create stderr log file '{}': {e}",
                stderr_log_path.display()
            )
        })?;

        let runtime_dir_str = runtime_dir.to_string_lossy().to_string();
        let fileuni_binary = resolve_fileuni_binary()?;
        let mut child = spawn_fileuni_process(
            &fileuni_binary,
            &runtime_dir_str,
            &stdout_log_path,
            &stderr_log_path,
        )?;

        let client = Client::builder()
            .timeout(Duration::from_secs(options.client_timeout_secs))
            .build()
            .map_err(|e| format!("failed to build reqwest client: {e}"))?;
        let base_url = format!("http://127.0.0.1:{}", ports.http_port);

        wait_until_ready(
            &client,
            &base_url,
            &mut child,
            &stdout_log_path,
            &stderr_log_path,
        )
        .await?;

        if let Some(port) = ports.sftp_port {
            wait_until_tcp_port(port, &mut child, &stdout_log_path, &stderr_log_path).await?;
        }
        if let Some(port) = ports.ftp_port {
            wait_until_tcp_port(port, &mut child, &stdout_log_path, &stderr_log_path).await?;
        }
        if let Some(port) = ports.s3_port {
            wait_until_tcp_port(port, &mut child, &stdout_log_path, &stderr_log_path).await?;
        }

        Ok(Self {
            _workspace: workspace,
            runtime_dir,
            base_url,
            client,
            child,
            fileuni_binary,
            stdout_log_path,
            stderr_log_path,
            sftp_port: ports.sftp_port,
            ftp_port: ports.ftp_port,
            s3_port: ports.s3_port,
            effective_backend,
        })
    }

    pub fn runtime_dir(&self) -> &Path {
        &self.runtime_dir
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub async fn resolve_admin_password(&self, password: &str) -> Result<String, String> {
        self.login(password)
            .await
            .map(|client| client.password().to_string())
    }

    pub fn sftp_port(&self) -> Option<u16> {
        self.sftp_port
    }

    pub fn ftp_port(&self) -> Option<u16> {
        self.ftp_port
    }

    pub fn s3_port(&self) -> Option<u16> {
        self.s3_port
    }

    pub fn postgres_dsn(&self) -> Option<&str> {
        self.effective_backend.postgres_dsn.as_deref()
    }

    pub fn server_logs(&self) -> String {
        format!(
            "stdout:\n{}\nstderr:\n{}",
            read_text_file(&self.stdout_log_path),
            read_text_file(&self.stderr_log_path)
        )
    }

    pub async fn restart(&mut self) -> Result<(), String> {
        if let Ok(None) = self.child.try_wait() {
            interrupt_process(&mut self.child, "fileuni before restart")?;
        }

        let runtime_dir_str = self.runtime_dir.to_string_lossy().to_string();
        self.child = spawn_fileuni_process(
            &self.fileuni_binary,
            &runtime_dir_str,
            &self.stdout_log_path,
            &self.stderr_log_path,
        )?;

        wait_until_ready(
            &self.client,
            &self.base_url,
            &mut self.child,
            &self.stdout_log_path,
            &self.stderr_log_path,
        )
        .await?;

        Ok(())
    }

    pub async fn restart_with_runtime_snapshot(&mut self) -> Result<(), String> {
        let snapshot_dir = tempfile::tempdir()
            .map_err(|e| format!("failed to create runtime snapshot dir: {e}"))?;
        let snapshot_files = [
            "config.yml",
            "integration-test.db",
            "integration-test.db-wal",
            "integration-test.db-shm",
        ];

        for file_name in snapshot_files {
            let source = self.runtime_dir.join(file_name);
            let destination = snapshot_dir.path().join(file_name);
            if source.exists() {
                std::fs::copy(&source, &destination).map_err(|e| {
                    format!(
                        "failed to snapshot runtime file '{}' to '{}': {e}",
                        source.display(),
                        destination.display()
                    )
                })?;
            }
        }

        if let Ok(None) = self.child.try_wait() {
            interrupt_process(&mut self.child, "fileuni before snapshot restart")?;
        }

        std::fs::create_dir_all(&self.runtime_dir).map_err(|e| {
            format!(
                "failed to recreate runtime dir '{}' before snapshot restore: {e}",
                self.runtime_dir.display()
            )
        })?;

        for file_name in snapshot_files {
            let source = snapshot_dir.path().join(file_name);
            let destination = self.runtime_dir.join(file_name);
            if !source.exists() {
                continue;
            }

            let should_restore = match std::fs::metadata(&destination) {
                Ok(metadata) => metadata.len() == 0,
                Err(_) => true,
            };
            if should_restore {
                std::fs::copy(&source, &destination).map_err(|e| {
                    format!(
                        "failed to restore runtime snapshot '{}' to '{}': {e}",
                        source.display(),
                        destination.display()
                    )
                })?;
            }
        }

        let runtime_dir_str = self.runtime_dir.to_string_lossy().to_string();
        self.child = spawn_fileuni_process(
            &self.fileuni_binary,
            &runtime_dir_str,
            &self.stdout_log_path,
            &self.stderr_log_path,
        )?;

        wait_until_ready(
            &self.client,
            &self.base_url,
            &mut self.child,
            &self.stdout_log_path,
            &self.stderr_log_path,
        )
        .await?;

        Ok(())
    }

    pub fn kill(&mut self) -> Result<(), String> {
        if let Ok(None) = self.child.try_wait() {
            self.child
                .kill()
                .map_err(|e| format!("failed to kill fileuni process: {e}"))?;
            self.child
                .wait()
                .map_err(|e| format!("failed to wait for fileuni process: {e}"))?;
        }
        Ok(())
    }

    pub async fn login(&self, password: &str) -> Result<AuthenticatedClient, String> {
        match self.login_with_identifier(ADMIN_USERNAME, password).await {
            Ok(client) => Ok(client),
            Err(error)
                if password != FALLBACK_ADMIN_PASSWORD && error.contains("INVALID_CREDENTIALS") =>
            {
                self.login_with_identifier(ADMIN_USERNAME, FALLBACK_ADMIN_PASSWORD)
                    .await
                    .map_err(|fallback_error| {
                        format!(
                            "admin login failed with configured and default passwords; primary: {error}; fallback: {fallback_error}"
                        )
                    })
            }
            Err(error) => Err(error),
        }
    }

    pub async fn login_with_identifier(
        &self,
        identifier: &str,
        password: &str,
    ) -> Result<AuthenticatedClient, String> {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut last_error = String::new();

        loop {
            let response = self.login_raw_with_identifier(identifier, password).await?;
            match expect_success_data(response).await {
                Ok(data) => {
                    return build_authenticated_client(
                        &self.base_url,
                        &self.client,
                        identifier,
                        password,
                        data,
                    );
                }
                Err(error)
                    if error.contains("INVALID_CREDENTIALS") && Instant::now() < deadline =>
                {
                    last_error = error;
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
                Err(error) => {
                    if !last_error.is_empty() {
                        return Err(format!(
                            "login failed after retry window for '{identifier}': {error}; last transient error: {last_error}"
                        ));
                    }
                    return Err(error);
                }
            }
        }
    }

    pub async fn login_raw_with_identifier(
        &self,
        identifier: &str,
        password: &str,
    ) -> Result<Response, String> {
        self.client
            .post(self.url("/api/v1/users/public/login"))
            .json(&json!({
                "username_or_email_or_phone_or_uid": identifier,
                "password": frontend_password_digest(password),
            }))
            .send()
            .await
            .map_err(|e| format!("login request failed: {e}"))
    }

    pub async fn register_user(&self, username: &str, password: &str) -> Result<Value, String> {
        let response = self
            .client
            .post(self.url("/api/v1/users/public/register"))
            .json(&json!({
                "username": username,
                "password": frontend_password_digest(password),
            }))
            .send()
            .await
            .map_err(|e| format!("register request failed: {e}"))?;
        expect_success_data(response).await
    }

    pub async fn register_user_raw(
        &self,
        username: &str,
        password: &str,
    ) -> Result<Response, String> {
        self.register_user_raw_simple(username, password).await
    }

    pub async fn login_raw(&self, password: &str) -> Result<Response, String> {
        self.login_raw_with_identifier(ADMIN_USERNAME, password)
            .await
    }

    pub async fn login_raw_with_username(
        &self,
        username: &str,
        password: &str,
    ) -> Result<Response, String> {
        self.login_raw_with_identifier(username, password).await
    }

    pub async fn register_user_raw_with_body(&self, body: Value) -> Result<Response, String> {
        self.client
            .post(self.url("/api/v1/users/public/register"))
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("register request failed: {e}"))
    }

    pub async fn register_user_raw_simple(
        &self,
        username: &str,
        password: &str,
    ) -> Result<Response, String> {
        self.client
            .post(self.url("/api/v1/users/public/register"))
            .json(&json!({
                "username": username,
                "password": frontend_password_digest(password),
            }))
            .send()
            .await
            .map_err(|e| format!("register request failed: {e}"))
    }

    pub async fn refresh_token(&self, refresh_token: &str) -> Result<Value, String> {
        let response = self
            .client
            .post(self.url("/api/v1/users/public/refresh-token"))
            .json(&json!({
                "refresh_token": refresh_token,
            }))
            .send()
            .await
            .map_err(|e| format!("refresh-token request failed: {e}"))?;
        expect_success_data(response).await
    }

    pub async fn client_request_json(&self, path: &str, body: Value) -> Result<Value, String> {
        let response = self
            .client
            .post(self.url(path))
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("public POST {path} failed: {e}"))?;
        expect_success_data(response).await
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }
}

async fn reset_external_test_backends(backend: &EffectiveBackendConfig) -> Result<(), String> {
    if matches!(
        backend.kv_backend,
        TestKvBackend::Redis | TestKvBackend::Valkey | TestKvBackend::KeyDB
    ) {
        let redis_url = backend
            .redis_url
            .as_deref()
            .ok_or_else(|| "missing redis url for backend reset".to_string())?;
        let client = redis::Client::open(redis_url)
            .map_err(|e| format!("failed to create redis test client for reset: {e}"))?;
        let mut connection = client
            .get_multiplexed_async_connection()
            .await
            .map_err(|e| format!("failed to connect redis test backend for reset: {e}"))?;
        redis::cmd("FLUSHDB")
            .query_async::<()>(&mut connection)
            .await
            .map_err(|e| format!("failed to flush redis test backend for reset: {e}"))?;
    }

    Ok(())
}

fn build_effective_backend_config(runtime_dir: &Path) -> Result<EffectiveBackendConfig, String> {
    let backend = read_backend_selection()?;
    let postgres_dsn = match backend.db_backend {
        TestDbBackend::Postgres => Some(derive_isolated_postgres_dsn(
            runtime_dir,
            backend
                .postgres_dsn
                .as_deref()
                .ok_or_else(|| "missing postgres dsn for test config".to_string())?,
        )?),
        TestDbBackend::Sqlite => None,
    };

    Ok(EffectiveBackendConfig {
        db_backend: backend.db_backend,
        kv_backend: backend.kv_backend,
        postgres_dsn,
        redis_url: backend.redis_url,
    })
}

async fn ensure_postgres_test_database(backend: &EffectiveBackendConfig) -> Result<(), String> {
    if !matches!(backend.db_backend, TestDbBackend::Postgres) {
        return Ok(());
    }

    let postgres_dsn = backend
        .postgres_dsn
        .as_deref()
        .ok_or_else(|| "missing effective postgres dsn for test database setup".to_string())?;
    let db_name = extract_postgres_db_name(postgres_dsn)?;
    let admin_dsn = to_postgres_admin_dsn(postgres_dsn)?;
    let db = Database::connect(&admin_dsn)
        .await
        .map_err(|e| format!("failed to connect postgres admin database for test setup: {e}"))?;

    db.execute(Statement::from_string(
        DbBackend::Postgres,
        format!(
            "DROP DATABASE IF EXISTS \"{}\" WITH (FORCE)",
            db_name.replace('"', "\"\"")
        ),
    ))
    .await
    .map_err(|e| format!("failed to drop isolated postgres test database '{db_name}': {e}"))?;
    db.execute(Statement::from_string(
        DbBackend::Postgres,
        format!("CREATE DATABASE \"{}\"", db_name.replace('"', "\"\"")),
    ))
    .await
    .map_err(|e| format!("failed to create isolated postgres test database '{db_name}': {e}"))?;

    Ok(())
}

fn extract_postgres_db_name(postgres_dsn: &str) -> Result<String, String> {
    let db_url = reqwest::Url::parse(postgres_dsn)
        .map_err(|e| format!("failed to parse postgres dsn: {e}"))?;
    db_url
        .path_segments()
        .and_then(|mut segments| segments.rfind(|segment| !segment.is_empty()))
        .map(ToOwned::to_owned)
        .ok_or_else(|| format!("postgres dsn does not include a database name: {postgres_dsn}"))
}

fn to_postgres_admin_dsn(postgres_dsn: &str) -> Result<String, String> {
    let mut db_url = reqwest::Url::parse(postgres_dsn)
        .map_err(|e| format!("failed to parse postgres dsn for admin connection: {e}"))?;
    db_url
        .path_segments_mut()
        .map_err(|_| format!("postgres dsn cannot be used as a base URL: {postgres_dsn}"))?
        .clear()
        .push("postgres");
    Ok(db_url.to_string())
}

fn derive_isolated_postgres_dsn(runtime_dir: &Path, postgres_dsn: &str) -> Result<String, String> {
    let mut db_url = reqwest::Url::parse(postgres_dsn)
        .map_err(|e| format!("failed to parse postgres dsn for isolated test db: {e}"))?;
    let digest = uuid::Uuid::new_v5(
        &uuid::Uuid::NAMESPACE_URL,
        runtime_dir.to_string_lossy().as_bytes(),
    )
    .simple()
    .to_string();
    let db_name = format!("fileuni_test_{}", &digest[..12]);
    db_url
        .path_segments_mut()
        .map_err(|_| format!("postgres dsn cannot be used as a base URL: {postgres_dsn}"))?
        .clear()
        .push(&db_name);
    Ok(db_url.to_string())
}

impl Drop for TestServer {
    fn drop(&mut self) {
        if let Ok(None) = self.child.try_wait() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

pub fn test_postgres_dsn_for_runtime(runtime_dir: &Path) -> Result<Option<String>, String> {
    let backend = build_effective_backend_config(runtime_dir)?;
    Ok(backend.postgres_dsn)
}

#[derive(Clone)]
pub struct AuthenticatedClient {
    base_url: String,
    client: Client,
    identifier: String,
    password: String,
    access_token: String,
    refresh_token: String,
    user_id: String,
}

impl AuthenticatedClient {
    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    pub fn refresh_token(&self) -> &str {
        &self.refresh_token
    }

    pub fn password(&self) -> &str {
        &self.password
    }

    async fn send_with_reauth<F>(
        &self,
        method: Method,
        path: &str,
        build: F,
    ) -> Result<Response, String>
    where
        F: Fn(&str) -> reqwest::RequestBuilder,
    {
        let response = build(&self.access_token)
            .send()
            .await
            .map_err(|e| format!("authenticated request failed for {} {}: {e}", method, path))?;
        if response.status() != StatusCode::UNAUTHORIZED {
            return Ok(response);
        }

        let renewed = self.reauthenticate().await?;
        let retry_response = build(&renewed).send().await.map_err(|e| {
            format!(
                "authenticated retry request failed for {} {}: {e}",
                method, path
            )
        })?;
        if retry_response.status() == StatusCode::UNAUTHORIZED {
            let body = retry_response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read body>".to_string());
            return Err(format!(
                "authenticated request remained unauthorized after reauth for {} {}: {}",
                method, path, body
            ));
        }
        Ok(retry_response)
    }

    async fn reauthenticate(&self) -> Result<String, String> {
        let response = self
            .client
            .post(self.url("/api/v1/users/public/login"))
            .json(&json!({
                "username_or_email_or_phone_or_uid": self.identifier,
                "password": frontend_password_digest(&self.password),
            }))
            .send()
            .await
            .map_err(|e| format!("reauthentication request failed: {e}"))?;
        let data = expect_success_data(response).await?;
        data.get("tokens")
            .and_then(Value::as_object)
            .and_then(|tokens| tokens.get("access_token"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .ok_or_else(|| format!("reauthentication response missing access_token: {data}"))
    }

    fn request_with_token(
        &self,
        method: Method,
        path: &str,
        access_token: &str,
    ) -> reqwest::RequestBuilder {
        self.client
            .request(method, self.url(path))
            .bearer_auth(access_token)
    }

    pub async fn get_json(&self, path: &str) -> Result<Value, String> {
        let response = self
            .send_with_reauth(Method::GET, path, |access_token| {
                self.request_with_token(Method::GET, path, access_token)
            })
            .await
            .map_err(|e| format!("GET {path} failed: {e}"))?;
        expect_success_data(response).await
    }

    pub async fn get_raw(&self, path: &str) -> Result<Response, String> {
        self.send_with_reauth(Method::GET, path, |access_token| {
            self.request_with_token(Method::GET, path, access_token)
        })
        .await
        .map_err(|e| format!("GET {path} failed: {e}"))
    }

    pub async fn post_raw(&self, path: &str, body: Value) -> Result<Response, String> {
        self.send_with_reauth(Method::POST, path, |access_token| {
            self.request_with_token(Method::POST, path, access_token)
                .json(&body)
        })
        .await
        .map_err(|e| format!("POST {path} failed: {e}"))
    }

    pub async fn get_json_with_query(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<Value, String> {
        let response = self
            .send_with_reauth(Method::GET, path, |access_token| {
                self.request_with_token(Method::GET, path, access_token)
                    .query(query)
            })
            .await
            .map_err(|e| format!("GET {path} failed: {e}"))?;
        expect_success_data(response).await
    }

    pub async fn get_raw_with_query(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<Response, String> {
        self.send_with_reauth(Method::GET, path, |access_token| {
            self.request_with_token(Method::GET, path, access_token)
                .query(query)
        })
        .await
        .map_err(|e| format!("GET {path} failed: {e}"))
    }

    pub async fn post_json(&self, path: &str, body: Value) -> Result<Value, String> {
        let response = self
            .send_with_reauth(Method::POST, path, |access_token| {
                self.request_with_token(Method::POST, path, access_token)
                    .json(&body)
            })
            .await
            .map_err(|e| format!("POST {path} failed: {e}"))?;
        expect_success_data(response).await
    }

    pub async fn put_json(&self, path: &str, body: Value) -> Result<Value, String> {
        let response = self
            .send_with_reauth(Method::PUT, path, |access_token| {
                self.request_with_token(Method::PUT, path, access_token)
                    .json(&body)
            })
            .await
            .map_err(|e| format!("PUT {path} failed: {e}"))?;
        expect_success_data(response).await
    }

    pub async fn patch_json(&self, path: &str, body: Value) -> Result<Value, String> {
        let response = self
            .send_with_reauth(Method::PATCH, path, |access_token| {
                self.request_with_token(Method::PATCH, path, access_token)
                    .json(&body)
            })
            .await
            .map_err(|e| format!("PATCH {path} failed: {e}"))?;
        expect_success_data(response).await
    }

    pub async fn delete_json(&self, path: &str, body: Value) -> Result<Value, String> {
        let response = self
            .send_with_reauth(Method::DELETE, path, |access_token| {
                self.request_with_token(Method::DELETE, path, access_token)
                    .json(&body)
            })
            .await
            .map_err(|e| format!("DELETE {path} failed: {e}"))?;
        expect_success_data(response).await
    }

    pub async fn delete_raw(&self, path: &str, body: Value) -> Result<Response, String> {
        self.send_with_reauth(Method::DELETE, path, |access_token| {
            self.request_with_token(Method::DELETE, path, access_token)
                .json(&body)
        })
        .await
        .map_err(|e| format!("DELETE {path} failed: {e}"))
    }

    pub async fn post_json_raw(&self, path: &str, body: Value) -> Result<Response, String> {
        self.send_with_reauth(Method::POST, path, |access_token| {
            self.request_with_token(Method::POST, path, access_token)
                .json(&body)
        })
        .await
        .map_err(|e| format!("POST {path} failed: {e}"))
    }

    pub async fn upload_raw(&self, logical_path: &str, bytes: Vec<u8>) -> Result<Value, String> {
        let response = self
            .send_with_reauth(Method::POST, "/api/v1/file/upload-raw", |access_token| {
                self.request_with_token(Method::POST, "/api/v1/file/upload-raw", access_token)
                    .query(&[("path", logical_path)])
                    .body(bytes.clone())
            })
            .await
            .map_err(|e| format!("raw upload for '{logical_path}' failed: {e}"))?;
        expect_success_data(response).await
    }

    pub async fn upload_raw_stream(
        &self,
        logical_path: &str,
        content_length: u64,
        stream: BoxStream<'static, Result<Bytes, std::io::Error>>,
    ) -> Result<Value, String> {
        let response = self
            .request(Method::POST, "/api/v1/file/upload-raw")
            .query(&[("path", logical_path)])
            .header(reqwest::header::CONTENT_LENGTH, content_length)
            .body(reqwest::Body::wrap_stream(stream))
            .send()
            .await
            .map_err(|e| format!("stream upload for '{logical_path}' failed: {e}"))?;
        expect_success_data(response).await
    }

    pub async fn upload_raw_stream_raw(
        &self,
        logical_path: &str,
        content_length: u64,
        stream: BoxStream<'static, Result<Bytes, std::io::Error>>,
    ) -> Result<Response, String> {
        self.request(Method::POST, "/api/v1/file/upload-raw")
            .query(&[("path", logical_path)])
            .header(reqwest::header::CONTENT_LENGTH, content_length)
            .body(reqwest::Body::wrap_stream(stream))
            .send()
            .await
            .map_err(|e| format!("stream upload for '{logical_path}' failed: {e}"))
    }

    pub async fn issue_download_token(&self, logical_path: &str) -> Result<String, String> {
        let data = self
            .get_json_with_query(
                "/api/v1/file/get-file-download-token",
                &[("path", logical_path)],
            )
            .await?;
        data.get("token")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .ok_or_else(|| format!("download token response missing token: {data}"))
    }

    pub async fn download_file(&self, logical_path: &str) -> Result<Vec<u8>, String> {
        let token = self.issue_download_token(logical_path).await?;
        let response = self
            .client
            .get(self.url("/api/v1/file/get-content"))
            .query(&[("file_download_token", token.as_str())])
            .send()
            .await
            .map_err(|e| format!("file download for '{logical_path}' failed: {e}"))?;
        let status = response.status();
        if !status.is_success() {
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read body>".to_string());
            return Err(format!(
                "file download for '{logical_path}' returned {status}: {body}"
            ));
        }
        response
            .bytes()
            .await
            .map(|body| body.to_vec())
            .map_err(|e| format!("failed to read downloaded content: {e}"))
    }

    pub async fn download_file_range(
        &self,
        logical_path: &str,
        start: u64,
        end: u64,
    ) -> Result<Vec<u8>, String> {
        let token = self.issue_download_token(logical_path).await?;
        let response = self
            .client
            .get(self.url("/api/v1/file/get-content"))
            .query(&[("file_download_token", token.as_str())])
            .header(reqwest::header::RANGE, format!("bytes={start}-{end}"))
            .send()
            .await
            .map_err(|e| format!("range download for '{logical_path}' failed: {e}"))?;
        let status = response.status();
        if !(status == StatusCode::PARTIAL_CONTENT || status == StatusCode::OK) {
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read body>".to_string());
            return Err(format!(
                "range download for '{logical_path}' returned {status}: {body}"
            ));
        }
        response
            .bytes()
            .await
            .map(|body| body.to_vec())
            .map_err(|e| format!("failed to read ranged content: {e}"))
    }

    fn request(&self, method: Method, path: &str) -> reqwest::RequestBuilder {
        self.request_with_token(method, path, &self.access_token)
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }
}

pub async fn expect_success_data(response: Response) -> Result<Value, String> {
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| format!("failed to read response body: {e}"))?;
    let parsed = parse_json_body(&body)?;

    if !status.is_success() {
        return Err(format!(
            "expected success HTTP status but got {status}: {parsed}"
        ));
    }
    if parsed.get("success").and_then(Value::as_bool) != Some(true) {
        return Err(format!("expected API success body but got: {parsed}"));
    }

    Ok(parsed.get("data").cloned().unwrap_or(Value::Null))
}

pub async fn expect_error(
    response: Response,
    expected_status: StatusCode,
    expected_biz_code: &str,
) -> Result<Value, String> {
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| format!("failed to read response body: {e}"))?;
    let parsed = parse_json_body(&body)?;

    if status != expected_status {
        return Err(format!(
            "expected HTTP status {expected_status} but got {status}: {parsed}"
        ));
    }
    if parsed.get("success").and_then(Value::as_bool) != Some(false) {
        return Err(format!("expected API error body but got: {parsed}"));
    }
    let actual_biz_code = parsed
        .get("biz_code")
        .and_then(Value::as_str)
        .unwrap_or("<missing>");
    if actual_biz_code != expected_biz_code {
        return Err(format!(
            "expected biz_code {expected_biz_code} but got {actual_biz_code}: {parsed}"
        ));
    }

    Ok(parsed)
}

fn build_authenticated_client(
    base_url: &str,
    client: &Client,
    identifier: &str,
    password: &str,
    data: Value,
) -> Result<AuthenticatedClient, String> {
    let user = data
        .get("user")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("login response missing user payload: {data}"))?;
    let tokens = data
        .get("tokens")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("login response missing tokens payload: {data}"))?;
    let user_id = user
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("login response missing user.id: {data}"))?
        .to_string();
    let access_token = tokens
        .get("access_token")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("login response missing access_token: {data}"))?
        .to_string();
    let refresh_token = tokens
        .get("refresh_token")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("login response missing refresh_token: {data}"))?
        .to_string();

    Ok(AuthenticatedClient {
        base_url: base_url.to_string(),
        client: client.clone(),
        identifier: identifier.to_string(),
        password: password.to_string(),
        access_token,
        refresh_token,
        user_id,
    })
}

fn parse_json_body(body: &str) -> Result<Value, String> {
    serde_json::from_str(body)
        .map_err(|e| format!("failed to parse response JSON: {e}; body={body}"))
}

fn reserve_local_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("failed to reserve local port: {e}"))?;
    listener
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|e| format!("failed to read reserved local port: {e}"))
}

fn reserve_local_port_range(count: usize) -> Result<(u16, u16), String> {
    if count < 2 {
        return Err("port range count must be at least 2".to_string());
    }

    let max_start = u16::MAX.saturating_sub(count as u16);
    for start in 30000u16..max_start {
        let mut listeners = Vec::with_capacity(count);
        let mut ok = true;
        for offset in 0..count {
            let port = start + offset as u16;
            match TcpListener::bind(("127.0.0.1", port)) {
                Ok(listener) => listeners.push(listener),
                Err(_) => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            drop(listeners);
            return Ok((start, start + count as u16));
        }
    }

    Err(format!(
        "failed to reserve contiguous port range of size {count}"
    ))
}

fn allocate_test_ports(scenario: TestScenario) -> Result<TestPorts, String> {
    let mut ports = TestPorts {
        http_port: reserve_local_port()?,
        ..Default::default()
    };

    match scenario {
        TestScenario::Sftp => {
            let mut sftp_port = reserve_local_port()?;
            while sftp_port == ports.http_port {
                sftp_port = reserve_local_port()?;
            }
            ports.sftp_port = Some(sftp_port);
        }
        TestScenario::Ftp => {
            let (range_start, range_end) = reserve_local_port_range(9)?;
            while (range_start..range_end).contains(&ports.http_port) {
                ports.http_port = reserve_local_port()?;
            }
            ports.ftp_port = Some(range_start);
            ports.ftp_passive_ports = Some((range_start + 1, range_end));
        }
        TestScenario::S3 => {
            let mut s3_port = reserve_local_port()?;
            while s3_port == ports.http_port {
                s3_port = reserve_local_port()?;
            }
            ports.s3_port = Some(s3_port);
        }
        TestScenario::WebApi
        | TestScenario::UserLifecycle
        | TestScenario::FeatureModules
        | TestScenario::WebDav => {}
    }

    Ok(ports)
}

fn read_backend_selection() -> Result<BackendSelection, String> {
    let db_backend = match std::env::var("FILEUNI_TEST_DB_BACKEND") {
        Ok(value) => match value.to_ascii_lowercase().as_str() {
            "sqlite" => TestDbBackend::Sqlite,
            "postgres" | "pgsql" => TestDbBackend::Postgres,
            other => return Err(format!("unsupported FILEUNI_TEST_DB_BACKEND: {other}")),
        },
        Err(_) => TestDbBackend::Sqlite,
    };

    let kv_backend = match std::env::var("FILEUNI_TEST_KV_BACKEND") {
        Ok(value) => match value.to_ascii_lowercase().as_str() {
            "dashmap" => TestKvBackend::DashMap,
            "database" | "db" | "sql" => TestKvBackend::Database,
            "redis" => TestKvBackend::Redis,
            "valkey" => TestKvBackend::Valkey,
            "keydb" => TestKvBackend::KeyDB,
            other => return Err(format!("unsupported FILEUNI_TEST_KV_BACKEND: {other}")),
        },
        Err(_) => TestKvBackend::DashMap,
    };

    let postgres_dsn = std::env::var("FILEUNI_TEST_POSTGRES_DSN").ok();
    let redis_url = std::env::var("FILEUNI_TEST_KV_REDIS_URL").ok();

    if matches!(db_backend, TestDbBackend::Postgres) && postgres_dsn.as_deref().is_none() {
        return Err(
            "FILEUNI_TEST_POSTGRES_DSN is required when FILEUNI_TEST_DB_BACKEND=postgres"
                .to_string(),
        );
    }

    if matches!(
        kv_backend,
        TestKvBackend::Redis | TestKvBackend::Valkey | TestKvBackend::KeyDB
    ) && redis_url.as_deref().is_none()
    {
        return Err(
            "FILEUNI_TEST_KV_REDIS_URL is required for redis/valkey/keydb kv backends".to_string(),
        );
    }

    Ok(BackendSelection {
        db_backend,
        kv_backend,
        postgres_dsn,
        redis_url,
    })
}

fn build_test_config(
    runtime_dir: &Path,
    ports: TestPorts,
    scenario: TestScenario,
    options: TestServerOptions,
    backend: &EffectiveBackendConfig,
) -> Result<String, String> {
    let raw = yh_config_aggregator::export_full_example_config();
    if raw.trim_start().starts_with("# Error:") {
        return Err(format!("failed to export example config: {raw}"));
    }

    let mut doc = yh_config_infra::format::parse_config_content(
        &raw,
        yh_config_infra::format::ConfigFormat::Yaml,
    )
    .map_err(|e| format!("failed to parse exported config: {e}"))?;

    doc["vfs_storage_hub"]["group_storage_backends"] = mount_policies_item(options.default_quota_bytes)?;
    if !options.extra_storage_backends.is_empty() {
        let mut backend_names = vec!["local-fs".to_string()];
        if let Some(backends) = doc["vfs_storage_hub"]["storage_backends"].as_array_mut() {
            for backend in &options.extra_storage_backends {
                if let Some(name) = backend["name"].as_str() {
                    backend_names.push(name.to_string());
                }
                backends.push(backend.clone());
            }
        }
        if let Some(groups) = doc["vfs_storage_hub"]["group_storage_backends"].as_array_mut() {
            for group in groups {
                group["backend_names"] = serde_json::json!(backend_names);
            }
        }
    }

    doc["server"]["main_ip"] = serde_json::json!("127.0.0.1");
    doc["server"]["main_port"] = serde_json::json!(i64::from(ports.http_port));

    match backend.db_backend {
        TestDbBackend::Sqlite => {
            doc["database"]["db_type"] = serde_json::json!("sqlite");
            let sqlite_path = runtime_dir.join("integration-test.db");
            let sqlite_dsn = format!("sqlite://{}", sqlite_path.to_string_lossy());
            doc["database"]["sqlite_config"]["database_dsn"] = serde_json::json!(&sqlite_dsn);
        }
        TestDbBackend::Postgres => {
            let postgres_dsn = backend
                .postgres_dsn
                .as_deref()
                .ok_or_else(|| "missing postgres dsn for test config".to_string())?;
            doc["database"]["db_type"] = serde_json::json!("postgres");
            doc["database"]["postgres_config"]["database_dsn"] = serde_json::json!(postgres_dsn);
            doc["database"]["postgres_config"]["statement_timeout_seconds"] = serde_json::json!(30);
            doc["database"]["postgres_config"]["lock_timeout"] = serde_json::json!(10_000);
            doc["database"]["postgres_config"]["pool_size_limit"] = serde_json::json!(true);
            doc["database"]["postgres_config"]["max_connections"] = serde_json::json!(20);
            doc["database"]["postgres_config"]["max_connections_low_memory"] = serde_json::json!(4);
            doc["database"]["postgres_config"]["max_connections_throughput"] = serde_json::json!(50);
            doc["database"]["postgres_config"]["min_connections"] = serde_json::json!(1);
            doc["database"]["postgres_config"]["connect_timeout"] = serde_json::json!(30);
            doc["database"]["postgres_config"]["idle_timeout"] = serde_json::json!(600);
            doc["database"]["postgres_config"]["max_lifetime"] = serde_json::json!(1800);
            doc["database"]["postgres_config"]["tcp_keepalive"] = serde_json::json!(0);
        }
    }

    match backend.kv_backend {
        TestKvBackend::DashMap => {
            doc["fast_kv_storage_hub"]["kv_type"] = serde_json::json!("dashmap");
        }
        TestKvBackend::Database => {
            doc["fast_kv_storage_hub"]["kv_type"] = serde_json::json!("database");
        }
        TestKvBackend::Redis => {
            doc["fast_kv_storage_hub"]["kv_type"] = serde_json::json!("redis");
            doc["fast_kv_storage_hub"]["redis_url"] = serde_json::json!(
                backend
                    .redis_url
                    .as_deref()
                    .ok_or_else(|| "missing redis url for kv backend".to_string())?
            );
        }
        TestKvBackend::Valkey => {
            doc["fast_kv_storage_hub"]["kv_type"] = serde_json::json!("valkey");
            doc["fast_kv_storage_hub"]["redis_url"] = serde_json::json!(
                backend
                    .redis_url
                    .as_deref()
                    .ok_or_else(|| "missing redis url for kv backend".to_string())?
            );
        }
        TestKvBackend::KeyDB => {
            doc["fast_kv_storage_hub"]["kv_type"] = serde_json::json!("keydb");
            doc["fast_kv_storage_hub"]["redis_url"] = serde_json::json!(
                backend
                    .redis_url
                    .as_deref()
                    .ok_or_else(|| "missing redis url for kv backend".to_string())?
            );
        }
    }

    let enable_registration = matches!(scenario, TestScenario::UserLifecycle);
    doc["user_center"]["enable_registration"] = serde_json::json!(enable_registration);
    doc["user_center"]["enable_username_registration"] = serde_json::json!(enable_registration);
    doc["user_center"]["enable_email_registration"] = serde_json::json!(false);
    doc["user_center"]["enable_phone_registration"] = serde_json::json!(false);
    doc["frontend"]["default_login_route"] = serde_json::json!("mod=file-manager&page=files");

    let enable_webdav = options
        .enable_webdav_override
        .unwrap_or(matches!(scenario, TestScenario::WebDav));
    let enable_sftp = matches!(scenario, TestScenario::Sftp);
    let enable_ftp = matches!(scenario, TestScenario::Ftp);
    let enable_s3 = matches!(scenario, TestScenario::S3);
    let enable_feature_modules = options
        .enable_feature_modules_override
        .unwrap_or(matches!(scenario, TestScenario::FeatureModules));
    doc["vfs_storage_hub"]["batch_operation"]["wal_min_size_bytes"] = serde_json::json!(
        i64::try_from(options.wal_min_size_bytes)
            .map_err(|e| format!("failed to convert wal_min_size_bytes to config integer: {e}"))?
    );
    doc["file_manager_api"]["webapi_upload_max_file_size"] =
        serde_json::json!(i64::try_from(options.upload_max_file_size).map_err(|e| {
            format!("failed to convert upload_max_file_size to config integer: {e}")
        })?);


    doc["vfs_storage_hub"]["thumbnail"]["enabled"] = serde_json::json!(false);
    doc["vfs_storage_hub"]["thumbnail"]["cache_mode"] = serde_json::json!("none");
    doc["vfs_storage_hub"]["thumbnail"]["image"]["enabled"] = serde_json::json!(false);
    doc["vfs_storage_hub"]["thumbnail"]["video"]["enabled"] = serde_json::json!(false);
    doc["vfs_storage_hub"]["thumbnail"]["pdf"]["enabled"] = serde_json::json!(false);
    doc["vfs_storage_hub"]["thumbnail"]["office"]["enabled"] = serde_json::json!(false);
    doc["vfs_storage_hub"]["thumbnail"]["text"]["enabled"] = serde_json::json!(false);
    doc["vfs_storage_hub"]["thumbnail"]["model3d"]["enabled"] = serde_json::json!(false);
    doc["vfs_storage_hub"]["media_transcoding"]["enabled"] = serde_json::json!(false);
    doc["vfs_storage_hub"]["media_transcoding"]["video"]["enabled"] = serde_json::json!(false);
    doc["vfs_storage_hub"]["file_compress"]["enable"] = serde_json::json!(options.enable_file_compress);
    if options.enable_file_compress {
        doc["vfs_storage_hub"]["file_compress"]["exe_7zip_path"] = serde_json::json!("7z");
        doc["vfs_storage_hub"]["file_compress"]["default_compression_format"] = serde_json::json!("zip");
        doc["vfs_storage_hub"]["file_compress"]["enable_archive_browser"] = serde_json::json!(true);
        doc["vfs_storage_hub"]["file_compress"]["decompression_formats"] =
            serde_json::json!(["zip", "7z", "tar.gz", "gz"]);
    }

    doc["file_manager_webdav"]["enabled"] = serde_json::json!(enable_webdav);
    doc["file_manager_webdav"]["path"] = serde_json::json!(WEBDAV_MOUNT_PATH);
    doc["file_manager_ftp"]["enabled"] = serde_json::json!(enable_ftp);
    doc["file_manager_sftp"]["enabled"] = serde_json::json!(enable_sftp);
    doc["file_manager_s3"]["enabled"] = serde_json::json!(enable_s3);

    if options.low_resource_mode {
        doc["memory_allocator"]["policy"] = serde_json::json!("auto");
        doc["memory_allocator"]["profile"] = serde_json::json!("low_memory");
        doc["user_center"]["passwd_type"] = serde_json::json!(1);
        doc["user_center"]["passwd_auto_upgrade"] = serde_json::json!(true);
        doc["user_center"]["passwd_argon2_mem"] = serde_json::json!(8192);
        doc["user_center"]["passwd_argon2_t"] = serde_json::json!(2);
        doc["user_center"]["passwd_argon2_p"] = serde_json::json!(1);
        doc["user_center"]["passwd_bcrypt_cost"] = serde_json::json!(8);
        doc["user_center"]["passwd_sha256_iterations"] = serde_json::json!(50000);

        if matches!(backend.db_backend, TestDbBackend::Sqlite) {
            doc["database"]["sqlite_config"]["cache_size"] = serde_json::json!(256);
            doc["database"]["sqlite_config"]["max_connections"] = serde_json::json!(2);
            doc["database"]["sqlite_config"]["max_connections_low_memory"] = serde_json::json!(1);
            doc["database"]["sqlite_config"]["max_connections_throughput"] = serde_json::json!(3);
            doc["database"]["sqlite_config"]["min_connections"] = serde_json::json!(1);
            doc["database"]["sqlite_config"]["connect_timeout"] = serde_json::json!(5);
            doc["database"]["sqlite_config"]["idle_timeout"] = serde_json::json!(60);
            doc["database"]["sqlite_config"]["max_lifetime"] = serde_json::json!(300);
            doc["database"]["sqlite_config"]["mmap_size"] = serde_json::json!(0);
        }

        doc["journal_log"]["batch_size"] = serde_json::json!(20);
        doc["journal_log"]["batch_size_low_memory"] = serde_json::json!(12);
        doc["journal_log"]["batch_size_throughput"] = serde_json::json!(30);
        doc["journal_log"]["flush_interval_ms"] = serde_json::json!(1800);
        doc["journal_log"]["queue_capacity_multiplier"] = serde_json::json!(2);
        doc["captcha_code"]["graphic_cache_size"] = serde_json::json!(20);
        doc["captcha_code"]["graphic_cache_size_low_memory"] = serde_json::json!(20);
        doc["captcha_code"]["graphic_cache_size_throughput"] = serde_json::json!(2);
        doc["captcha_code"]["graphic_gen_concurrency"] = serde_json::json!(1);
        doc["captcha_code"]["max_gen_concurrency"] = serde_json::json!(1);
        doc["captcha_code"]["pool_check_interval_secs"] = serde_json::json!(5);
        doc["captcha_code"]["emergency_fill_multiplier"] = serde_json::json!(1);
        doc["safeaccess_guard"]["bloom_filter_capacity"] = serde_json::json!(10000);
        doc["vfs_storage_hub"]["file_index"]["max_concurrent_refresh"] = serde_json::json!(2);
        doc["vfs_storage_hub"]["file_index"]["max_concurrent_refresh_low_memory"] = serde_json::json!(1);
        doc["vfs_storage_hub"]["file_index"]["max_files_per_refresh"] = serde_json::json!(256);
        doc["vfs_storage_hub"]["file_index"]["max_files_per_refresh_low_memory"] = serde_json::json!(256);
        doc["vfs_storage_hub"]["batch_operation"]["max_concurrent_tasks"] = serde_json::json!(1);
        doc["vfs_storage_hub"]["batch_operation"]["max_concurrent_tasks_low_memory"] = serde_json::json!(1);
    }

    if let Some(port) = ports.sftp_port {
        doc["file_manager_sftp"]["server"] = serde_json::json!("127.0.0.1");
        doc["file_manager_sftp"]["port"] = serde_json::json!(i64::from(port));
        doc["file_manager_sftp"]["host_key"] = serde_json::json!(TEST_SFTP_HOST_KEY);
        doc["file_manager_sftp"]["host_key_type"] = serde_json::json!("ed25519");
    }

    if let Some(port) = ports.ftp_port {
        doc["file_manager_ftp"]["host"] = serde_json::json!("127.0.0.1");
        doc["file_manager_ftp"]["port"] = serde_json::json!(i64::from(port));
        doc["file_manager_ftp"]["passive_host"] = serde_json::json!("127.0.0.1");
        doc["file_manager_ftp"]["passive_bind_host"] = serde_json::json!("127.0.0.1");
        doc["file_manager_ftp"]["strict_active_ip_check"] = serde_json::json!(false);
    }

    if let Some((start, end)) = ports.ftp_passive_ports {
        doc["file_manager_ftp"]["passive_ports_start"] = serde_json::json!(i64::from(start));
        doc["file_manager_ftp"]["passive_ports_end"] = serde_json::json!(i64::from(end));
    }

    if let Some(port) = ports.s3_port {
        doc["file_manager_s3"]["host"] = serde_json::json!("127.0.0.1");
        doc["file_manager_s3"]["port"] = serde_json::json!(i64::from(port));
        doc["file_manager_s3"]["bucket_name"] = serde_json::json!(S3_BUCKET_NAME);
        doc["file_manager_s3"]["use_https"] = serde_json::json!(false);
    }

    if enable_feature_modules {
        doc["vfs_storage_hub"]["protected_storage"]["global_mode"] = serde_json::json!("obfuscate");
    }
    doc["file_manager_api"]["latex_preview"]["mode"] = serde_json::json!("latexjs");
    doc["file_manager_api"]["latex_preview"]["enable_latexmk"] = serde_json::json!(false);

    doc["captcha_code"]["secret_key"] = serde_json::json!("captcha-test-secret-key-at-least-32-bytes");

    doc["externalize_net"]["enabled"] = serde_json::json!(enable_feature_modules);
    doc["externalize_net"]["hosting_enabled"] = serde_json::json!(enable_feature_modules);
    doc["externalize_net"]["automation_enabled"] = serde_json::json!(enable_feature_modules);
    doc["externalize_net"]["admin_api_enabled"] = serde_json::json!(enable_feature_modules);
    doc["externalize_net"]["encryption_key"] = serde_json::json!("domain-test-secret-key-at-least-32-bytes");
    doc["system"]["temp_dir"] = serde_json::json!("{RUNTIMEDIR}/tmp");
    doc["extension_manager_v2"]["enabled"] = serde_json::json!(false);
    doc["extension_manager_v2"]["root_dir"] = serde_json::json!("{RUNTIMEDIR}/plugins");
    doc["extension_manager_v2"]["temp_dir"] = serde_json::json!("{TEMPDIR}/extension");
    doc["extension_manager_v2"]["market_request_timeout_sec"] = serde_json::json!(30);
    doc["extension_manager_v2"]["allow_sideload"] = serde_json::json!(true);
    doc["extension_manager_v2"]["enable_wasm_runtime"] = serde_json::json!(true);
    doc["extension_manager_v2"]["enable_process_runtime"] = serde_json::json!(true);
    doc["extension_manager_v2"]["enable_docker_runtime"] = serde_json::json!(false);
    doc["extension_manager_v2"]["docker_engine_command"] = serde_json::json!("docker");

    doc["external_apps"]["enabled"] = serde_json::json!(false);
    doc["external_apps"]["wopi_enabled"] = serde_json::json!(false);
    doc["external_apps"]["microsoft_viewer_enabled"] = serde_json::json!(false);
    doc["external_apps"]["google_viewer_enabled"] = serde_json::json!(false);

    let runtime_dir_str = runtime_dir.to_string_lossy();
    Ok(yh_config_infra::format::serialize_yaml(&doc)?
        .replace("{RUNTIMEDIR}", &runtime_dir_str.replace("\\", "/")))
}

fn mount_policies_item(default_quota_bytes: i64) -> Result<Value, String> {
    Ok(serde_json::json!([
        {
            "role_id": "0",
            "backend_names": ["local-fs"],
            "max_mounts": 8,
            "default_quota_bytes": default_quota_bytes
        },
        {
            "role_id": "100",
            "backend_names": ["local-fs"],
            "max_mounts": 8,
            "default_quota_bytes": default_quota_bytes
        }
    ]))
}

fn spawn_fileuni_process(
    fileuni_binary: &Path,
    runtime_dir: &str,
    stdout_log_path: &Path,
    stderr_log_path: &Path,
) -> Result<Child, String> {
    let stdout_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(stdout_log_path)
        .map_err(|e| {
            format!(
                "failed to open stdout log file '{}': {e}",
                stdout_log_path.display()
            )
        })?;
    let stderr_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(stderr_log_path)
        .map_err(|e| {
            format!(
                "failed to open stderr log file '{}': {e}",
                stderr_log_path.display()
            )
        })?;

    Command::new(fileuni_binary)
        .args(["-R", runtime_dir])
        .env("FILEUNI_DEV_SYNC_OPENAPI", "0")
        .stdout(Stdio::from(stdout_file))
        .stderr(Stdio::from(stderr_file))
        .spawn()
        .map_err(|e| {
            format!(
                "failed to spawn integration test server process from '{}': {e}",
                fileuni_binary.display()
            )
        })
}

fn interrupt_process(child: &mut Child, context: &str) -> Result<(), String> {
    let pid = child.id().to_string();
    let status = Command::new("kill")
        .args(["-INT", pid.as_str()])
        .status()
        .map_err(|e| format!("failed to send SIGINT to {context}: {e}"))?;
    if !status.success() {
        return Err(format!(
            "failed to send SIGINT to {context}: kill exited with {status}"
        ));
    }

    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if child
            .try_wait()
            .map_err(|e| format!("failed to poll {context} after SIGINT: {e}"))?
            .is_some()
        {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    child
        .kill()
        .map_err(|e| format!("failed to force kill {context} after SIGINT: {e}"))?;
    child
        .wait()
        .map_err(|e| format!("failed to wait for {context} after force kill: {e}"))?;
    Ok(())
}

fn resolve_fileuni_binary() -> Result<PathBuf, String> {
    FILEUNI_TEST_BINARY_CACHE
        .get_or_init(resolve_fileuni_binary_uncached)
        .clone()
}

fn resolve_fileuni_cli_binary() -> Result<PathBuf, String> {
    FILEUNI_CLI_BINARY_CACHE
        .get_or_init(resolve_fileuni_cli_binary_uncached)
        .clone()
}

fn resolve_fileuni_binary_uncached() -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var("FILEUNI_TEST_BINARY") {
        let resolved = PathBuf::from(path);
        if resolved.is_file() {
            return Ok(resolved);
        }
        return Err(format!(
            "FILEUNI_TEST_BINARY does not point to an existing file: {}",
            resolved.display()
        ));
    }

    if let Ok(path) = std::env::var("CARGO_BIN_EXE_fileuni") {
        let resolved = PathBuf::from(path);
        if resolved.is_file() {
            return Ok(resolved);
        }
    }

    let target_dir = if let Ok(dir) = std::env::var("CARGO_TARGET_DIR") {
        PathBuf::from(dir)
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("target")
    };
    let mut candidate = target_dir.join("debug").join("fileuni");
    if cfg!(windows) {
        candidate.set_extension("exe");
    }
    if candidate.is_file() {
        return Ok(candidate);
    }

    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let status = Command::new("cargo")
        .arg("build")
        .arg("--locked")
        .arg("-p")
        .arg("fileuni")
        .arg("--bin")
        .arg("fileuni")
        .current_dir(&workspace_root)
        .status()
        .map_err(|e| format!("failed to auto-build fileuni binary for integration tests: {e}"))?;
    if !status.success() {
        return Err(format!(
            "auto-build for fileuni binary failed with status {status}; set FILEUNI_TEST_BINARY only if you intentionally want to override the test binary path"
        ));
    }
    if candidate.is_file() {
        return Ok(candidate);
    }

    Err(format!(
        "failed to locate auto-built fileuni binary at '{}'",
        candidate.display()
    ))
}

fn resolve_fileuni_cli_binary_uncached() -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var("FILEUNI_TEST_CLI_BINARY") {
        let resolved = PathBuf::from(path);
        if resolved.is_file() {
            return Ok(resolved);
        }
        return Err(format!(
            "FILEUNI_TEST_CLI_BINARY does not point to an existing file: {}",
            resolved.display()
        ));
    }

    if let Ok(path) = std::env::var("CARGO_BIN_EXE_fileuni") {
        let resolved = PathBuf::from(path);
        if resolved.is_file() {
            return Ok(resolved);
        }
    }

    let target_dir = if let Ok(dir) = std::env::var("CARGO_TARGET_DIR") {
        PathBuf::from(dir)
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("target")
    };
    let mut candidate = target_dir.join("debug").join("fileuni");
    if cfg!(windows) {
        candidate.set_extension("exe");
    }
    if candidate.is_file() {
        return Ok(candidate);
    }

    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let status = Command::new("cargo")
        .arg("build")
        .arg("--locked")
        .arg("-p")
        .arg("fileuni")
        .arg("--bin")
        .arg("fileuni")
        .current_dir(&workspace_root)
        .status()
        .map_err(|e| {
            format!("failed to auto-build fileuni CLI binary for integration tests: {e}")
        })?;
    if !status.success() {
        return Err(format!(
            "auto-build for fileuni CLI binary failed with status {status}; set FILEUNI_TEST_CLI_BINARY only if you intentionally want to override the CLI binary path"
        ));
    }
    if candidate.is_file() {
        return Ok(candidate);
    }

    Err(format!(
        "failed to locate auto-built fileuni CLI binary at '{}'",
        candidate.display()
    ))
}

async fn wait_until_ready(
    client: &Client,
    base_url: &str,
    child: &mut Child,
    stdout_log_path: &Path,
    stderr_log_path: &Path,
) -> Result<(), String> {
    let deadline = Instant::now() + STARTUP_TIMEOUT;
    let ping_url = format!("{base_url}/api/v1/ping");

    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| format!("failed to poll child process status: {e}"))?
        {
            return Err(format!(
                "fileuni exited before it became ready with status {status}\nstdout:\n{}\nstderr:\n{}",
                read_text_file(stdout_log_path),
                read_text_file(stderr_log_path)
            ));
        }

        if let Ok(response) = client.get(&ping_url).send().await
            && response.status().is_success()
        {
            return Ok(());
        }

        if Instant::now() >= deadline {
            return Err(format!(
                "timed out waiting for fileuni to become ready\nstdout:\n{}\nstderr:\n{}",
                read_text_file(stdout_log_path),
                read_text_file(stderr_log_path)
            ));
        }

        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

async fn wait_until_tcp_port(
    port: u16,
    child: &mut Child,
    stdout_log_path: &Path,
    stderr_log_path: &Path,
) -> Result<(), String> {
    let deadline = Instant::now() + STARTUP_TIMEOUT;
    let addr = SocketAddr::from(([127, 0, 0, 1], port));

    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| format!("failed to poll child process status: {e}"))?
        {
            return Err(format!(
                "fileuni exited before tcp port {port} became ready with status {status}\nstdout:\n{}\nstderr:\n{}",
                read_text_file(stdout_log_path),
                read_text_file(stderr_log_path)
            ));
        }

        if TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok() {
            return Ok(());
        }

        if Instant::now() >= deadline {
            return Err(format!(
                "timed out waiting for tcp port {port} to become ready\nstdout:\n{}\nstderr:\n{}",
                read_text_file(stdout_log_path),
                read_text_file(stderr_log_path)
            ));
        }

        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

fn read_text_file(path: &Path) -> String {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(e) => return format!("<failed to open '{}': {e}>", path.display()),
    };
    let mut buffer = String::new();
    if let Err(e) = file.read_to_string(&mut buffer) {
        return format!("<failed to read '{}': {e}>", path.display());
    }
    if buffer.is_empty() {
        "<empty>".to_string()
    } else {
        buffer
    }
}
