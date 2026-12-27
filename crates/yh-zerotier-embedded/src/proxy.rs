use crate::state::{ZeroTierExposurePlanItem, ZeroTierProtocolKind};
use libzt::tcp::{TcpListener, TcpStream as ZeroTierTcpStream};
use std::collections::BTreeMap;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{
    IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener as LocalTcpListener, TcpStream,
    ToSocketAddrs,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::Duration;
use tokio::task::JoinHandle;

const LOCAL_CONNECT_TIMEOUT_SECS: u64 = 5;
const FTP_ACTIVE_RELAY_ACCEPT_TIMEOUT_SECS: u64 = 60;

#[derive(Default)]
pub struct ZeroTierProxyManager {
    listeners: Vec<ZeroTierProxyListenerHandle>,
}

struct ZeroTierProxyListenerHandle {
    wake_ip: String,
    listen_port: u16,
    shutdown: Arc<AtomicBool>,
    task: JoinHandle<()>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DesiredTcpProxy {
    protocol: ZeroTierProtocolKind,
    bind_ip: String,
    wake_ip: String,
    listen_port: u16,
    target_host: String,
    display_target_host: String,
    target_port: u16,
}

impl ZeroTierProxyManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn reconcile(&mut self, assigned_ip: &str, plan: &[ZeroTierExposurePlanItem]) {
        self.stop_all().await;
        for proxy in collect_desired_tcp_proxies(assigned_ip, plan) {
            self.listeners.push(spawn_proxy_listener(proxy));
        }
    }

    pub async fn stop_all(&mut self) {
        for listener in &self.listeners {
            listener.shutdown.store(true, Ordering::SeqCst);
            wake_proxy_listener(&listener.wake_ip, listener.listen_port);
        }

        while let Some(listener) = self.listeners.pop() {
            let _ = listener.task.await;
        }
    }
}

fn collect_desired_tcp_proxies(
    assigned_ip: &str,
    plan: &[ZeroTierExposurePlanItem],
) -> Vec<DesiredTcpProxy> {
    let mut dedup = BTreeMap::<u16, DesiredTcpProxy>::new();

    for item in plan {
        if !item.enabled || !item.supported || item.target_port == 0 {
            continue;
        }

        let candidate = DesiredTcpProxy {
            protocol: item.protocol,
            bind_ip: wildcard_bind_ip(assigned_ip),
            wake_ip: assigned_ip.to_string(),
            listen_port: item.target_port,
            target_host: normalize_target_host(&item.target_host),
            display_target_host: item.target_host.trim().to_string(),
            target_port: item.target_port,
        };

        match dedup.get(&candidate.listen_port) {
            Some(existing) if existing == &candidate => {}
            Some(existing) => {
                yh_console_log::yhlog(
                    "warning",
                    &format!(
                        "ZeroTier embedded proxy port conflict on {}:{}; keeping {}:{} and skipping {}:{}",
                        candidate.wake_ip,
                        candidate.listen_port,
                        existing.target_host,
                        existing.target_port,
                        candidate.target_host,
                        candidate.target_port,
                    ),
                );
            }
            None => {
                dedup.insert(candidate.listen_port, candidate);
            }
        }
    }

    dedup.into_values().collect()
}

fn normalize_target_host(host: &str) -> String {
    let trimmed = host.trim();
    trimmed.to_string()
}

fn wildcard_bind_ip(assigned_ip: &str) -> String {
    if assigned_ip.contains(':') {
        "::".to_string()
    } else {
        "0.0.0.0".to_string()
    }
}

fn spawn_proxy_listener(proxy: DesiredTcpProxy) -> ZeroTierProxyListenerHandle {
    let shutdown = Arc::new(AtomicBool::new(false));
    let task_shutdown = Arc::clone(&shutdown);
    let wake_ip = proxy.wake_ip.clone();
    let listen_port = proxy.listen_port;
    let task = tokio::task::spawn_blocking(move || run_proxy_listener(proxy, task_shutdown));
    ZeroTierProxyListenerHandle {
        wake_ip,
        listen_port,
        shutdown,
        task,
    }
}

fn run_proxy_listener(proxy: DesiredTcpProxy, shutdown: Arc<AtomicBool>) {
    let listen_addr =
        match yh_config_infra::utils::socket_addr_from_ip_port(&proxy.bind_ip, proxy.listen_port) {
            Ok(addr) => addr,
            Err(error) => {
                yh_console_log::yhlog(
                    "error",
                    &format!(
                        "ZeroTier embedded proxy has invalid bind address {}:{}: {}",
                        proxy.bind_ip, proxy.listen_port, error
                    ),
                );
                return;
            }
        };
    let listener = match TcpListener::bind(listen_addr) {
        Ok(listener) => listener,
        Err(error) => {
            yh_console_log::yhlog(
                "error",
                &format!(
                    "ZeroTier embedded proxy failed to bind {} -> {}:{}: {}",
                    SocketAddr::new(
                        proxy
                            .wake_ip
                            .parse()
                            .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST)),
                        proxy.listen_port
                    ),
                    proxy.display_target_host,
                    proxy.target_port,
                    error
                ),
            );
            return;
        }
    };

    yh_console_log::yhlog(
        "info",
        &format!(
            "ZeroTier embedded proxy listening on {} -> {}:{}",
            SocketAddr::new(
                proxy
                    .wake_ip
                    .parse()
                    .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST)),
                proxy.listen_port
            ),
            proxy.display_target_host,
            proxy.target_port
        ),
    );

    loop {
        if shutdown.load(Ordering::SeqCst) {
            break;
        }

        let (stream, peer_addr) = match listener.accept() {
            Ok(value) => value,
            Err(error) => {
                if shutdown.load(Ordering::SeqCst) {
                    break;
                }
                yh_console_log::yhlog(
                    "warning",
                    &format!(
                        "ZeroTier embedded proxy accept failed on {}: {}",
                        listen_addr, error
                    ),
                );
                thread::sleep(Duration::from_millis(100));
                continue;
            }
        };

        if shutdown.load(Ordering::SeqCst) {
            let _ = stream.shutdown(Shutdown::Both);
            break;
        }

        let target_host = proxy.target_host.clone();
        let display_target_host = proxy.display_target_host.clone();
        let target_port = proxy.target_port;
        let protocol = proxy.protocol;
        thread::spawn(move || {
            let result = match protocol {
                ZeroTierProtocolKind::Ftp => {
                    bridge_ftp_control_connection(stream, &target_host, target_port)
                }
                _ => bridge_tcp_connection(stream, &target_host, target_port),
            };
            if let Err(error) = result {
                yh_console_log::yhlog(
                    "warning",
                    &format!(
                        "ZeroTier embedded proxy connection {} -> {}:{} failed: {}",
                        peer_addr, display_target_host, target_port, error
                    ),
                );
            }
        });
    }
}

