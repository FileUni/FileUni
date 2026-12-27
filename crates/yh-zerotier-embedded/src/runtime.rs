use crate::config::{ZeroTierEmbeddedConfig, get_zerotier_embedded_config_manager};
use crate::inventory::ProtocolInventory;
use crate::planner::{build_plan, build_support_matrix};
#[cfg(feature = "libzt-runtime")]
use crate::proxy::ZeroTierProxyManager;
use crate::state::{ZeroTierRuntimeSnapshot, ZeroTierRuntimeState, ZeroTierSupportMatrixItem};
use arc_swap::ArcSwapOption;
use once_cell::sync::OnceCell;
#[cfg(feature = "libzt-runtime")]
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::time::{Duration, sleep, timeout};

const DEFAULT_RETRY_DELAY_SECS: u64 = 3;
const MAX_RETRY_DELAY_SECS: u64 = 300;
const HEALTHY_POLL_INTERVAL_SECS: u64 = 15;
const RECONNECT_TASK_TIMEOUT_SECS: u64 = 24 * 60 * 60;
const CONNECT_ATTEMPT_TIMEOUT_SECS: u64 = 30;

pub struct ZeroTierRuntime {
    snapshot: ArcSwapOption<ZeroTierRuntimeSnapshot>,
    support_matrix: Arc<Vec<ZeroTierSupportMatrixItem>>,
    reconnect_loop_started: AtomicBool,
    connect_attempt_in_progress: AtomicBool,
    manual_disconnect: AtomicBool,
    #[cfg(feature = "libzt-runtime")]
    proxy_manager: tokio::sync::Mutex<ZeroTierProxyManager>,
}

impl Default for ZeroTierRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl ZeroTierRuntime {
    pub fn new() -> Self {
        Self {
            snapshot: ArcSwapOption::from(None),
            support_matrix: Arc::new(build_support_matrix()),
            reconnect_loop_started: AtomicBool::new(false),
            connect_attempt_in_progress: AtomicBool::new(false),
            manual_disconnect: AtomicBool::new(false),
            #[cfg(feature = "libzt-runtime")]
            proxy_manager: tokio::sync::Mutex::new(ZeroTierProxyManager::new()),
        }
    }

    pub fn snapshot(&self) -> ZeroTierRuntimeSnapshot {
        self.snapshot
            .load_full()
            .as_deref()
            .cloned()
            .unwrap_or_else(default_runtime_snapshot)
    }

    pub fn support_matrix(&self) -> Vec<ZeroTierSupportMatrixItem> {
        self.support_matrix.as_ref().clone()
    }

    pub async fn apply_config_snapshot(&self, config: &ZeroTierEmbeddedConfig) {
        let inventory = ProtocolInventory::collect().await;
        let configured = is_connect_configured(config);
        let mut snapshot = self.snapshot();
        snapshot.enabled = config.is_enabled();
        snapshot.configured = configured;
        snapshot.network_id = config
            .network_id
            .clone()
            .filter(|value| !value.trim().is_empty());
        snapshot.plan = build_plan(config, &inventory);
        if !snapshot.enabled {
            snapshot.started = false;
            snapshot.online = false;
            snapshot.joined = false;
            snapshot.runtime_state = ZeroTierRuntimeState::Disabled;
            snapshot.node_id = None;
            snapshot.assigned_ip = None;
            snapshot.last_error = None;
        } else {
            snapshot.node_id = derive_node_id(config);
            if self.manual_disconnect.load(Ordering::SeqCst) {
                snapshot.started = false;
                snapshot.online = false;
                snapshot.joined = false;
                snapshot.assigned_ip = None;
                snapshot.runtime_state = if configured {
                    ZeroTierRuntimeState::ActionRequired
                } else {
                    ZeroTierRuntimeState::WaitingConfig
                };
                snapshot.last_error = None;
            } else {
                snapshot.runtime_state = derive_idle_runtime_state(config, configured);
                if !matches!(snapshot.runtime_state, ZeroTierRuntimeState::Error) {
                    snapshot.last_error = None;
                }
            }
        }
        self.snapshot.store(Some(Arc::new(snapshot)));

        #[cfg(feature = "libzt-runtime")]
        if !config.is_enabled() {
            self.stop_proxy_listeners().await;
        }
    }

    pub fn set_last_error(&self, message: impl Into<String>) {
        let mut snapshot = self.snapshot();
        snapshot.last_error = Some(message.into());
        self.snapshot.store(Some(Arc::new(snapshot)));
    }

