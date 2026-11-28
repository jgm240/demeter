//! C interface to diomedes. A native front-end (see host/macos) owns the window and input,
//! calls these functions, and shows the RGBA frame that `diomedes_render` produces.
//!
//! All functions tolerate a null handle (they do nothing / return -1), and never panic across
//! the FFI boundary for bad arguments.
use diomedes::bundle::{self, Bundle};
use diomedes::shell::{Action, Shell};
use seed::{clipboard, settings, Canvas, Event, Key, Shortcut};
use std::ffi::{c_char, CStr};
use std::path::{Path, PathBuf};

pub struct DiomedesHost {
    shell: Shell,
    bundles: Vec<Bundle>, // same order as the dock
    shot: Option<Vec<u8>>,
}

unsafe fn cstr(p: *const c_char) -> Option<String> {
    if p.is_null() { None } else { CStr::from_ptr(p).to_str().ok().map(String::from) }
}

unsafe fn host<'a>(p: *mut DiomedesHost) -> Option<&'a mut DiomedesHost> {
    p.as_mut()
}

/// Create a desktop. `apps_dir` holds DiomedesOS `.app` bundles; `pins` is a newline-separated
/// list of external `.app` paths to add to the dock (missing ones are skipped).
#[no_mangle]
pub unsafe extern "C" fn diomedes_create(w: u32, h: u32, apps_dir: *const c_char, home: *const c_char, pins: *const c_char) -> *mut DiomedesHost {
    let (Some(apps), Some(home)) = (cstr(apps_dir), cstr(home)) else { return std::ptr::null_mut() };
    let mut list: Vec<Bundle> = bundle::discover(Path::new(&apps)).into_iter().filter(|b| b.builtin.is_some()).collect();
    for line in cstr(pins).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()) {
        match bundle::load(Path::new(line)) {
            Some(b) if b.builtin.is_none() => list.push(b),
            _ => {}
        }
    }
    let list = bundle::dock_order(list);
    let shell = Shell::new(w.max(320), h.max(240), list.clone(), PathBuf::from(home), "");
    Box::into_raw(Box::new(DiomedesHost { shell, bundles: list, shot: None }))
}

#[no_mangle]
pub unsafe extern "C" fn diomedes_destroy(h: *mut DiomedesHost) {
    if !h.is_null() {
        drop(Box::from_raw(h));
    }
}

#[no_mangle]
pub unsafe extern "C" fn diomedes_resize(h: *mut DiomedesHost, w: u32, ht: u32) {
    if let Some(o) = host(h) {
        o.shell.resize(w, ht);
    }
}

#[no_mangle]
pub unsafe extern "C" fn diomedes_set_clock(h: *mut DiomedesHost, text: *const c_char) {
    if let (Some(o), Some(t)) = (host(h), cstr(text)) {
        o.shell.clock_text = t;
    }
}

/// kind: 0 = move, 1 = button down, 2 = button up. Returns the dock index of an external app the
/// user asked to launch, or -1.
#[no_mangle]
pub unsafe extern "C" fn diomedes_pointer(h: *mut DiomedesHost, kind: i32, x: i32, y: i32) -> i32 {
    let Some(o) = host(h) else { return -1 };
    let e = match kind {
        0 => Event::Move(x, y),
        1 => Event::Down(x, y),
        2 => Event::Up(x, y),
        _ => return -1,
    };
    match o.shell.event(&e) {
        Action::LaunchExternal(i) => i as i32,
        Action::Power(p) => match p {
            diomedes::search::Power::Shutdown => -2,
            diomedes::search::Power::Restart => -3,
            diomedes::search::Power::Logout => -4,
        },
        Action::None => -1,
    }
}

#[no_mangle]
pub unsafe extern "C" fn diomedes_char(h: *mut DiomedesHost, codepoint: u32) {
    if let (Some(o), Some(c)) = (host(h), char::from_u32(codepoint)) {
        if !c.is_control() {
            o.shell.event(&Event::Char(c));
        }
    }
}