fn bridge_tcp_connection(
    zerotier_stream: ZeroTierTcpStream,
    target_host: &str,
    target_port: u16,
) -> io::Result<()> {
    let local_stream = connect_local_target(target_host, target_port)?;
    let local_writer = local_stream.try_clone()?;
    let zerotier_stream = Arc::new(zerotier_stream);

    let zt_reader = Arc::clone(&zerotier_stream);
    let zt_to_local = thread::spawn(move || copy_zerotier_to_local(zt_reader, local_writer));

    let zt_writer = Arc::clone(&zerotier_stream);
    let local_to_zt = thread::spawn(move || copy_local_to_zerotier(local_stream, zt_writer));

    let zt_to_local_result = zt_to_local
        .join()
        .map_err(|_| io::Error::other("ZeroTier proxy reader thread panicked"))?;
    let local_to_zt_result = local_to_zt
        .join()
        .map_err(|_| io::Error::other("ZeroTier proxy writer thread panicked"))?;

    let _ = zerotier_stream.shutdown(Shutdown::Both);

    zt_to_local_result?;
    local_to_zt_result?;
    Ok(())
}

fn bridge_ftp_control_connection(
    zerotier_stream: ZeroTierTcpStream,
    target_host: &str,
    target_port: u16,
) -> io::Result<()> {
    let local_stream = connect_local_target(target_host, target_port)?;
    let local_writer = local_stream.try_clone()?;
    let zerotier_stream = Arc::new(zerotier_stream);

    let zt_reader = Arc::clone(&zerotier_stream);
    let zt_to_local = thread::spawn(move || proxy_ftp_client_to_server(zt_reader, local_writer));

    let zt_writer = Arc::clone(&zerotier_stream);
    let local_to_zt = thread::spawn(move || copy_local_to_zerotier(local_stream, zt_writer));

    let zt_to_local_result = zt_to_local
        .join()
        .map_err(|_| io::Error::other("FTP control relay thread panicked"))?;
    let local_to_zt_result = local_to_zt
        .join()
        .map_err(|_| io::Error::other("FTP control return relay thread panicked"))?;

    let _ = zerotier_stream.shutdown(Shutdown::Both);

    zt_to_local_result?;
    local_to_zt_result?;
    Ok(())
}