    pub fn mark_connecting(&self, node_id: Option<String>) {
        let mut snapshot = self.snapshot();
        snapshot.started = true;
        snapshot.online = false;
        snapshot.joined = false;
        snapshot.runtime_state = ZeroTierRuntimeState::Joining;
        snapshot.node_id = node_id;
        snapshot.assigned_ip = None;
        snapshot.last_error = None;
        self.snapshot.store(Some(Arc::new(snapshot)));
    }

    pub fn mark_online_without_ip(&self, node_id: Option<String>) {
        let mut snapshot = self.snapshot();
        snapshot.started = true;
        snapshot.online = true;
        snapshot.joined = true;
        snapshot.runtime_state = ZeroTierRuntimeState::WaitingAssignedIp;
        snapshot.node_id = node_id;
        snapshot.assigned_ip = None;
        snapshot.last_error = None;
        self.snapshot.store(Some(Arc::new(snapshot)));
    }

    pub fn mark_started(
        &self,
        node_id: Option<String>,
        assigned_ip: Option<String>,
        joined: bool,
        online: bool,
    ) {
        let mut snapshot = self.snapshot();
        snapshot.started = true;
        snapshot.online = online;
        snapshot.joined = joined;
        snapshot.runtime_state = if online && joined && assigned_ip.is_some() {
            ZeroTierRuntimeState::Ready
        } else if online {
            ZeroTierRuntimeState::WaitingAssignedIp
        } else {
            ZeroTierRuntimeState::Joining
        };
        snapshot.node_id = node_id;
        snapshot.assigned_ip = assigned_ip;
        snapshot.last_error = None;
        self.snapshot.store(Some(Arc::new(snapshot)));
    }

    pub fn mark_reconnect_pending(&self, node_id: Option<String>, message: impl Into<String>) {
        let mut snapshot = self.snapshot();
        snapshot.started = true;
        snapshot.online = false;
        snapshot.joined = false;
        snapshot.runtime_state = ZeroTierRuntimeState::ReconnectPending;
        snapshot.node_id = node_id;
        snapshot.assigned_ip = None;
        snapshot.last_error = Some(message.into());
        self.snapshot.store(Some(Arc::new(snapshot)));
    }

    pub fn mark_error(&self, node_id: Option<String>, message: impl Into<String>) {
        let mut snapshot = self.snapshot();
        snapshot.started = false;
        snapshot.online = false;
        snapshot.joined = false;
        snapshot.runtime_state = ZeroTierRuntimeState::Error;
        snapshot.node_id = node_id;
        snapshot.assigned_ip = None;
        snapshot.last_error = Some(message.into());
        self.snapshot.store(Some(Arc::new(snapshot)));
    }

    pub fn ensure_reconnect_loop(self: &Arc<Self>) {
        if self
            .reconnect_loop_started
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }

