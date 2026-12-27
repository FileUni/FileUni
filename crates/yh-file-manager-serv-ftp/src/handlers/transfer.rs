use crate::server::YhFtpServer;
use crate::session::FtpSession;
use std::net::SocketAddr;
use tokio::io::AsyncWriteExt;
impl YhFtpServer {
    pub async fn handle_pasv<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        epsv: bool,
    ) -> anyhow::Result<()> {
        use rand::Rng;
        use std::net::IpAddr;
        use tokio::net::TcpListener;
        let mut data_listener = None;
        let mut last_error: Option<std::io::Error> = None;
        let port_count = self
            .passive_ports
            .end
            .saturating_sub(self.passive_ports.start);
        if port_count == 0 {
            writer
                .write_all(b"425 No passive ports configured\r\n")
                .await?;
            return Ok(());
        }
        for _ in 0..5 {
            let offset = rand::thread_rng().gen_range(0..port_count);
            let port = self.passive_ports.start + offset;
            match TcpListener::bind((self.passive_bind_host, port)).await {
                Ok(listener) => {
                    data_listener = Some(listener);
                    break;
                }
                Err(e) => {
                    last_error = Some(e);
                    continue;
                }
            }
        }
        let data_listener: TcpListener = if let Some(l) = data_listener {
            l
        } else {
            let e = match last_error {
                Some(err) => anyhow::anyhow!(err),
                None => anyhow::anyhow!("All passive ports in use"),
            };
            yh_console_log::yhlog(
                "warn",
                &format!(
                    "Failed to bind passive port for {}: {}",
                    session.peer_addr, e
                ),
            );
            writer
                .write_all(b"425 No passive ports available\r\n")
                .await?;
            return Ok(());
        };
        let data_addr = data_listener.local_addr()?;
        let port = data_addr.port();
        session.data_listener = Some(data_listener);
        session.active_addr = None;
        if epsv {
            writer
                .write_all(
                    format!("229 Entering Extended Passive Mode (|||{}|)\r\n", port).as_bytes(),
                )
                .await?;
        } else {
            let ip = match self.passive_host {
                IpAddr::V4(v4) => v4.octets(),
                IpAddr::V6(_) => {
                    yh_console_log::yhlog(
                        "warn",
                        &format!(
                            "PASV command rejected for {}: passive_host is IPv6, use EPSV instead",
                            session.peer_addr
                        ),
                    );
                    writer
                        .write_all(b"425 PASV not available for IPv6, use EPSV instead\r\n")
                        .await?;
                    return Ok(());
                }
            };
            let [ip0, ip1, ip2, ip3] = ip;
            writer
                .write_all(
                    format!(
                        "227 Entering Passive Mode ({},{},{},{},{},{})\r\n",
                        ip0,
                        ip1,
                        ip2,
                        ip3,
                        port >> 8,
                        port & 0xFF
                    )
                    .as_bytes(),
                )
                .await?;
        }
        Ok(())
    }
    pub async fn handle_port<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
        eprt: bool,
    ) -> anyhow::Result<()> {
        use std::net::{IpAddr, Ipv4Addr};
        let client_ip = session.peer_addr.ip();
        let strict_ip_check = self.strict_active_ip_check;
        if eprt {
            let mut parts = args.split('|');
            let _prefix = parts.next();
            let proto = parts.next();
            let ip_str = parts.next();
            let port_str = parts.next();
            if let (Some(proto), Some(ip_str), Some(port_str)) = (proto, ip_str, port_str) {
                if proto == "1" {
                    if let Ok(ip) = ip_str.parse::<Ipv4Addr>() {
                        if strict_ip_check && IpAddr::V4(ip) != client_ip {
                            yh_console_log::yhlog(
                                "warn",
                                &format!(
                                    "FTP EPRT rejected: target IP {} does not match client IP {}",
                                    ip, client_ip
                                ),
                            );
                            writer
                                .write_all(b"501 EPRT IP must match client IP\r\n")
                                .await?;
                            return Ok(());
                        }
                        if let Ok(port) = port_str.parse::<u16>() {
                            session.active_addr = Some(SocketAddr::new(IpAddr::V4(ip), port));
                            session.data_listener = None;
                            writer.write_all(b"200 EPRT OK\r\n").await?;
                        } else {
                            writer.write_all(b"501 Invalid port\r\n").await?;
                        }
                    } else {
                        writer.write_all(b"501 Invalid IP address\r\n").await?;
                    }
                } else if proto == "2" {
                    if let Ok(ip) = ip_str.parse::<std::net::Ipv6Addr>() {
                        if strict_ip_check && IpAddr::V6(ip) != client_ip {
                            yh_console_log::yhlog(
                                "warn",
                                &format!(
                                    "FTP EPRT rejected: target IP {} does not match client IP {}",
                                    ip, client_ip
                                ),
                            );
                            writer
                                .write_all(b"501 EPRT IP must match client IP\r\n")
                                .await?;
                            return Ok(());
                        }
                        if let Ok(port) = port_str.parse::<u16>() {
                            session.active_addr = Some(SocketAddr::new(IpAddr::V6(ip), port));
                            session.data_listener = None;
                            writer.write_all(b"200 EPRT OK\r\n").await?;
                        } else {
                            writer.write_all(b"501 Invalid port\r\n").await?;
                        }
                    } else {
                        writer.write_all(b"501 Invalid IP address\r\n").await?;
                    }
                } else {
                    writer.write_all(b"522 Protocol not supported\r\n").await?;
                }
            } else {
                writer.write_all(b"501 Invalid EPRT format\r\n").await?;
            }
        } else {
            let mut vals = args.split(',').filter_map(|s| s.parse::<u8>().ok());
            let v0 = vals.next();
            let v1 = vals.next();
            let v2 = vals.next();
            let v3 = vals.next();
            let v4 = vals.next();
            let v5 = vals.next();
            if vals.next().is_none()
                && let (Some(v0), Some(v1), Some(v2), Some(v3), Some(v4), Some(v5)) =
                    (v0, v1, v2, v3, v4, v5)
            {
                let ip = Ipv4Addr::new(v0, v1, v2, v3);
                if strict_ip_check && IpAddr::V4(ip) != client_ip {
                    yh_console_log::yhlog(
                        "warn",
                        &format!(
                            "FTP PORT rejected: target IP {} does not match client IP {}",
                            ip, client_ip
                        ),
                    );
                    writer
                        .write_all(b"501 PORT IP must match client IP\r\n")
                        .await?;
                    return Ok(());
                }
                let port = ((v4 as u16) << 8) | (v5 as u16);
                session.active_addr = Some(SocketAddr::new(IpAddr::V4(ip), port));
                session.data_listener = None;
                writer.write_all(b"200 PORT OK\r\n").await?;
            } else {
                writer.write_all(b"501 Error\r\n").await?;
            }
        }
        Ok(())
    }
    pub async fn handle_rest<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
    ) -> anyhow::Result<()> {
        if let Ok(pos) = args.parse::<u64>() {
            session.restart_pos = pos;
            writer
                .write_all(
                    format!("350 Restarting at {}. Send STORE or RETRIEVE.\r\n", pos).as_bytes(),
                )
                .await?;
        } else {
            writer
                .write_all(b"501 Invalid restart position\r\n")
                .await?;
        }
        Ok(())
    }
}
