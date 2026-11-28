//! A process-wide text clipboard shared by all apps. Hosts sync it with the system clipboard.
use std::sync::Mutex;

static CLIP: Mutex<String> = Mutex::new(String::new());
static HISTORY: Mutex<Vec<String>> = Mutex::new(Vec::new());
const HISTORY_MAX: usize = 20;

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
    remember(text);
}

fn remember(text: &str) {
    if text.trim().is_empty() {
        return;
    }
    if let Ok(mut h) = HISTORY.lock() {
        h.retain(|t| t != text);
        h.insert(0, text.chars().take(2000).collect());
        h.truncate(HISTORY_MAX);
    }
}

/// The most recent distinct clips, newest first (at most 20).
pub fn history() -> Vec<String> {
    HISTORY.lock().map(|h| h.clone()).unwrap_or_default()
}

pub fn clear_history() {
    if let Ok(mut h) = HISTORY.lock() {
        h.clear();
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

    #[test]
    fn history_keeps_distinct_recent_clips_newest_first() {
        let _g = TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        clear_history();
        set("one");
        set("two");
        set("one"); // moves to the front instead of duplicating
        set("   "); // blank clips are not remembered
        assert_eq!(history(), vec!["one".to_string(), "two".to_string()]);
        for i in 0..30 {
            set(&format!("clip {}", i));
        }
        let h = history();
        assert_eq!(h.len(), 20);
        assert_eq!(h[0], "clip 29");
        clear_history();
        assert!(history().is_empty());
    }
}
