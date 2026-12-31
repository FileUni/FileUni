use super::config::{TelegramConnectorConfig, TelegramProxyMode};
use futures::{SinkExt, StreamExt};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Socks5Target {
    pub host: String,
    pub port: u16,
}

pub fn parse_socks5_request(bytes: &[u8]) -> io::Result<Socks5Target> {
    if bytes.len() < 4 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "socks5 request is too short",
        ));
    }
    if bytes[0] != 0x05 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "socks5 version must be 5",
        ));
    }
    if bytes[1] != 0x01 {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "only socks5 CONNECT is supported",
        ));
    }
    let (host, consumed) = match bytes[3] {
        0x01 => {
            if bytes.len() < 10 {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "socks5 ipv4 request is too short",
                ));
            }
            (
                IpAddr::V4(Ipv4Addr::new(bytes[4], bytes[5], bytes[6], bytes[7])).to_string(),
                8,
            )
        }
        0x03 => {
            if bytes.len() < 5 {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "socks5 domain request is too short",
                ));
            }
            let len = bytes[4] as usize;
            if bytes.len() < 5 + len + 2 {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "socks5 domain request is too short",
                ));
            }
            let host = String::from_utf8(bytes[5..5 + len].to_vec()).map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "socks5 domain is not utf-8")
            })?;
            (host, 5 + len)
        }
        0x04 => {
            if bytes.len() < 22 {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "socks5 ipv6 request is too short",
                ));
            }
            let mut octets = [0u8; 16];
            octets.copy_from_slice(&bytes[4..20]);
            (IpAddr::V6(Ipv6Addr::from(octets)).to_string(), 20)
        }
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "unsupported socks5 address type",
            ));
        }
    };
    if bytes.len() < consumed + 2 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "socks5 request port is missing",
        ));
    }
    let port = u16::from_be_bytes([bytes[consumed], bytes[consumed + 1]]);
    Ok(Socks5Target { host, port })
}

pub fn build_web_proxy_hello(secret: &str, target: &Socks5Target) -> String {
    serde_json::json!({
        "secret": secret,
        "host": target.host,
        "port": target.port,
    })
    .to_string()
}

pub fn parse_web_proxy_reply(text: &str) -> io::Result<()> {
    let value: serde_json::Value = serde_json::from_str(text).map_err(|err| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("web proxy reply is not json: {err}"),
        )
    })?;
    if value.get("ok").and_then(|ok| ok.as_bool()) == Some(true) {
        return Ok(());
    }
    let message = value
        .get("error")
        .and_then(|error| error.as_str())
        .unwrap_or("web proxy rejected the connection");
    Err(io::Error::new(io::ErrorKind::ConnectionRefused, message.to_string()))
}