        let runtime = Arc::clone(self);
        tokio::spawn(async move {
            let loop_runtime = Arc::clone(&runtime);
            let _ = timeout(
                Duration::from_secs(RECONNECT_TASK_TIMEOUT_SECS),
                loop_runtime.reconnect_loop(),
            )
            .await;
            runtime
                .reconnect_loop_started
                .store(false, Ordering::SeqCst);
        });
    }

    pub async fn trigger_manual_connect(
        self: &Arc<Self>,
    ) -> Result<ZeroTierRuntimeSnapshot, String> {
        let config = self.load_current_config().await?;
        self.manual_disconnect.store(false, Ordering::SeqCst);
        self.apply_config_snapshot(&config).await;
        if !config.is_enabled() {
            let message = "ZeroTier embedded module is disabled".to_string();
            self.mark_error(derive_node_id(&config), message.clone());
            return Err(message);
        }
        validate_connect_config(&config)?;
        self.spawn_connect_attempt(config, ConnectAttemptTrigger::Manual)?;
        Ok(self.snapshot())
    }

    pub async fn trigger_manual_disconnect(
        self: &Arc<Self>,
    ) -> Result<ZeroTierRuntimeSnapshot, String> {
        let config = self.load_current_config().await?;
        self.manual_disconnect.store(true, Ordering::SeqCst);
        #[cfg(feature = "libzt-runtime")]
        self.stop_proxy_listeners().await;
        #[cfg(feature = "libzt-runtime")]
        libzt_reset_node_runtime();
        self.apply_config_snapshot(&config).await;
        Ok(self.snapshot())
    }

    async fn reconnect_loop(self: Arc<Self>) {
        let mut retry_delay_secs = DEFAULT_RETRY_DELAY_SECS;
        let mut attempt: u64 = 1;

        loop {
            let config = match self.load_current_config().await {
                Ok(config) => config,
                Err(error) => {
                    self.set_last_error(error);
                    sleep(Duration::from_secs(DEFAULT_RETRY_DELAY_SECS)).await;
                    continue;
                }
            };

            self.apply_config_snapshot(&config).await;
            if self.manual_disconnect.load(Ordering::SeqCst) {
                retry_delay_secs = DEFAULT_RETRY_DELAY_SECS;
                attempt = 1;
                sleep(Duration::from_secs(HEALTHY_POLL_INTERVAL_SECS)).await;
                continue;
            }
            let snapshot = self.snapshot();
            if snapshot.online
                && snapshot.joined
                && snapshot
                    .assigned_ip
                    .as_deref()
                    .is_some_and(|value| !value.trim().is_empty())
            {
                retry_delay_secs = DEFAULT_RETRY_DELAY_SECS;
                attempt = 1;
                sleep(Duration::from_secs(HEALTHY_POLL_INTERVAL_SECS)).await;
                continue;
            }

            if !config.is_enabled() {
                retry_delay_secs = DEFAULT_RETRY_DELAY_SECS;
                attempt = 1;
                sleep(Duration::from_secs(HEALTHY_POLL_INTERVAL_SECS)).await;
                continue;
            }

            if !is_connect_configured(&config) {
                retry_delay_secs = DEFAULT_RETRY_DELAY_SECS;
                attempt = 1;
                sleep(Duration::from_secs(HEALTHY_POLL_INTERVAL_SECS)).await;
                continue;
            }

            #[cfg(feature = "libzt-runtime")]
            match self.refresh_runtime_health(&config).await {
                RuntimeHealth::Ready(assigned_ip) => {
                    self.mark_started(derive_node_id(&config), assigned_ip, true, true);
                    self.reconcile_proxy_listeners(self.snapshot().assigned_ip.as_deref())
                        .await;
                    retry_delay_secs = DEFAULT_RETRY_DELAY_SECS;
                    attempt = 1;
                    sleep(Duration::from_secs(HEALTHY_POLL_INTERVAL_SECS)).await;
                    continue;
                }
                RuntimeHealth::OnlineNoIp => {
                    self.mark_online_without_ip(derive_node_id(&config));
                    retry_delay_secs = DEFAULT_RETRY_DELAY_SECS;
                    attempt = 1;
                    sleep(Duration::from_secs(HEALTHY_POLL_INTERVAL_SECS)).await;
                    continue;
                }
                RuntimeHealth::Offline => {}
            }

            match self.spawn_connect_attempt(
                config.clone(),
                ConnectAttemptTrigger::Auto {
                    attempt,
                    retry_delay_secs,
                },
            ) {
                Ok(()) => {
                    loop {
                        let snapshot = self.snapshot();
                        if !matches!(snapshot.runtime_state, ZeroTierRuntimeState::Joining) {
                            break;
                        }
                        sleep(Duration::from_millis(200)).await;
                    }

                    let snapshot = self.snapshot();
                    if matches!(
                        snapshot.runtime_state,
                        ZeroTierRuntimeState::Ready | ZeroTierRuntimeState::WaitingAssignedIp
                    ) {
                        retry_delay_secs = DEFAULT_RETRY_DELAY_SECS;
                        attempt = 1;
                        sleep(Duration::from_secs(HEALTHY_POLL_INTERVAL_SECS)).await;
                    } else if matches!(
                        snapshot.runtime_state,
                        ZeroTierRuntimeState::ReconnectPending
                    ) {
                        let next_delay = retry_delay_secs;
                        sleep(Duration::from_secs(next_delay)).await;
                        retry_delay_secs =
                            (retry_delay_secs.saturating_mul(2)).min(MAX_RETRY_DELAY_SECS);
                        attempt = attempt.saturating_add(1);
                    } else {
                        retry_delay_secs = DEFAULT_RETRY_DELAY_SECS;
                        attempt = 1;
                        sleep(Duration::from_secs(HEALTHY_POLL_INTERVAL_SECS)).await;
                    }
                }
                Err(_) => {
                    sleep(Duration::from_secs(DEFAULT_RETRY_DELAY_SECS)).await;
                }
            }
        }
    }

    async fn load_current_config(&self) -> Result<ZeroTierEmbeddedConfig, String> {
        let manager = get_zerotier_embedded_config_manager()
            .ok_or_else(|| "ZeroTier embedded config manager is not initialized".to_string())?;
        let config_arc = manager.get_config_arc();
        let read = config_arc.read().await;
        Ok(read.zerotier_embedded.clone())
    }

    fn spawn_connect_attempt(
        self: &Arc<Self>,
        config: ZeroTierEmbeddedConfig,
        trigger: ConnectAttemptTrigger,
    ) -> Result<(), String> {
        if self
            .connect_attempt_in_progress
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err("ZeroTier connect attempt is already in progress".to_string());
        }

        self.mark_connecting(derive_node_id(&config));
        let runtime = Arc::clone(self);
        tokio::spawn(async move {
            let attempt_runtime = Arc::clone(&runtime);
            let result = timeout(
                Duration::from_secs(CONNECT_ATTEMPT_TIMEOUT_SECS),
                attempt_runtime.run_connect_attempt(config.clone(), trigger),
            )
            .await;
            if result.is_err() {
                runtime.handle_connect_failure(
                    &config,
                    trigger,
                    format!(
                        "ZeroTier connect attempt timed out after {} seconds",
                        CONNECT_ATTEMPT_TIMEOUT_SECS
                    ),
                );
            }
            runtime
                .connect_attempt_in_progress
                .store(false, Ordering::SeqCst);
        });
        Ok(())
    }

    async fn run_connect_attempt(
        self: Arc<Self>,
        config: ZeroTierEmbeddedConfig,
        trigger: ConnectAttemptTrigger,
    ) {
        #[cfg(feature = "libzt-runtime")]
        self.stop_proxy_listeners().await;

        match attempt_runtime_connect(&self, &config).await {
            Ok(assigned_ip) => {
                self.mark_started(derive_node_id(&config), assigned_ip.clone(), true, true);
                #[cfg(feature = "libzt-runtime")]
                self.reconcile_proxy_listeners(assigned_ip.as_deref()).await;
            }
            Err(error) => {
                self.handle_connect_failure(&config, trigger, error);
            }
        }
    }

    fn handle_connect_failure(
        &self,
        config: &ZeroTierEmbeddedConfig,
        trigger: ConnectAttemptTrigger,
        error: String,
    ) {
        if self.manual_disconnect.load(Ordering::SeqCst) {
            self.mark_disconnected(config);
            return;
        }
        let node_id = derive_node_id(config);
        match trigger {
            ConnectAttemptTrigger::Manual => self.mark_error(node_id, error),
            ConnectAttemptTrigger::Auto {
                attempt,
                retry_delay_secs,
            } => self.mark_reconnect_pending(
                node_id,
                format!(
                    "Reconnect attempt {} failed: {}. Next retry in {} seconds",
                    attempt, error, retry_delay_secs
                ),
            ),
        }
    }

    fn mark_disconnected(&self, config: &ZeroTierEmbeddedConfig) {
        let mut snapshot = self.snapshot();
        snapshot.started = false;
        snapshot.online = false;
        snapshot.joined = false;
        snapshot.node_id = derive_node_id(config);
        snapshot.network_id = config
            .network_id
            .clone()
            .filter(|value| !value.trim().is_empty());
        snapshot.assigned_ip = None;
        snapshot.last_error = None;
        snapshot.runtime_state = if !config.is_enabled() {
            ZeroTierRuntimeState::Disabled
        } else if is_connect_configured(config) {
            ZeroTierRuntimeState::ActionRequired
        } else {
            ZeroTierRuntimeState::WaitingConfig
        };
        self.snapshot.store(Some(Arc::new(snapshot)));
    }
}

