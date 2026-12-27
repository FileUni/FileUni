use crate::server::YhFtpServer;
use crate::session::{AuthState, FtpSession};
use tokio::io::AsyncWriteExt;
impl YhFtpServer {
    pub async fn handle_user<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
    ) -> anyhow::Result<()> {
        session.auth_state = AuthState::WaitingForPass(args.to_string());
        writer.write_all(b"331 Password required\r\n").await?;
        Ok(())
    }
    pub async fn handle_pass<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
    ) -> anyhow::Result<()> {
        if let AuthState::WaitingForPass(ref user) = session.auth_state {
            let client_ip = session.peer_addr.ip();
            if let Some(auth_user) = self.authenticator.authenticate(client_ip, user, args).await {
                session.auth_state = AuthState::Authenticated {
                    user_id: auth_user.user_id,
                    role_id: auth_user.role_id,
                };
                writer.write_all(b"230 User logged in, proceed\r\n").await?;
            } else {
                writer.write_all(b"530 Login incorrect\r\n").await?;
            }
        } else {
            writer.write_all(b"503 Login with USER first\r\n").await?;
        }
        Ok(())
    }
    pub async fn handle_rein<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
    ) -> anyhow::Result<()> {
        session.auth_state = AuthState::WaitingForUser;
        session.current_dir = "/".to_string();
        session.restart_pos = 0;
        session.data_listener = None;
        session.active_addr = None;
        session.data_connection_used = false;
        session.reset_abort();
        writer
            .write_all(format!("220 {}\r\n", self.greeting).as_bytes())
            .await?;
        Ok(())
    }
}
