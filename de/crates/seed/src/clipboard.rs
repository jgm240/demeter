//! A process-wide text clipboard shared by all apps. Hosts sync it with the system clipboard.
use std::sync::Mutex;

static CLIP: Mutex<String> = Mutex::new(String::new());

/// Tests in different threads share the clipboard; hold this while using it in a test.
#[doc(hidden)]
pub static TEST_GUARD: Mutex<()> = Mutex::new(());

pub fn get() -> String {
    CLIP.lock().map(|g| g.clone()).unwrap_or_default()
}

pub fn set(text: &str) {
    if let Ok(mut g) = CLIP.lock() {
        *g = text.to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let _g = TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        set("héllo\nworld");
        assert_eq!(get(), "héllo\nworld");
        set("");
        assert_eq!(get(), "");
    }
}