fn proxy_ftp_client_to_server(
    zerotier_stream: Arc<ZeroTierTcpStream>,
    mut local_writer: TcpStream,
) -> io::Result<()> {
    let mut pending = Vec::<u8>::new();
    let mut buffer = [0_u8; 4096];
    let mut reader = &*zerotier_stream;

    loop {
        match reader.read(&mut buffer) {
            Ok(0) => {
                if !pending.is_empty() {
                    local_writer.write_all(&pending)?;
                }
                let _ = local_writer.shutdown(Shutdown::Write);
                return Ok(());
            }
            Ok(n) => {
                pending.extend_from_slice(&buffer[..n]);
                while let Some(line_end) = pending.iter().position(|byte| *byte == b'\n') {
                    let line: Vec<u8> = pending.drain(..=line_end).collect();
                    let rewritten = rewrite_ftp_active_command(&line)?;
                    local_writer.write_all(&rewritten)?;
                }
            }
            Err(error) => return Err(error),
        }
    }
}

fn rewrite_ftp_active_command(line: &[u8]) -> io::Result<Vec<u8>> {
    let line_str = match std::str::from_utf8(line) {
        Ok(value) => value,
        Err(_) => return Ok(line.to_vec()),
    };
    let trimmed = line_str.trim_end_matches(['\r', '\n']);

    if let Some(addr) = parse_port_command(trimmed) {
        let relay_addr = spawn_ftp_active_relay(addr)?;
        return Ok(build_port_command(relay_addr).into_bytes());
    }

    if let Some(addr) = parse_eprt_command(trimmed) {
        let relay_addr = spawn_ftp_active_relay(addr)?;
        return Ok(build_eprt_command(relay_addr).into_bytes());
    }

    Ok(line.to_vec())
}