pub struct TelegramBridge {
    pub socks5_url: String,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for TelegramBridge {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub async fn start_bridge(config: &TelegramConnectorConfig) -> io::Result<TelegramBridge> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let addr = listener.local_addr()?;
    let config = Arc::new(config.clone());
    let task = tokio::spawn(async move {
        loop {
            let accepted = listener.accept().await;
            let Ok((stream, _)) = accepted else {
                break;
            };
            let config = Arc::clone(&config);
            tokio::spawn(async move {
                let _ = handle_socks5_client(stream, config).await;
            });
        }
    });
    Ok(TelegramBridge {
        socks5_url: format!("socks5://{addr}"),
        task,
    })
}

async fn read_exact_vec(stream: &mut TcpStream, len: usize) -> io::Result<Vec<u8>> {
    let mut buf = vec![0u8; len];
    stream.read_exact(&mut buf).await?;
    Ok(buf)
}

async fn handle_socks5_client(
    mut stream: TcpStream,
    config: Arc<TelegramConnectorConfig>,
) -> io::Result<()> {
    let greeting = read_exact_vec(&mut stream, 2).await?;
    if greeting[0] != 0x05 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "socks5 greeting version must be 5",
        ));
    }
    let methods = read_exact_vec(&mut stream, greeting[1] as usize).await?;
    if !methods.contains(&0x00) {
        stream.write_all(&[0x05, 0xff]).await?;
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "socks5 client does not offer no-auth",
        ));
    }
    stream.write_all(&[0x05, 0x00]).await?;
    let head = read_exact_vec(&mut stream, 4).await?;
    let mut request = head.clone();
    match head[3] {
        0x01 => request.extend(read_exact_vec(&mut stream, 6).await?),
        0x03 => {
            let len = read_exact_vec(&mut stream, 1).await?;
            let domain_len = len[0] as usize;
            request.extend(len);
            request.extend(read_exact_vec(&mut stream, domain_len + 2).await?);
        }
        0x04 => request.extend(read_exact_vec(&mut stream, 18).await?),
        _ => {
            stream
                .write_all(&[0x05, 0x08, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                .await?;
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "unsupported socks5 address type",
            ));
        }
    }
    let target = parse_socks5_request(&request)?;
    match config.proxy_mode {
        TelegramProxyMode::Direct => {
            let mut upstream = TcpStream::connect((target.host.as_str(), target.port)).await?;
            stream
                .write_all(&[0x05, 0x00, 0x00, 0x01, 127, 0, 0, 1, 0, 0])
                .await?;
            tokio::io::copy_bidirectional(&mut stream, &mut upstream).await?;
            Ok(())
        }
        TelegramProxyMode::Socks5 => {
            let socks5_url = config.socks5_url.as_deref().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "socks5_url is not configured")
            })?;
            let mut upstream = connect_via_socks5(socks5_url, &target).await?;
            stream
                .write_all(&[0x05, 0x00, 0x00, 0x01, 127, 0, 0, 1, 0, 0])
                .await?;
            tokio::io::copy_bidirectional(&mut stream, &mut upstream).await?;
            Ok(())
        }
        TelegramProxyMode::Web => relay_via_web_proxy(stream, &config, &target).await,
    }
}

type Socks5Upstream = (String, u16, Option<(String, String)>);

fn parse_socks5_url(url: &str) -> io::Result<Socks5Upstream> {
    let rest = url.strip_prefix("socks5://").ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "socks5_url must start with socks5://")
    })?;
    let (auth, host_port) = match rest.rsplit_once('@') {
        Some((auth, host_port)) => (Some(auth), host_port),
        None => (None, rest),
    };
    let (host, port) = host_port.rsplit_once(':').ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "socks5_url must include a port")
    })?;
    let port = port.parse::<u16>().map_err(|_| {
        io::Error::new(io::ErrorKind::InvalidInput, "socks5_url port is invalid")
    })?;
    let credentials = auth.map(|auth| match auth.split_once(':') {
        Some((user, password)) => (user.to_string(), password.to_string()),
        None => (auth.to_string(), String::new()),
    });
    Ok((
        host.trim_matches(|ch| ch == '[' || ch == ']').to_string(),
        port,
        credentials,
    ))
}

