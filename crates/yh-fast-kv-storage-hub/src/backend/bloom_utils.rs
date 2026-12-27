use crate::error::CacheError;
use murmur3::murmur3_x64_128;
use std::io::Cursor;
#[derive(Debug, Clone, Copy)]
pub struct BloomParams {
    pub bitmap_size: u64,
    pub num_hashes: u32,
}
impl BloomParams {

    pub fn new(capacity: u32, error_rate: f64) -> Self {
        let n = capacity as f64;
        let p = error_rate;

        let m = -(n * p.ln()) / (2.0f64.ln().powi(2));

        let k = (m / n) * 2.0f64.ln();
        Self {
            bitmap_size: m.ceil() as u64,
            num_hashes: k.ceil() as u32,
        }
    }

    pub fn default_params() -> Self {
        Self::new(1_000_000, 0.01)
    }
}

pub fn get_bloom_offsets(
    item: &str,
    bitmap_size: u64,
    num_hashes: u32,
) -> Result<Vec<u64>, CacheError> {
    let hash = murmur3_x64_128(&mut Cursor::new(item), 0)
        .map_err(|err| CacheError::Internal(format!("Failed to hash bloom item: {}", err)))?;
    let h1 = hash as u64;
    let h2 = (hash >> 64) as u64;
    let mut offsets = Vec::with_capacity(num_hashes as usize);
    for i in 0..num_hashes {


        let idx = (h1.wrapping_add((i as u64).wrapping_mul(h2))) % bitmap_size;
        offsets.push(idx);
    }
    Ok(offsets)
}


pub fn get_check_script(offsets: &[u64]) -> String {
    let mut script = String::from("local exists = 1;");
    for offset in offsets.iter() {
        script.push_str(&format!(
            " if redis.call('GETBIT', KEYS[1], {}) == 0 then exists = 0; break; end;",
            offset
        ));
    }
    script.push_str(" return exists;");
    script
}