#[cfg(feature = "libzt-runtime")]
impl ZeroTierRuntime {
    async fn reconcile_proxy_listeners(&self, assigned_ip: Option<&str>) {
        let plan = self.snapshot().plan;
        let mut manager = self.proxy_manager.lock().await;
        if let Some(ip) = assigned_ip.filter(|value| !value.trim().is_empty()) {
            manager.reconcile(ip, &plan).await;
        } else {
            manager.stop_all().await;
        }
    }

    async fn stop_proxy_listeners(&self) {
        let mut manager = self.proxy_manager.lock().await;
        manager.stop_all().await;
    }

    async fn refresh_runtime_health(&self, config: &ZeroTierEmbeddedConfig) -> RuntimeHealth {
        let Ok(network_id) = validate_connect_config(config) else {
            return RuntimeHealth::Offline;
        };

        tokio::task::spawn_blocking(move || {
            let node = libzt::node::ZeroTierNode {};
            if !node.is_online() {
                return RuntimeHealth::Offline;
            }
            if !node.net_transport_is_ready(network_id) {
                return RuntimeHealth::OnlineNoIp;
            }
            match node.addr_get(network_id) {
                Ok(addr) => RuntimeHealth::Ready(Some(addr.to_string())),
                Err(_) => RuntimeHealth::OnlineNoIp,
            }
        })
        .await
        .unwrap_or(RuntimeHealth::Offline)
    }
}