/// key: 0 backspace, 1 enter, 2 left, 3 right, 4 up, 5 down.
#[no_mangle]
pub unsafe extern "C" fn diomedes_key(h: *mut DiomedesHost, key: i32) {
    let Some(o) = host(h) else { return };
    let k = match key {
        0 => Key::Backspace,
        1 => Key::Enter,
        2 => Key::Left,
        3 => Key::Right,
        4 => Key::Up,
        5 => Key::Down,
        6 => Key::Escape,
        7 => Key::Tab,
        _ => return,
    };
    o.shell.event(&Event::Key(k));
}

/// Scroll at (x, y) by `lines` (positive = towards later content).
#[no_mangle]
pub unsafe extern "C" fn diomedes_scroll(h: *mut DiomedesHost, x: i32, y: i32, lines: i32) {
    if let Some(o) = host(h) {
        o.shell.event(&Event::Scroll(x, y, lines));
    }
}

/// code: 0 copy, 1 cut, 2 paste, 3 select all, 4 save, 5 close window, 6 next window,
/// 7 previous window, 8 AppGrid, 9 screenshot.
#[no_mangle]
pub unsafe extern "C" fn diomedes_shortcut(h: *mut DiomedesHost, code: i32) {
    let Some(o) = host(h) else { return };
    let s = match code {
        0 => Shortcut::Copy,
        1 => Shortcut::Cut,
        2 => Shortcut::Paste,
        3 => Shortcut::SelectAll,
        4 => Shortcut::Save,
        5 => Shortcut::CloseWindow,
        6 => Shortcut::NextWindow,
        7 => Shortcut::PrevWindow,
        8 => Shortcut::Launcher,
        9 => Shortcut::Screenshot,
        _ => return,
    };
    o.shell.event(&Event::Shortcut(s));
}

/// A modifier+key combination (`mods`: 1 Cmd/Ctrl, 2 Option/Alt, 4 Shift; arrows use the
/// characters in `seed::combo`). Returns the same codes as `diomedes_pointer`.
#[no_mangle]
pub unsafe extern "C" fn diomedes_combo(h: *mut DiomedesHost, mods: u8, codepoint: u32) -> i32 {
    let Some(o) = host(h) else { return -1 };
    let Some(c) = char::from_u32(codepoint) else { return -1 };
    match o.shell.event(&Event::Combo(mods, c)) {
        Action::LaunchExternal(i) => i as i32,
        Action::Power(diomedes::search::Power::Shutdown) => -2,
        Action::Power(diomedes::search::Power::Restart) => -3,
        Action::Power(diomedes::search::Power::Logout) => -4,
        Action::None => -1,
    }
}

/// The clipboard is shared by all apps; hosts copy it to/from the system clipboard around
/// copy/cut/paste shortcuts.
#[no_mangle]
pub unsafe extern "C" fn diomedes_clipboard_set(text: *const c_char) {
    if let Some(t) = cstr(text) {
        clipboard::set(&t);
    }
}

/// Copies the clipboard (NUL-terminated) into `buf`. Returns its length in bytes, or -1 if it
/// does not fit.
#[no_mangle]
pub unsafe extern "C" fn diomedes_clipboard_get(buf: *mut c_char, cap: usize) -> i32 {
    let t = clipboard::get();
    if buf.is_null() || t.len() + 1 > cap {
        return -1;
    }
    std::ptr::copy_nonoverlapping(t.as_ptr(), buf as *mut u8, t.len());
    *buf.add(t.len()) = 0;
    t.len() as i32
}

/// Size in bytes of a screenshot waiting to be saved (0 if none).
#[no_mangle]
pub unsafe extern "C" fn diomedes_screenshot_len(h: *mut DiomedesHost) -> usize {
    let Some(o) = host(h) else { return 0 };
    if o.shot.is_none() {
        o.shot = o.shell.take_screenshot();
    }
    o.shot.as_ref().map_or(0, |s| s.len())
}

/// Copy the pending screenshot (PNG) into `out` and clear it. Returns bytes written, 0 if none
/// or `cap` is too small (it is then kept).
#[no_mangle]
pub unsafe extern "C" fn diomedes_screenshot_read(h: *mut DiomedesHost, out: *mut u8, cap: usize) -> usize {
    let Some(o) = host(h) else { return 0 };
    match o.shot.take() {
        Some(s) if !out.is_null() && s.len() <= cap => {
            std::ptr::copy_nonoverlapping(s.as_ptr(), out, s.len());
            s.len()
        }
        other => {
            o.shot = other;
            0
        }
    }
}

