use crate::server::YhFtpServer;
use crate::session::{AuthState, FtpSession};
use tokio::io::AsyncWriteExt;
impl YhFtpServer {
    pub async fn handle_cwd<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
    ) -> anyhow::Result<()> {
        let target = session.absolute_path(args);
        if let AuthState::Authenticated {
            ref user_id,
            ref role_id,
        } = session.auth_state
        {
            let engine = session.build_storage(user_id, role_id).await?;
            match engine.stat(&target).await {
                Ok(info) => {
                    if info.is_dir {
                        session.current_dir = target;
                        writer.write_all(b"250 OK\r\n").await?;
                    } else {
                        writer.write_all(b"550 Not a directory\r\n").await?;
                    }
                }
                Err(_) => {
                    writer.write_all(b"550 Directory not found\r\n").await?;
                }
            }
        } else {
            writer.write_all(b"530 Not logged in\r\n").await?;
        }
        Ok(())
    }
    pub async fn handle_cdup<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
    ) -> anyhow::Result<()> {
        let mut path = std::path::PathBuf::from(&session.current_dir);
        if path.pop() {
            session.current_dir = path.to_string_lossy().into_owned();
            if session.current_dir.is_empty() || session.current_dir == "." {
                session.current_dir = "/".to_string();
            }
        }
        writer.write_all(b"250 OK\r\n").await?;
        Ok(())
    }
}
