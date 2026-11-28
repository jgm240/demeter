//! Setting the lock-screen password from Settings (the shell checks it; see diomedes::lock).
use seed::{settings, sha256};

pub fn set(pw: &str) {
    if pw.is_empty() {
        settings::set("lock_hash", "");
    } else {
        let salt = format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(1));
        settings::set("lock_hash", &sha256::hash_password(pw, &salt[salt.len().saturating_sub(12)..]));
    }
}
