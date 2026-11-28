//! Fetching web pages for News and Weather. The standard library has no TLS, so this asks
//! `curl`; a `Fetcher` stands in for it in tests. Nothing is fetched unless an app or widget the
//! user turned on asks for it.
use std::process::Command;
use std::sync::Arc;

pub trait Fetcher: Send + Sync {
    fn get(&self, url: &str) -> Result<String, String>;
}

pub struct Curl;

/// Only these schemes are fetched (curl would also speak ftp, file, ...).
pub fn url_ok(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://")) && !url.contains(char::is_whitespace) && url.len() < 2000
}

impl Fetcher for Curl {
    fn get(&self, url: &str) -> Result<String, String> {
        if !url_ok(url) {
            return Err("not a web address".into());
        }
        if offline() {
            return Err("offline".into());
        }
        let o = Command::new("curl")
            .args(["-fsSL", "--max-time", "15", "--max-filesize", "4000000", "--proto", "=http,https", "--proto-redir", "=http,https", "-A", "DiomedesOS/0.1", url])
            .output()
            .map_err(|_| "curl is not installed".to_string())?;
        if o.status.success() {
            Ok(String::from_utf8_lossy(&o.stdout).into_owned())
        } else {
            let e = String::from_utf8_lossy(&o.stderr);
            Err(e.lines().next().unwrap_or("download failed").trim().to_string())
        }
    }
}

/// True while running tests (their binaries live in a `deps` folder) or when `DIOMEDES_OFFLINE`
/// is set: nothing then touches the network.
pub fn offline() -> bool {
    if std::env::var_os("DIOMEDES_OFFLINE").is_some() {
        return true;
    }
    std::env::current_exe().ok().and_then(|p| p.parent().and_then(|d| d.file_name()).map(|n| n == "deps")).unwrap_or(false)
}

pub fn default_fetcher() -> Arc<dyn Fetcher> {
    Arc::new(Curl)
}

/// Percent-encode `s` for use in a URL path or query.
pub fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// A fetcher for tests: serves canned pages by exact URL.
#[cfg(test)]
pub struct Fake(pub Vec<(String, Result<String, String>)>);

#[cfg(test)]
impl Fetcher for Fake {
    fn get(&self, url: &str) -> Result<String, String> {
        self.0.iter().find(|(u, _)| u == url).map(|(_, r)| r.clone()).unwrap_or_else(|| Err(format!("no page {}", url)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn urls_and_encoding() {
        assert!(url_ok("https://feeds.bbci.co.uk/news/rss.xml"));
        assert!(!url_ok("file:///etc/passwd"));
        assert!(!url_ok("ftp://x"));
        assert!(!url_ok("https://a b"));
        assert_eq!(encode("São Paulo"), "S%C3%A3o%20Paulo");
        assert_eq!(encode("a-b_c.d~"), "a-b_c.d~");
    }
    #[test]
    fn tests_never_use_the_network() {
        assert!(offline());
        assert_eq!(Curl.get("https://example.com/").unwrap_err(), "offline");
    }
}
