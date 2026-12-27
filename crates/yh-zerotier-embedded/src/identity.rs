use crate::state::ZeroTierGenerateKeypairResponse;

#[cfg(feature = "libzt-runtime")]
pub fn generate_keypair() -> Result<ZeroTierGenerateKeypairResponse, String> {
    let pair = libzt::node::generate_keypair()?;
    Ok(ZeroTierGenerateKeypairResponse {
        identity_public: pair.public_key,
        identity_secret: pair.secret_key,
        node_id: pair.node_id,
    })
}

#[cfg(not(feature = "libzt-runtime"))]
pub fn generate_keypair() -> Result<ZeroTierGenerateKeypairResponse, String> {
    use rand::{RngCore, rng};

    fn random_hex(bytes: usize) -> String {
        let mut buf = vec![0_u8; bytes];
        rng().fill_bytes(&mut buf);
        hex::encode(buf)
    }

    let identity_public = random_hex(32);
    let identity_secret = random_hex(64);
    let node_id = identity_public.chars().take(10).collect::<String>();
    Ok(ZeroTierGenerateKeypairResponse {
        identity_public,
        identity_secret,
        node_id,
    })
}