#[cfg(feature = "libzt-runtime")]
enum RuntimeHealth {
    Ready(Option<String>),
    OnlineNoIp,
    Offline,
}

#[derive(Clone, Copy)]
enum ConnectAttemptTrigger {
    Manual,
    Auto { attempt: u64, retry_delay_secs: u64 },
}

fn default_runtime_snapshot() -> ZeroTierRuntimeSnapshot {
    ZeroTierRuntimeSnapshot {
        enabled: false,
        configured: false,
        started: false,
        online: false,
        joined: false,
        runtime_state: ZeroTierRuntimeState::Disabled,
        node_id: None,
        network_id: None,
        assigned_ip: None,
        last_error: None,
        plan: Vec::new(),
    }
}

fn derive_idle_runtime_state(
    config: &ZeroTierEmbeddedConfig,
    configured: bool,
) -> ZeroTierRuntimeState {
    if !configured {
        ZeroTierRuntimeState::WaitingConfig
    } else {
        let _ = config;
        ZeroTierRuntimeState::ReconnectPending
    }
}

fn is_identity_configured(config: &ZeroTierEmbeddedConfig) -> bool {
    config
        .identity_public
        .as_deref()
        .is_some_and(|value| !value.trim().is_empty())
        && config
            .identity_secret
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty())
}

fn is_connect_configured(config: &ZeroTierEmbeddedConfig) -> bool {
    is_identity_configured(config)
        && config
            .network_id
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty())
}

fn derive_node_id(config: &ZeroTierEmbeddedConfig) -> Option<String> {
    config
        .identity_public
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.chars().take(10).collect())
}

fn validate_connect_config(config: &ZeroTierEmbeddedConfig) -> Result<u64, String> {
    let network_id_raw = config.network_id.as_deref().unwrap_or("").trim();
    if network_id_raw.is_empty() {
        return Err("network_id is required before connect can start".to_string());
    }

    if !is_identity_configured(config) {
        return Err("identity_public and identity_secret must both be configured".to_string());
    }

    u64::from_str_radix(network_id_raw, 16)
        .map_err(|_| "network_id must be a valid hexadecimal ZeroTier network id".to_string())
}

async fn attempt_runtime_connect(
    runtime: &Arc<ZeroTierRuntime>,
    config: &ZeroTierEmbeddedConfig,
) -> Result<Option<String>, String> {
    let network_id = validate_connect_config(config)?;

    #[cfg(feature = "libzt-runtime")]
    {
        libzt_attempt_runtime_connect(runtime, config, network_id).await
    }

    #[cfg(not(feature = "libzt-runtime"))]
    {
        let _ = runtime;
        let _ = network_id;
        Err("libzt runtime feature is not enabled in this build".to_string())
    }
}