fn parse_port_command(line: &str) -> Option<SocketAddr> {
    let payload = line.strip_prefix("PORT ")?;
    let parts: Vec<u8> = payload
        .split(',')
        .map(str::trim)
        .map(str::parse::<u8>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    if parts.len() != 6 {
        return None;
    }
    let ip = Ipv4Addr::new(parts[0], parts[1], parts[2], parts[3]);
    let port = ((parts[4] as u16) << 8) | (parts[5] as u16);
    Some(SocketAddr::new(IpAddr::V4(ip), port))
}

fn parse_eprt_command(line: &str) -> Option<SocketAddr> {
    let payload = line.strip_prefix("EPRT ")?;
    let mut parts = payload.split('|');
    let _ = parts.next()?;
    let proto = parts.next()?;
    let ip = parts.next()?;
    let port = parts.next()?.parse::<u16>().ok()?;
    match proto {
        "1" => Some(SocketAddr::new(IpAddr::V4(ip.parse().ok()?), port)),
        "2" => Some(SocketAddr::new(IpAddr::V6(ip.parse().ok()?), port)),
        _ => None,
    }
}

fn build_port_command(addr: SocketAddr) -> String {
    let ip = match addr.ip() {
        IpAddr::V4(ipv4) => ipv4,
        IpAddr::V6(_) => Ipv4Addr::LOCALHOST,
    };
    let [a, b, c, d] = ip.octets();
    let port = addr.port();
    format!("PORT {a},{b},{c},{d},{},{}\r\n", port >> 8, port & 0xFF)
}

fn build_eprt_command(addr: SocketAddr) -> String {
    format!("EPRT |1|127.0.0.1|{}|\r\n", addr.port())
}

fn spawn_ftp_active_relay(remote_addr: SocketAddr) -> io::Result<SocketAddr> {
    let listener = LocalTcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let local_addr = listener.local_addr()?;
    thread::spawn(move || run_ftp_active_relay(listener, remote_addr));
    Ok(local_addr)
}

fn run_ftp_active_relay(listener: LocalTcpListener, remote_addr: SocketAddr) {
    if let Err(error) = listener.set_nonblocking(true) {
        yh_console_log::yhlog(
            "warning",
            &format!(
                "FTP active relay failed to set nonblocking listener: {}",
                error
            ),
        );
        return;
    }

    let start = std::time::Instant::now();
    loop {
        match listener.accept() {
            Ok((local_stream, _)) => {
                match ZeroTierTcpStream::connect(remote_addr) {
                    Ok(zerotier_stream) => {
                        if let Err(error) = bridge_local_and_zerotier(local_stream, zerotier_stream)
                        {
                            yh_console_log::yhlog(
                                "warning",
                                &format!("FTP active relay failed for {}: {}", remote_addr, error),
                            );
                        }
                    }
                    Err(error) => {
                        yh_console_log::yhlog(
                            "warning",
                            &format!(
                                "FTP active relay failed to connect ZeroTier peer {}: {}",
                                remote_addr, error
                            ),
                        );
                    }
                }
                return;
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                if start.elapsed() > Duration::from_secs(FTP_ACTIVE_RELAY_ACCEPT_TIMEOUT_SECS) {
                    yh_console_log::yhlog(
                        "warning",
                        &format!(
                            "FTP active relay timed out waiting for local FTP server to connect for {}",
                            remote_addr
                        ),
                    );
                    return;
                }
                thread::sleep(Duration::from_millis(20));
            }
            Err(error) => {
                yh_console_log::yhlog(
                    "warning",
                    &format!(
                        "FTP active relay accept failed for {}: {}",
                        remote_addr, error
                    ),
                );
                return;
            }
        }
    }
}

fn bridge_local_and_zerotier(
    local_stream: TcpStream,
    zerotier_stream: ZeroTierTcpStream,
) -> io::Result<()> {
    let local_writer = local_stream.try_clone()?;
    let zerotier_stream = Arc::new(zerotier_stream);

    let zt_reader = Arc::clone(&zerotier_stream);
    let zt_to_local = thread::spawn(move || copy_zerotier_to_local(zt_reader, local_writer));

    let zt_writer = Arc::clone(&zerotier_stream);
    let local_to_zt = thread::spawn(move || copy_local_to_zerotier(local_stream, zt_writer));

    let zt_to_local_result = zt_to_local
        .join()
        .map_err(|_| io::Error::other("FTP active ZeroTier->local relay panicked"))?;
    let local_to_zt_result = local_to_zt
        .join()
        .map_err(|_| io::Error::other("FTP active local->ZeroTier relay panicked"))?;

    let _ = zerotier_stream.shutdown(Shutdown::Both);
    zt_to_local_result?;
    local_to_zt_result?;
    Ok(())
}

fn connect_local_target(target_host: &str, target_port: u16) -> io::Result<TcpStream> {
    let candidates = resolve_local_targets(target_host, target_port)?;
    let mut last_error = None;

    for candidate in candidates {
        match TcpStream::connect_timeout(
            &candidate,
            Duration::from_secs(LOCAL_CONNECT_TIMEOUT_SECS),
        ) {
            Ok(stream) => return Ok(stream),
            Err(error) => last_error = Some(error),
        }
    }

    Err(last_error.unwrap_or_else(|| {
        io::Error::new(ErrorKind::AddrNotAvailable, "target address not resolved")
    }))
}

fn resolve_local_targets(target_host: &str, target_port: u16) -> io::Result<Vec<SocketAddr>> {
    let trimmed = target_host.trim();
    let hosts: Vec<&str> = if trimmed.is_empty() || trimmed == "0.0.0.0" {
        vec!["127.0.0.1", "::1"]
    } else if trimmed == "::" || trimmed == "[::]" {
        vec!["::1", "127.0.0.1"]
    } else {
        vec![trimmed]
    };

    let mut addrs = Vec::new();
    for host in hosts {
        addrs.extend((host, target_port).to_socket_addrs()?);
    }

    if addrs.is_empty() {
        return Err(io::Error::new(
            ErrorKind::AddrNotAvailable,
            "target address not resolved",
        ));
    }

    Ok(addrs)
}

fn copy_zerotier_to_local(
    zerotier_stream: Arc<ZeroTierTcpStream>,
    mut local_writer: TcpStream,
) -> io::Result<()> {
    let mut buffer = [0_u8; 16 * 1024];
    let mut reader = &*zerotier_stream;
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => {
                let _ = local_writer.shutdown(Shutdown::Write);
                return Ok(());
            }
            Ok(n) => {
                local_writer.write_all(&buffer[..n])?;
            }
            Err(error) => return Err(error),
        }
    }
}

fn copy_local_to_zerotier(
    mut local_reader: TcpStream,
    zerotier_stream: Arc<ZeroTierTcpStream>,
) -> io::Result<()> {
    let mut buffer = [0_u8; 16 * 1024];
    let mut writer = &*zerotier_stream;
    loop {
        match local_reader.read(&mut buffer) {
            Ok(0) => {
                let _ = zerotier_stream.shutdown(Shutdown::Write);
                return Ok(());
            }
            Ok(n) => {
                writer.write_all(&buffer[..n])?;
            }
            Err(error) => return Err(error),
        }
    }
}

fn wake_proxy_listener(listen_ip: &str, listen_port: u16) {
    let _ = ZeroTierTcpStream::connect((listen_ip, listen_port));
}
