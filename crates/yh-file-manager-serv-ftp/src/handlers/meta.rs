use crate::server::YhFtpServer;
use crate::session::{AuthState, FtpSession};
use futures_util::StreamExt;
use tokio::io::AsyncWriteExt;
impl YhFtpServer {
    pub async fn handle_feat<W: AsyncWriteExt + Unpin>(
        &self,
        writer: &mut W,
    ) -> anyhow::Result<()> {
        writer
            .write_all(b"211-Features:\r\n UTF8\r\n PASV\r\n EPSV\r\n PORT\r\n EPRT\r\n SIZE\r\n REST STREAM\r\n APPE\r\n ABOR\r\n MLST type*;size*;modify*;perm*;UNIX.mode*;UNIX.owner*;UNIX.group*;\r\n MLSD\r\n MDTM\r\n TVFS\r\n MFMT\r\n HASH MD5;SHA-1;SHA-256;SHA-512\r\n211 End\r\n")
            .await?;
        Ok(())
    }
    pub async fn handle_hash<W: AsyncWriteExt + Unpin>(
        &self,
        session: &mut FtpSession,
        writer: &mut W,
        args: &str,
        algo: &str,
    ) -> anyhow::Result<()> {
        use md5::Md5;
        use sha1::Sha1;
        use sha2::Digest;
        use sha2::{Sha256, Sha512};
        let path = session.absolute_path(args);
        if let AuthState::Authenticated {
            ref user_id,
            ref role_id,
        } = session.auth_state
        {
            let engine = session.build_storage(user_id, role_id).await?;
            match engine.read_stream(&path).await {
                Ok((mut stream, _meta)) => {
                    let hash_hex = match algo {
                        "MD5" => {
                            let mut hasher = Md5::new();
                            while let Some(chunk_res) = stream.next().await {
                                match chunk_res {
                                    Ok(chunk) => hasher.update(&chunk),
                                    Err(e) => {
                                        writer
                                            .write_all(
                                                format!("451 Read error during hashing: {}\r\n", e)
                                                    .as_bytes(),
                                            )
                                            .await?;
                                        return Ok(());
                                    }
                                }
                            }
                            format!("{:x}", hasher.finalize())
                        }
                        "SHA1" => {
                            let mut hasher = Sha1::new();
                            while let Some(chunk_res) = stream.next().await {
                                match chunk_res {
                                    Ok(chunk) => hasher.update(&chunk),
                                    Err(e) => {
                                        writer
                                            .write_all(
                                                format!("451 Read error during hashing: {}\r\n", e)
                                                    .as_bytes(),
                                            )
                                            .await?;
                                        return Ok(());
                                    }
                                }
                            }
                            format!("{:x}", hasher.finalize())
                        }
                        "SHA256" => {
                            let mut hasher = Sha256::new();
                            while let Some(chunk_res) = stream.next().await {
                                match chunk_res {
                                    Ok(chunk) => hasher.update(&chunk),
                                    Err(e) => {
                                        writer
                                            .write_all(
                                                format!("451 Read error during hashing: {}\r\n", e)
                                                    .as_bytes(),
                                            )
                                            .await?;
                                        return Ok(());
                                    }
                                }
                            }
                            format!("{:x}", hasher.finalize())
                        }
                        "SHA512" => {
                            let mut hasher = Sha512::new();
                            while let Some(chunk_res) = stream.next().await {
                                match chunk_res {
                                    Ok(chunk) => hasher.update(&chunk),
                                    Err(e) => {
                                        writer
                                            .write_all(
                                                format!("451 Read error during hashing: {}\r\n", e)
                                                    .as_bytes(),
                                            )
                                            .await?;
                                        return Ok(());
                                    }
                                }
                            }
                            format!("{:x}", hasher.finalize())
                        }
                        _ => {
                            writer
                                .write_all(b"501 Unsupported hash algorithm\r\n")
                                .await?;
                            return Ok(());
                        }
                    };
                    writer
                        .write_all(format!("213 {}\r\n", hash_hex).as_bytes())
                        .await?;
                }
                Err(e) => {
                    writer
                        .write_all(
                            format!("550 Failed to open file for hashing: {}\r\n", e).as_bytes(),
                        )
                        .await?;
                }
            }
        }
        Ok(())
    }
    pub async fn handle_type<W: AsyncWriteExt + Unpin>(
        &self,
        writer: &mut W,
        args: &str,
    ) -> anyhow::Result<()> {
        let mode = args
            .split_whitespace()
            .next()
            .map(str::to_uppercase)
            .unwrap_or_default();
        if mode == "I" || mode == "L" {
            writer.write_all(b"200 Type set to I\r\n").await?;
        } else if mode == "A" {
            writer.write_all(b"200 Type set to A\r\n").await?;
        } else {
            writer.write_all(b"504 Type not supported\r\n").await?;
        }
        Ok(())
    }
}