pub async fn connect_via_socks5(url: &str, target: &Socks5Target) -> io::Result<TcpStream> {
    let (host, port, credentials) = parse_socks5_url(url)?;
    let mut stream = TcpStream::connect((host.as_str(), port)).await?;
    if credentials.is_some() {
        stream.write_all(&[0x05, 0x02, 0x00, 0x02]).await?;
    } else {
        stream.write_all(&[0x05, 0x01, 0x00]).await?;
    }
    let reply = read_exact_vec(&mut stream, 2).await?;
    if reply[0] != 0x05 || reply[1] == 0xff {
        return Err(io::Error::new(
            io::ErrorKind::ConnectionRefused,
            "upstream socks5 rejected authentication methods",
        ));
    }
    if reply[1] == 0x02 {
        let (user, password) = credentials.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "upstream socks5 requires credentials",
            )
        })?;
        let mut auth = vec![0x01, user.len() as u8];
        auth.extend(user.as_bytes());
        auth.push(password.len() as u8);
        auth.extend(password.as_bytes());
        stream.write_all(&auth).await?;
        let auth_reply = read_exact_vec(&mut stream, 2).await?;
        if auth_reply[1] != 0x00 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "upstream socks5 authentication failed",
            ));
        }
    }
    let mut request = vec![0x05, 0x01, 0x00];
    if let Ok(ip) = target.host.parse::<Ipv4Addr>() {
        request.push(0x01);
        request.extend(ip.octets());
    } else if let Ok(ip) = target.host.parse::<Ipv6Addr>() {
        request.push(0x04);
        request.extend(ip.octets());
    } else {
        request.push(0x03);
        request.push(target.host.len() as u8);
        request.extend(target.host.as_bytes());
    }
    request.extend(target.port.to_be_bytes());
    stream.write_all(&request).await?;
    let head = read_exact_vec(&mut stream, 4).await?;
    if head[1] != 0x00 {
        return Err(io::Error::new(
            io::ErrorKind::ConnectionRefused,
            format!("upstream socks5 connect failed with code {}", head[1]),
        ));
    }
    let rest_len = match head[3] {
        0x01 => 6,
        0x04 => 18,
        0x03 => {
            let len = read_exact_vec(&mut stream, 1).await?;
            len[0] as usize + 2
        }
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "upstream socks5 reply address type is invalid",
            ));
        }
    };
    let _ = read_exact_vec(&mut stream, rest_len).await?;
    Ok(stream)
}

async fn relay_via_web_proxy(
    mut stream: TcpStream,
    config: &TelegramConnectorConfig,
    target: &Socks5Target,
) -> io::Result<()> {
    let url = config.web_proxy_url.as_deref().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "web_proxy_url is not configured")
    })?;
    let secret = config.web_proxy_secret.as_deref().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "web_proxy_secret is not configured",
        )
    })?;
    let _ = yh_rust_crypto::install_default_provider();
    let (mut ws, _) = tokio_tungstenite::connect_async(url)
        .await
        .map_err(|err| io::Error::new(io::ErrorKind::ConnectionRefused, err.to_string()))?;
    ws.send(Message::Text(build_web_proxy_hello(secret, target).into()))
        .await
        .map_err(|err| io::Error::new(io::ErrorKind::BrokenPipe, err.to_string()))?;
    let first = ws
        .next()
        .await
        .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "web proxy closed"))?
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err.to_string()))?;
    let mut pending: Vec<u8> = Vec::new();
    match first {
        Message::Text(text) => parse_web_proxy_reply(&text)?,
        Message::Binary(data) => pending = data.to_vec(),
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "web proxy sent an unexpected first frame",
            ));
        }
    }
    stream
        .write_all(&[0x05, 0x00, 0x00, 0x01, 127, 0, 0, 1, 0, 0])
        .await?;
    if !pending.is_empty() {
        stream.write_all(&pending).await?;
    }
    let (mut read_half, mut write_half) = stream.into_split();
    let (mut ws_write, mut ws_read) = ws.split();
    let upload = tokio::spawn(async move {
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            match read_half.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if ws_write
                        .send(Message::Binary(buf[..n].to_vec().into()))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
            }
        }
        let _ = ws_write.close().await;
    });
    while let Some(frame) = ws_read.next().await {
        match frame {
            Ok(Message::Binary(data)) => {
                if write_half.write_all(&data).await.is_err() {
                    break;
                }
            }
            Ok(Message::Text(text)) => {
                if write_half.write_all(text.as_bytes()).await.is_err() {
                    break;
                }
            }
            Ok(Message::Ping(data)) => {
                let _ = data;
            }
            Ok(Message::Close(_)) | Err(_) => break,
            _ => {}
        }
    }
    upload.abort();
    Ok(())
}

pub fn socks5_addr_from_url(url: &str) -> io::Result<SocketAddr> {
    let (host, port, _) = parse_socks5_url(url)?;
    let ip = host.parse::<IpAddr>().map_err(|_| {
        io::Error::new(io::ErrorKind::InvalidInput, "socks5 host must be an ip address")
    })?;
    Ok(SocketAddr::new(ip, port))
}