#[cfg(feature = "libzt-runtime")]
async fn libzt_attempt_runtime_connect(
    runtime: &Arc<ZeroTierRuntime>,
    config: &ZeroTierEmbeddedConfig,
    network_id: u64,
) -> Result<Option<String>, String> {
    let storage_dir = ensure_libzt_storage_dir(config).await?;
    write_libzt_identity_files(config, &storage_dir).await?;
    libzt_reset_node_runtime();

    let node = libzt::node::ZeroTierNode {};
    let init_result = node.init_from_storage(
        storage_dir
            .to_str()
            .ok_or_else(|| "ZeroTier storage path is not valid UTF-8".to_string())?,
    );
    if init_result != 0 {
        return Err(format!(
            "libzt init_from_storage failed with code {}",
            init_result
        ));
    }

    let start_result = node.start();
    if start_result != 0 {
        libzt_reset_node_runtime();
        return Err(format!(
            "libzt node_start failed with code {}",
            start_result
        ));
    }

    let online = tokio::task::spawn_blocking(move || {
        let node = libzt::node::ZeroTierNode {};
        for _ in 0..200 {
            if node.is_online() {
                return Ok(());
            }
            node.delay(50);
        }
        Err("libzt node did not come online within 10 seconds".to_string())
    })
    .await
    .map_err(|error| format!("libzt online wait task failed: {}", error))?;
    online?;
    runtime.mark_connecting(derive_node_id(config));

    let join_result = libzt::node::ZeroTierNode {}.net_join(network_id);
    if join_result != 0 {
        libzt_reset_node_runtime();
        return Err(format!("libzt net_join failed with code {}", join_result));
    }

    let assigned_ip = tokio::task::spawn_blocking(move || {
        let node = libzt::node::ZeroTierNode {};
        for _ in 0..200 {
            if node.net_transport_is_ready(network_id) {
                return match node.addr_get(network_id) {
                    Ok(addr) => Ok(Some(addr.to_string())),
                    Err(_) => Ok(None),
                };
            }
            node.delay(50);
        }
        Err("libzt network transport did not become ready within 10 seconds".to_string())
    })
    .await
    .map_err(|error| format!("libzt transport wait task failed: {}", error))?;

    let assigned_ip = assigned_ip?;
    if assigned_ip.is_none() {
        runtime.mark_online_without_ip(derive_node_id(config));
    }
    Ok(assigned_ip)
}

#[cfg(feature = "libzt-runtime")]
fn libzt_reset_node_runtime() {
    let node = libzt::node::ZeroTierNode {};
    let _ = node.stop();
    let _ = node.free();
}

#[cfg(feature = "libzt-runtime")]
async fn ensure_libzt_storage_dir(config: &ZeroTierEmbeddedConfig) -> Result<PathBuf, String> {
    let manager = get_zerotier_embedded_config_manager()
        .ok_or_else(|| "ZeroTier embedded config manager is not initialized".to_string())?;
    let config_path = manager.get_config_path();
    let runtime_dir = Path::new(config_path)
        .parent()
        .ok_or_else(|| "failed to derive runtime directory from config path".to_string())?;
    let node_id = derive_node_id(config).unwrap_or_else(|| "unconfigured".to_string());
    let storage_dir = runtime_dir.join("zerotier-embedded").join(node_id);
    tokio::fs::create_dir_all(&storage_dir)
        .await
        .map_err(|error| format!("failed to create ZeroTier storage directory: {}", error))?;
    Ok(storage_dir)
}

#[cfg(feature = "libzt-runtime")]
async fn write_libzt_identity_files(
    config: &ZeroTierEmbeddedConfig,
    storage_dir: &Path,
) -> Result<(), String> {
    let public = config
        .identity_public
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "identity_public must not be empty".to_string())?;
    let secret = config
        .identity_secret
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "identity_secret must not be empty".to_string())?;

    let public_path = storage_dir.join("identity.public");
    let secret_path = storage_dir.join("identity.secret");
    tokio::fs::write(&public_path, format!("{}\n", public))
        .await
        .map_err(|error| format!("failed to write {}: {}", public_path.display(), error))?;
    tokio::fs::write(&secret_path, format!("{}\n", secret))
        .await
        .map_err(|error| format!("failed to write {}: {}", secret_path.display(), error))?;
    Ok(())
}

static ZEROTIER_RUNTIME: OnceCell<Arc<ZeroTierRuntime>> = OnceCell::new();

pub fn init_zerotier_runtime() -> Arc<ZeroTierRuntime> {
    ZEROTIER_RUNTIME
        .get_or_init(|| Arc::new(ZeroTierRuntime::new()))
        .clone()
}

pub fn get_zerotier_runtime() -> Option<Arc<ZeroTierRuntime>> {
    ZEROTIER_RUNTIME.get().cloned()
}

pub fn get_runtime_snapshot() -> ZeroTierRuntimeSnapshot {
    get_zerotier_runtime()
        .map(|runtime| runtime.snapshot())
        .unwrap_or_else(default_runtime_snapshot)
}

pub fn get_support_matrix() -> Vec<ZeroTierSupportMatrixItem> {
    get_zerotier_runtime()
        .map(|runtime| runtime.support_matrix())
        .unwrap_or_else(build_support_matrix)
}