/// Screen rectangle of dock item `index` (or the AppGrid button for -1) as x, y, w, h.
#[no_mangle]
pub unsafe extern "C" fn diomedes_dock_rect(h: *mut DiomedesHost, index: i32, out: *mut i32) -> i32 {
    let Some(o) = host(h) else { return -1 };
    if out.is_null() {
        return -1;
    }
    let r = if index == -1 {
        o.shell.app_grid_button()
    } else if (0..o.bundles.len() as i32).contains(&index) {
        o.shell.dock_icon(index as usize)
    } else {
        return -1;
    };
    for (i, v) in [r.x, r.y, r.w, r.h].iter().enumerate() {
        *out.add(i) = *v;
    }
    0
}

/// 1 while a window animation is running (the host should redraw every frame), else 0.
#[no_mangle]
pub unsafe extern "C" fn diomedes_animating(h: *mut DiomedesHost) -> i32 {
    host(h).map_or(0, |o| o.shell.animating() as i32)
}

/// 1 if the user wants a 24-hour clock.
#[no_mangle]
pub extern "C" fn diomedes_clock24() -> i32 {
    settings::clock24() as i32
}

/// Force light (0) or dark (1) mode, e.g. from a command-line option.
#[no_mangle]
pub extern "C" fn diomedes_set_dark(dark: i32) {
    settings::set_dark(dark != 0);
}

/// Choose the wallpaper by id (see Settings > Wallpaper). Unknown ids are kept but render as the default.
#[no_mangle]
pub unsafe extern "C" fn diomedes_set_wallpaper(name: *const c_char) {
    if let Some(n) = cstr(name) {
        settings::set_wallpaper(&n);
    }
}

/// Set the accent colour from a hex string like "#ff8800". Returns 0, or -1 if it isn't a colour.
#[no_mangle]
pub unsafe extern "C" fn diomedes_set_accent(hex: *const c_char) -> i32 {
    match cstr(hex).and_then(|s| settings::parse_hex(&s)) {
        Some(c) => {
            settings::set_accent(c);
            0
        }
        None => -1,
    }
}

/// Open a built-in app by id at (x, y). Returns its window id or -1.
#[no_mangle]
pub unsafe extern "C" fn diomedes_open(h: *mut DiomedesHost, id: *const c_char, x: i32, y: i32) -> i32 {
    match (host(h), cstr(id)) {
        (Some(o), Some(id)) => o.shell.open_at(&id, x, y).map(|w| w as i32).unwrap_or(-1),
        _ => -1,
    }
}

/// Render the desktop as RGBA into `out` (must hold exactly width*height*4 bytes).
/// Returns 0, or -1 if the buffer size doesn't match the current desktop size.
#[no_mangle]
pub unsafe extern "C" fn diomedes_render(h: *mut DiomedesHost, out: *mut u8, len: usize) -> i32 {
    let Some(o) = host(h) else { return -1 };
    let c = o.shell.render();
    if out.is_null() || len != c.px.len() {
        return -1;
    }
    std::ptr::copy_nonoverlapping(c.px.as_ptr(), out, len);
    0
}

#[no_mangle]
pub unsafe extern "C" fn diomedes_bundle_count(h: *mut DiomedesHost) -> i32 {
    host(h).map(|o| o.bundles.len() as i32).unwrap_or(0)
}

/// Copy dock item `index`'s path (NUL-terminated) into `path`; sets `*external` to 1 for
/// non-DiomedesOS bundles. Returns 0, or -1 (bad index, or `cap` too small).
#[no_mangle]
pub unsafe extern "C" fn diomedes_bundle_info(h: *mut DiomedesHost, index: i32, path: *mut c_char, cap: usize, external: *mut i32) -> i32 {
    let Some(o) = host(h) else { return -1 };
    let Some(b) = usize::try_from(index).ok().and_then(|i| o.bundles.get(i)) else { return -1 };
    let p = b.path.to_string_lossy();
    if path.is_null() || p.len() + 1 > cap {
        return -1;
    }
    std::ptr::copy_nonoverlapping(p.as_ptr(), path as *mut u8, p.len());
    *path.add(p.len()) = 0;
    if !external.is_null() {
        *external = b.builtin.is_none() as i32;
    }
    0
}

