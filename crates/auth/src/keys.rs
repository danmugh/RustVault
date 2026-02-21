use rand::Rng;
use sha2::{Digest, Sha256};

pub fn generate() -> (String, String, String) {
    let bytes: [u8; 32] = rand::thread_rng().gen();
    let body = hex::encode(bytes);
    let raw = format!("rv_{body}");
    let hash = hash_key(&raw);
    let prefix = format!("rv_{}…", &body[..8]);
    (raw, hash, prefix)
}

pub fn hash_key(key: &str) -> String {
    let mut h = Sha256::new();
    h.update(key.as_bytes());
    hex::encode(h.finalize())
}
