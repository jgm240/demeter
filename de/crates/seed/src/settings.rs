//! User settings shared by the shell and apps, saved as `key=value` lines. Reads are cheap
//! (atomics), so drawing code can call `theme::*` freely every frame.
use crate::canvas::Color;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::collections::BTreeMap;
use std::sync::Mutex;

static DARK: AtomicBool = AtomicBool::new(false);
static ACCENT: AtomicU32 = AtomicU32::new(0x4CAF50);
static ANIMATIONS: AtomicBool = AtomicBool::new(true);
static CLOCK24: AtomicBool = AtomicBool::new(false);
static VERSION: AtomicU32 = AtomicU32::new(0);
static WALLPAPER: Mutex<String> = Mutex::new(String::new());
static PATH: Mutex<Option<PathBuf>> = Mutex::new(None);
static EXTRA: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

/// Keys with their own typed accessors; everything else lives in the generic store below.
const CORE_KEYS: [&str; 5] = ["dark", "accent", "animations", "clock24", "wallpaper"];

/// Tests that change settings hold this so they don't interleave.
#[doc(hidden)]
pub static TEST_GUARD: Mutex<()> = Mutex::new(());

pub const DEFAULT_WALLPAPER: &str = "meadow";

pub fn dark() -> bool {
    DARK.load(Relaxed)
}
pub fn accent() -> Color {
    let v = ACCENT.load(Relaxed);
    Color::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
pub fn animations() -> bool {
    ANIMATIONS.load(Relaxed)
}
pub fn clock24() -> bool {
    CLOCK24.load(Relaxed)
}
pub fn wallpaper() -> String {
    match WALLPAPER.lock() {
        Ok(g) if !g.is_empty() => g.clone(),
        _ => DEFAULT_WALLPAPER.to_string(),
    }
}
/// Increases whenever any setting changes (hosts can use it to redraw).
pub fn version() -> u32 {
    VERSION.load(Relaxed)
}

fn changed() {
    VERSION.fetch_add(1, Relaxed);
    let _ = save(); // best effort: read-only disks must not break the UI
}

pub fn set_dark(v: bool) {
    DARK.store(v, Relaxed);
    changed();
}
pub fn set_accent(c: Color) {
    ACCENT.store(((c.r as u32) << 16) | ((c.g as u32) << 8) | c.b as u32, Relaxed);
    changed();
}
pub fn set_animations(v: bool) {
    ANIMATIONS.store(v, Relaxed);
    changed();
}
pub fn set_clock24(v: bool) {
    CLOCK24.store(v, Relaxed);
    changed();
}
pub fn set_wallpaper(name: &str) {
    if let Ok(mut g) = WALLPAPER.lock() {
        *g = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(40).collect();
    }
    changed();
}

/// Any other setting, as text (e.g. `search_combo`, `lock_timeout`). Keys are `[a-z0-9_]`.
pub fn get(key: &str) -> Option<String> {
    EXTRA.lock().ok().and_then(|m| m.get(key).cloned())
}
pub fn get_or(key: &str, default: &str) -> String {
    get(key).unwrap_or_else(|| default.to_string())
}
pub fn get_bool(key: &str, default: bool) -> bool {
    match get(key).as_deref() {
        Some("true") => true,
        Some("false") => false,
        _ => default,
    }
}
pub fn get_int(key: &str, default: i64) -> i64 {
    get(key).and_then(|v| v.parse().ok()).unwrap_or(default)
}
fn valid_key(k: &str) -> bool {
    !k.is_empty() && k.len() <= 40 && k.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') && !CORE_KEYS.contains(&k)
}
/// Store a setting (single line, at most 200 characters; empty removes it).
pub fn set(key: &str, value: &str) {
    if !valid_key(key) {
        return;
    }
    let v: String = value.chars().filter(|c| !c.is_control()).take(200).collect();
    if let Ok(mut m) = EXTRA.lock() {
        if v.is_empty() {
            m.remove(key);
        } else {
            m.insert(key.to_string(), v);
        }
    }
    changed();
}
pub fn set_bool(key: &str, v: bool) {
    set(key, if v { "true" } else { "false" });
}

pub fn parse_hex(s: &str) -> Option<Color> {
    let h = s.trim().trim_start_matches('#');
    let v = |i: usize, n: usize| u8::from_str_radix(h.get(i..i + n)?, 16).ok();
    match h.len() {
        6 => Some(Color::rgb(v(0, 2)?, v(2, 2)?, v(4, 2)?)),
        3 => Some(Color::rgb(v(0, 1)? * 17, v(1, 1)? * 17, v(2, 1)? * 17)),
        _ => None,
    }
}

pub fn to_hex(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

pub fn serialize() -> String {
    let mut out = format!(
        "dark={}\naccent={}\nanimations={}\nclock24={}\nwallpaper={}\n",
        dark(),
        to_hex(accent()),
        animations(),
        clock24(),
        wallpaper()
    );
    if let Ok(m) = EXTRA.lock() {
        for (k, v) in m.iter() {
            out.push_str(&format!("{}={}\n", k, v));
        }
    }
    out
}

/// Apply `key=value` lines; unknown keys and bad values are ignored.
pub fn apply(text: &str) {
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        let b = |s: &str| match s {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        };
        match k {
            "dark" => b(v).iter().for_each(|x| DARK.store(*x, Relaxed)),
            "animations" => b(v).iter().for_each(|x| ANIMATIONS.store(*x, Relaxed)),
            "clock24" => b(v).iter().for_each(|x| CLOCK24.store(*x, Relaxed)),
            "accent" => {
                if let Some(c) = parse_hex(v) {
                    ACCENT.store(((c.r as u32) << 16) | ((c.g as u32) << 8) | c.b as u32, Relaxed);
                }
            }
            "wallpaper" if !v.is_empty() => {
                if let Ok(mut g) = WALLPAPER.lock() {
                    *g = v.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(40).collect();
                }
            }
            _ if valid_key(k) => {
                if let Ok(mut m) = EXTRA.lock() {
                    let v: String = v.chars().filter(|c| !c.is_control()).take(200).collect();
                    if v.is_empty() { m.remove(k); } else { m.insert(k.to_string(), v); }
                }
            }
            _ => {}
        }
    }
    VERSION.fetch_add(1, Relaxed);
}

/// Remember where to save, and load the file if it exists.
pub fn load_from(path: &Path) {
    if let Ok(mut p) = PATH.lock() {
        *p = Some(path.to_path_buf());
    }
    if let Ok(text) = fs::read_to_string(path) {
        apply(&text);
    }
}

pub fn save() -> std::io::Result<()> {
    let path = PATH.lock().ok().and_then(|p| p.clone());
    match path {
        Some(p) => {
            if let Some(dir) = p.parent() {
                fs::create_dir_all(dir)?;
            }
            fs::write(p, serialize())
        }
        None => Ok(()),
    }
}

/// Back to the defaults and forget the file (for tests).
#[doc(hidden)]
pub fn reset_for_tests() {
    DARK.store(false, Relaxed);
    ACCENT.store(0x4CAF50, Relaxed);
    ANIMATIONS.store(true, Relaxed);
    CLOCK24.store(false, Relaxed);
    if let Ok(mut g) = WALLPAPER.lock() {
        g.clear();
    }
    if let Ok(mut p) = PATH.lock() {
        *p = None;
    }
    if let Ok(mut m) = EXTRA.lock() {
        m.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_parsing_and_formatting() {
        assert_eq!(parse_hex("#ff8800"), Some(Color::rgb(255, 136, 0)));
        assert_eq!(parse_hex("f80"), Some(Color::rgb(255, 136, 0)));
        assert_eq!(parse_hex(" #4CAF50 "), Some(Color::rgb(76, 175, 80)));
        for bad in ["", "#12", "#gggggg", "#1234567", "xyz"] {
            assert_eq!(parse_hex(bad), None, "{}", bad);
        }
        assert_eq!(to_hex(Color::rgb(1, 2, 255)), "#0102ff");
    }

    #[test]
    fn generic_settings_roundtrip_and_validation() {
        let _g = TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        reset_for_tests();
        let path = std::env::temp_dir().join(format!("settings-extra-{}/s.txt", std::process::id()));
        load_from(&path);
        set("search_combo", "ctrl+space");
        set_bool("dnd", true);
        set("lock_timeout", "5");
        set("Bad Key", "x");          // invalid keys are ignored
        set("dark", "x");             // core keys cannot be overwritten through the generic store
        assert_eq!(get("search_combo").as_deref(), Some("ctrl+space"));
        assert!(get_bool("dnd", false) && !get_bool("missing", false) && get_bool("missing", true));
        assert_eq!(get_int("lock_timeout", 0), 5);
        assert_eq!(get_int("search_combo", 7), 7);
        assert!(get("Bad Key").is_none() && !dark());
        set("lock_timeout", "");
        assert!(get("lock_timeout").is_none());
        reset_for_tests();
        assert!(get("search_combo").is_none());
        load_from(&path);
        assert_eq!(get("search_combo").as_deref(), Some("ctrl+space"));
        assert!(get_bool("dnd", false));
        reset_for_tests();
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn save_load_roundtrip_and_robustness() {
        let _g = TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        reset_for_tests();
        let path = std::env::temp_dir().join(format!("settings-{}/s.txt", std::process::id()));
        load_from(&path); // missing file: defaults, but remembers the path
        assert!(!dark() && animations() && accent() == Color::rgb(76, 175, 80));
        assert_eq!(wallpaper(), DEFAULT_WALLPAPER);
        let v0 = version();
        set_dark(true);
        set_accent(Color::rgb(255, 160, 0));
        set_animations(false);
        set_clock24(true);
        set_wallpaper("aurora/../x"); // unsafe characters are dropped
        assert!(version() > v0);
        assert_eq!(wallpaper(), "auroraxx".replace("xx", "x").replace("auroraxx", "aurorax"));
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("dark=true") && text.contains("accent=#ffa000"));
        reset_for_tests();
        assert!(!dark());
        load_from(&path);
        assert!(dark() && !animations() && clock24());
        assert_eq!(accent(), Color::rgb(255, 160, 0));
        apply("dark=maybe\naccent=nonsense\nunknown=1\nno equals here\nclock24=false");
        assert!(dark(), "bad values leave the setting alone");
        assert_eq!(accent(), Color::rgb(255, 160, 0));
        assert!(!clock24());
        reset_for_tests();
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