/// Supply a dock icon for an external bundle: `rgba` is w*h premultiplied RGBA (what a
/// CGBitmapContext produces); it is converted to straight alpha.
#[no_mangle]
pub unsafe extern "C" fn diomedes_set_icon(h: *mut DiomedesHost, index: i32, rgba: *const u8, w: u32, ht: u32) {
    let Some(o) = host(h) else { return };
    if rgba.is_null() || w == 0 || ht == 0 || w > 1024 || ht > 1024 || index < 0 {
        return;
    }
    let src = std::slice::from_raw_parts(rgba, (w * ht * 4) as usize);
    let mut c = Canvas::new(w, ht);
    for (d, s) in c.px.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        let a = s[3] as u32;
        let un = |v: u8| if a == 0 { 0 } else { ((v as u32 * 255 + a / 2) / a).min(255) as u8 };
        d.copy_from_slice(&[un(s[0]), un(s[1]), un(s[2]), s[3]]);
    }
    o.shell.set_external_icon(index as usize, c);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;
    use std::fs;

    fn apps_dir() -> CString {
        CString::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../apps").to_str().unwrap()).unwrap()
    }
    fn make_external(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("host-{}-{}/Outside.app/Contents", tag, std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("Info.plist"), "<plist><dict><key>CFBundleName</key><string>Outside</string></dict></plist>").unwrap();
        d.parent().unwrap().to_path_buf()
    }
    unsafe fn create(pins: &str) -> *mut DiomedesHost {
        // a private home per test process: the shell loads and saves settings under it
        let home = CString::new(std::env::temp_dir().join(format!("host-home-{}", std::process::id())).to_str().unwrap()).unwrap();
        diomedes_create(800, 600, apps_dir().as_ptr(), home.as_ptr(), CString::new(pins).unwrap().as_ptr())
    }

    #[test]
    fn create_lists_diomedes_apps_then_pins_and_skips_missing() {
        let ext = make_external("pins");
        unsafe {
            let h = create(&format!("{}\n/definitely/missing.app\n\n", ext.display()));
            assert!(!h.is_null());
            let n = diomedes_apps::BUILTINS.len() as i32;
            assert_eq!(diomedes_bundle_count(h), n + 1); // every DiomedesOS app + 1 valid pin
            let (mut buf, mut external) = ([0 as c_char; 512], -1i32);
            assert_eq!(diomedes_bundle_info(h, 0, buf.as_mut_ptr(), buf.len(), &mut external), 0);
            assert_eq!(external, 0);
            assert!(CStr::from_ptr(buf.as_ptr()).to_str().unwrap().ends_with(".app"));
            assert_eq!(diomedes_bundle_info(h, n, buf.as_mut_ptr(), buf.len(), &mut external), 0);
            assert_eq!(external, 1);
            assert_eq!(CStr::from_ptr(buf.as_ptr()).to_str().unwrap(), ext.to_str().unwrap());
            assert_eq!(diomedes_bundle_info(h, n + 1, buf.as_mut_ptr(), buf.len(), &mut external), -1);
            assert_eq!(diomedes_bundle_info(h, -1, buf.as_mut_ptr(), buf.len(), &mut external), -1);
            assert_eq!(diomedes_bundle_info(h, n, buf.as_mut_ptr(), 4, &mut external), -1); // too small
            diomedes_destroy(h);
        }
        let _ = fs::remove_dir_all(ext.parent().unwrap());
    }

    #[test]
    fn render_checks_buffer_size_and_resizes() {
        unsafe {
            let h = create("");
            let mut buf = vec![0u8; 800 * 600 * 4];
            assert_eq!(diomedes_render(h, buf.as_mut_ptr(), buf.len()), 0);
            assert!(buf.iter().any(|&b| b != 0));
            assert_eq!(diomedes_render(h, buf.as_mut_ptr(), buf.len() - 4), -1);
            diomedes_resize(h, 640, 480);
            assert_eq!(diomedes_render(h, buf.as_mut_ptr(), buf.len()), -1); // old size no longer fits
            let mut small = vec![0u8; 640 * 480 * 4];
            assert_eq!(diomedes_render(h, small.as_mut_ptr(), small.len()), 0);
            diomedes_destroy(h);
        }
    }

    #[test]
    fn open_type_and_pointer_flow_through() {
        unsafe {
            let h = create("");
            let calc = CString::new("calc").unwrap();
            assert!(diomedes_open(h, calc.as_ptr(), 50, 60) > 0);
            assert_eq!(diomedes_open(h, CString::new("nope").unwrap().as_ptr(), 0, 0), -1);
            for c in "7*6".chars() {
                diomedes_char(h, c as u32);
            }
            diomedes_key(h, 1); // Enter -> '='
            diomedes_char(h, 0x7); // control chars ignored
            diomedes_char(h, 0xD800); // invalid scalar ignored
            diomedes_key(h, 99); // unknown key ignored
            assert_eq!(diomedes_pointer(h, 7, 0, 0), -1); // unknown kind
            let mut before = vec![0u8; 800 * 600 * 4];
            diomedes_render(h, before.as_mut_ptr(), before.len());
            // 42 on the calculator display, so rendering after more input must differ
            diomedes_char(h, 'C' as u32);
            let mut after = vec![0u8; before.len()];
            diomedes_render(h, after.as_mut_ptr(), after.len());
            assert_ne!(before, after);
            diomedes_destroy(h);
        }
    }

    #[test]
    fn external_launch_request_and_icons() {
        let ext = make_external("launch");
        unsafe {
            let h = create(&ext.display().to_string());
            // click the pinned external app's dock icon; diomedes must ask the host to launch index 8
            let n = diomedes_apps::BUILTINS.len() as i32;
            let mut r = [0i32; 4];
            assert_eq!(diomedes_dock_rect(h, n, r.as_mut_ptr()), 0);
            assert_eq!(diomedes_pointer(h, 1, r[0] + r[2] / 2, r[1] + r[3] / 2), n);
            assert_eq!(diomedes_dock_rect(h, n + 1, r.as_mut_ptr()), -1); // out of range
            assert_eq!(diomedes_dock_rect(h, 0, std::ptr::null_mut()), -1);
            // premultiplied 50%-alpha red becomes straight (255,0,0,128)
            let px = [128u8, 0, 0, 128];
            let rgba: Vec<u8> = px.iter().cycle().take(4 * 4 * 4).cloned().collect();
            diomedes_set_icon(h, n, rgba.as_ptr(), 4, 4);
            diomedes_set_icon(h, -3, rgba.as_ptr(), 4, 4); // bad index ignored
            diomedes_set_icon(h, n, std::ptr::null(), 4, 4); // null ignored
            diomedes_destroy(h);
        }
        let _ = fs::remove_dir_all(ext.parent().unwrap());
    }

    #[test]
    fn shortcuts_scroll_app_grid_clipboard_and_screenshots() {
        let _g = clipboard::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            let h = create("");
            // AppGrid opens from its dock button and from the shortcut
            let mut r = [0i32; 4];
            assert_eq!(diomedes_dock_rect(h, -1, r.as_mut_ptr()), 0);
            diomedes_pointer(h, 1, r[0] + 5, r[1] + 5);
            let mut a = vec![0u8; 800 * 600 * 4];
            diomedes_render(h, a.as_mut_ptr(), a.len());
            diomedes_key(h, 6); // Escape closes it
            let mut b = vec![0u8; a.len()];
            diomedes_render(h, b.as_mut_ptr(), b.len());
            assert_ne!(a, b, "AppGrid was showing");
            diomedes_shortcut(h, 8);
            diomedes_render(h, b.as_mut_ptr(), b.len());
            assert_eq!(a, b, "the shortcut shows the same AppGrid");
            diomedes_shortcut(h, 8);
            // scrolling and bad shortcut codes are harmless
            diomedes_scroll(h, 10, 10, 3);
            diomedes_shortcut(h, 99);
            diomedes_key(h, 7);
            // clipboard round trip through the C interface
            diomedes_clipboard_set(CString::new("from the host").unwrap().as_ptr());
            let mut buf = [0 as c_char; 64];
            assert_eq!(diomedes_clipboard_get(buf.as_mut_ptr(), buf.len()), 13);
            assert_eq!(CStr::from_ptr(buf.as_ptr()).to_str().unwrap(), "from the host");
            assert_eq!(diomedes_clipboard_get(buf.as_mut_ptr(), 5), -1);
            assert_eq!(diomedes_clipboard_get(std::ptr::null_mut(), 64), -1);
            // screenshot: none, then one that can be read once
            assert_eq!(diomedes_screenshot_len(h), 0);
            diomedes_shortcut(h, 9);
            let n = diomedes_screenshot_len(h);
            assert!(n > 100);
            assert_eq!(diomedes_screenshot_len(h), n, "stays pending until read");
            let mut small = vec![0u8; 10];
            assert_eq!(diomedes_screenshot_read(h, small.as_mut_ptr(), small.len()), 0, "too small: kept");
            let mut png = vec![0u8; n];
            assert_eq!(diomedes_screenshot_read(h, png.as_mut_ptr(), n), n);
            assert_eq!(&png[..4], &[0x89, b'P', b'N', b'G']);
            assert_eq!(diomedes_screenshot_len(h), 0);
            diomedes_destroy(h);
        }
    }

    #[test]
    fn animation_flag_clock_and_theme_hooks() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        unsafe {
            let h = create("");
            assert_eq!(diomedes_animating(h), 0);
            // opening an app from the dock starts the launch animation (animations are on by default)
            let mut r = [0i32; 4];
            let mut grid = [0i32; 4];
            diomedes_dock_rect(h, -1, grid.as_mut_ptr());
            // the first bundle that really has a dock icon (not every app is in the dock)
            for i in 0..diomedes_bundle_count(h) {
                diomedes_dock_rect(h, i, r.as_mut_ptr());
                if r != grid {
                    break;
                }
            }
            diomedes_pointer(h, 1, r[0] + 5, r[1] + 5);
            assert_eq!(diomedes_animating(h), 1);
            assert_eq!(diomedes_animating(std::ptr::null_mut()), 0);
            assert_eq!(diomedes_clock24(), 0);
            settings::set_clock24(true);
            assert_eq!(diomedes_clock24(), 1);
            diomedes_set_wallpaper(CString::new("orbs").unwrap().as_ptr());
            assert_eq!(settings::wallpaper(), "orbs");
            diomedes_set_wallpaper(std::ptr::null());
            assert_eq!(settings::wallpaper(), "orbs");
            diomedes_set_dark(1);
            assert!(settings::dark());
            diomedes_set_dark(0);
            assert!(!settings::dark());
            assert_eq!(diomedes_set_accent(CString::new("#ff8800").unwrap().as_ptr()), 0);
            assert_eq!(settings::to_hex(settings::accent()), "#ff8800");
            assert_eq!(diomedes_set_accent(CString::new("nope").unwrap().as_ptr()), -1);
            assert_eq!(diomedes_set_accent(std::ptr::null()), -1);
            assert_eq!(settings::to_hex(settings::accent()), "#ff8800", "a bad colour changes nothing");
            diomedes_destroy(h);
        }
        settings::reset_for_tests();
    }

    #[test]
    fn null_handles_are_harmless() {
        unsafe {
            let n = std::ptr::null_mut();
            diomedes_destroy(n);
            diomedes_resize(n, 1, 1);
            diomedes_char(n, 65);
            diomedes_key(n, 0);
            diomedes_scroll(n, 0, 0, 1);
            diomedes_shortcut(n, 0);
            assert_eq!(diomedes_screenshot_len(n), 0);
            assert_eq!(diomedes_dock_rect(n, 0, std::ptr::null_mut()), -1);
            assert_eq!(diomedes_pointer(n, 1, 0, 0), -1);
            assert_eq!(diomedes_render(n, std::ptr::null_mut(), 0), -1);
            assert_eq!(diomedes_bundle_count(n), 0);
            assert!(diomedes_create(1, 1, std::ptr::null(), std::ptr::null(), std::ptr::null()).is_null());
        }
    }
}
