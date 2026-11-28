//! The extra Settings panes: Dock, Shortcuts, Security, Network and Time.
use crate::kit;
use seed::combo::{self, Combo};
use seed::settings as store;
use seed::{sha256, theme, ui, Canvas, Color, Rect};
use std::sync::mpsc::{channel, Receiver};

pub const CX: i32 = 196;
pub const CW: i32 = 440;
pub const DOCK_DEFAULT: &str = "grove,sprout,stem,tasks,nursery,petal,calc,clock,settings";
pub const LOCK_TIMEOUTS: [i64; 5] = [0, 1, 5, 15, 30];

#[derive(Clone, Debug, PartialEq)]
pub struct Wifi {
    pub ssid: String,
    pub signal: u32,
    pub active: bool,
    pub secured: bool,
}

/// Parse `nmcli -t -f ACTIVE,SSID,SIGNAL,SECURITY dev wifi` (colons inside names are escaped `\:`).
pub fn parse_wifi(text: &str) -> Vec<Wifi> {
    let mut out: Vec<Wifi> = vec![];
    for l in text.lines() {
        let mut fields = vec![String::new()];
        let mut it = l.chars().peekable();
        while let Some(ch) = it.next() {
            match ch {
                '\\' => {
                    if let Some(n) = it.next() {
                        fields.last_mut().unwrap().push(n);
                    }
                }
                ':' => fields.push(String::new()),
                c => fields.last_mut().unwrap().push(c),
            }
        }
        if fields.len() < 4 || fields[1].is_empty() {
            continue;
        }
        let w = Wifi { ssid: fields[1].clone(), signal: fields[2].parse().unwrap_or(0), active: fields[0] == "yes", secured: !fields[3].is_empty() && fields[3] != "--" };
        if let Some(e) = out.iter_mut().find(|e| e.ssid == w.ssid) {
            if w.signal > e.signal {
                e.signal = w.signal;
            }
            e.active |= w.active;
        } else {
            out.push(w);
        }
    }
    out.sort_by(|a, b| b.active.cmp(&a.active).then(b.signal.cmp(&a.signal)));
    out
}

/// A time zone name that is safe to pass to `timedatectl`.
pub fn valid_zone(z: &str) -> bool {
    !z.is_empty() && z.len() < 64 && !z.starts_with('-') && !z.contains("..") && z.chars().all(|c| c.is_ascii_alphanumeric() || "/_+-".contains(c))
}

/// An SSID or password that is safe to pass as a command argument (no leading dash, no NULs).
pub fn valid_arg(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && !s.starts_with('-') && !s.chars().any(|c| c.is_control())
}

pub struct More {
    pub recording: bool,
    pub msg: String,
    pub pw: String,
    pub pw_focus: bool,
    wifi: Vec<Wifi>,
    wifi_sel: Option<usize>,
    wifi_pw: String,
    wifi_focus: bool,
    wifi_rx: Option<Receiver<Result<String, String>>>,
    zone: String,
    zone_focus: bool,
    current_zone: String,
}

impl More {
    pub fn new() -> More {
        More { recording: false, msg: String::new(), pw: String::new(), pw_focus: false, wifi: vec![], wifi_sel: None, wifi_pw: String::new(), wifi_focus: false, wifi_rx: None, zone: String::new(), zone_focus: false, current_zone: String::new() }
    }

    pub fn dock_apps() -> Vec<String> {
        store::get_or("dock_apps", DOCK_DEFAULT).split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
    }

    pub fn toggle_dock(id: &str) {
        let mut v = More::dock_apps();
        if let Some(i) = v.iter().position(|a| a == id) {
            v.remove(i);
        } else {
            v.push(id.to_string());
        }
        store::set("dock_apps", &v.join(","));
    }

    pub fn record(&mut self, mods: u8, key: char) {
        let c = Combo::new(mods, key);
        if c.assignable() {
            store::set("search_combo", &c.to_text());
            self.msg = format!("Search is now {}", c.display());
            self.recording = false;
        } else {
            self.msg = "That one is taken or needs Ctrl or Alt. Try again".into();
        }
    }

    pub fn refresh_network(&mut self) {
        match kit::run("nmcli", &["-t", "-f", "ACTIVE,SSID,SIGNAL,SECURITY", "dev", "wifi", "list"]) {
            Some(t) => {
                self.wifi = parse_wifi(&t);
                self.msg = if self.wifi.is_empty() { "No Wi-Fi networks found".into() } else { String::new() };
            }
            None => self.msg = "Network Manager is not available here".into(),
        }
    }

    pub fn refresh_time(&mut self) {
        self.current_zone = kit::run("timedatectl", &["show", "-p", "Timezone", "--value"]).map(|s| s.trim().to_string()).unwrap_or_else(|| "UTC".into());
    }

    fn start_cmd(&mut self, args: Vec<String>, what: &str) {
        if self.wifi_rx.is_some() {
            return;
        }
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let r = std::process::Command::new(&args[0]).args(&args[1..]).output().map_err(|e| e.to_string()).and_then(|o| {
                if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("failed").to_string()) }
            });
            let _ = tx.send(r);
        });
        self.wifi_rx = Some(rx);
        self.msg = format!("{}...", what);
    }

    pub fn poll(&mut self) -> bool {
        let r = self.wifi_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(r) = r {
            self.wifi_rx = None;
            self.msg = match r {
                Ok(_) => "Done".into(),
                Err(e) if e.contains("password") || e.contains("authoriz") || e.contains("denied") => "Needs administrator rights".into(),
                Err(e) => kit::truncate(&e, 38),
            };
            self.refresh_network();
            self.refresh_time();
        }
        self.wifi_rx.is_some()
    }

    pub fn connect_wifi(&mut self) {
        let Some(w) = self.wifi_sel.and_then(|i| self.wifi.get(i)).cloned() else { return };
        if !valid_arg(&w.ssid) || (w.secured && !valid_arg(&self.wifi_pw)) {
            self.msg = "Enter the network password".into();
            return;
        }
        let mut a: Vec<String> = vec!["nmcli".into(), "dev".into(), "wifi".into(), "connect".into(), w.ssid.clone()];
        if w.secured {
            a.push("password".into());
            a.push(self.wifi_pw.clone());
        }
        self.wifi_pw.clear();
        self.start_cmd(a, "Connecting");
    }

    pub fn apply_zone(&mut self) {
        let z = self.zone.trim().to_string();
        if !valid_zone(&z) {
            self.msg = "Use a name like Europe/Berlin".into();
            return;
        }
        self.start_cmd(vec!["sudo".into(), "-n".into(), "timedatectl".into(), "set-timezone".into(), z], "Setting the time zone");
    }

    pub fn busy(&self) -> bool {
        self.wifi_rx.is_some()
    }

    // ---- layout -----------------------------------------------------------------------------
    fn row(i: usize) -> Rect {
        Rect::new(CX, 58 + i as i32 * 36, CW, 32)
    }

    // ---- drawing ----------------------------------------------------------------------------
    pub fn draw(&mut self, c: &mut Canvas, name: &str) {
        match name {
            "Windows" => {
                ui::card(c, Rect::new(CX, 190, CW, 180));
                for (row, (label, note, key)) in [("Auto dark mode", "Dark from 19:00 to 07:00", "auto_dark"), ("Accent from wallpaper", "Pick the accent colour from the picture", "accent_auto"), ("Do not disturb", "No pop-ups; notifications are kept", "dnd")].iter().enumerate() {
                    let y = 206 + row as i32 * 56;
                    c.text(CX + 20, y, label, 2, theme::text());
                    c.text(CX + 20, y + 22, note, 2, theme::text_dim());
                    ui::toggle(c, CX + CW - 70, y + 4, store::get_bool(key, false));
                }
            }
            "Dock" => {
                ui::heading(c, CX, 28, "Dock", "apps that stay in the dock");
                let on = More::dock_apps();
                let ids: Vec<&&str> = crate::BUILTINS.iter().collect();
                for (i, id) in ids.iter().enumerate().take(11) {
                    let r = Self::row(i);
                    c.text(r.x + 14, r.y + 9, &capitalise(id), 2, theme::text());
                    ui::toggle(c, r.x + r.w - 66, r.y + 3, on.iter().any(|a| a == **id));
                }
                c.text(CX, 58 + 11 * 36 + 8, "Running apps always show. Find the rest with Search.", 2, theme::text_dim());
            }
            "Shortcuts" => {
                ui::heading(c, CX, 28, "Shortcuts", "keyboard");
                ui::card(c, Rect::new(CX, 58, CW, 100));
                c.text(CX + 20, 76, "Search", 2, theme::text());
                c.text(CX + 20, 98, "Opens the search box", 2, theme::text_dim());
                let combo = Combo::parse(&store::get_or("search_combo", "ctrl+space")).map(|c| c.display()).unwrap_or_else(|| "Ctrl+Space".into());
                let b = Rect::new(CX + CW - 190, 74, 170, 36);
                if self.recording {
                    ui::pill(c, b, theme::accent());
                    c.text_center(b, "Press keys...", 2, theme::on_accent());
                } else {
                    ui::button(c, b, &combo, false);
                }
                c.text(CX + 20, 126, "Click the button, then press the new keys", 2, theme::text_dim());
                let list = [("Ctrl+Alt+Left/Right", "Switch workspace"), ("Ctrl+Alt+1-4", "Jump to workspace"), ("Ctrl+Shift+Left/Right", "Snap window"), ("Ctrl+Shift+Up/Down", "Maximize / restore"), ("Ctrl+Shift+T", "Tile windows"), ("Ctrl+Alt+L", "Lock screen"), ("Ctrl+Shift+S", "Screenshot")];
                for (i, (k, d)) in list.iter().enumerate() {
                    c.text(CX + 8, 176 + i as i32 * 26, k, 2, theme::text());
                    c.text(CX + 270, 176 + i as i32 * 26, d, 2, theme::text_dim());
                }
                if !self.msg.is_empty() {
                    c.text(CX, 176 + 7 * 26 + 8, &kit::truncate(&self.msg, 36), 2, theme::accent_dark());
                }
            }
            "Security" => {
                ui::heading(c, CX, 28, "Security", "lock screen");
                ui::card(c, Rect::new(CX, 58, CW, 150));
                c.text(CX + 20, 74, "Lock password", 2, theme::text());
                let set = store::get("lock_hash").is_some();
                c.text(CX + 20, 96, if set { "A password is set" } else { "None: Enter unlocks" }, 2, theme::text_dim());
                let f = Rect::new(CX + 20, 124, 190, 34);
                ui::pill(c, f, theme::bg());
                c.rrect_stroke(f, 17, if self.pw_focus { theme::accent() } else { theme::border() });
                if self.pw.is_empty() {
                    c.text(f.x + 16, f.y + 10, "New password", 2, theme::text_dim());
                } else {
                    c.text(f.x + 16, f.y + 10, &"*".repeat(self.pw.chars().count().min(14)), 2, theme::text());
                }
                ui::button(c, Rect::new(CX + 224, 124, 90, 34), "Set", true);
                ui::button(c, Rect::new(CX + 322, 124, 100, 34), "Remove", false);
                c.text(CX + 20, 172, "Keeps passers-by out; it is not account security", 2, theme::text_dim());
                ui::card(c, Rect::new(CX, 226, CW, 90));
                c.text(CX + 20, 242, "Lock when idle", 2, theme::text());
                let cur = store::get_int("lock_timeout", 0);
                let sel = LOCK_TIMEOUTS.iter().position(|t| *t == cur).unwrap_or(0);
                ui::segmented(c, Rect::new(CX + 20, 268, CW - 40, 32), &["Never", "1 min", "5 min", "15 min", "30 min"], sel);
                if !self.msg.is_empty() {
                    c.text(CX, 332, &kit::truncate(&self.msg, 36), 2, theme::accent_dark());
                }
            }
            "Network" => {
                ui::heading(c, CX, 28, "Network", "Wi-Fi");
                ui::button(c, Rect::new(CX + CW - 100, 22, 100, 28), "Scan", false);
                if self.wifi.is_empty() && self.msg.is_empty() {
                    c.text(CX, 70, "Press Scan to look for networks", 2, theme::text_dim());
                }
                for (i, w) in self.wifi.iter().take(8).enumerate() {
                    let r = Self::row(i);
                    if self.wifi_sel == Some(i) {
                        c.rrect(r, 10, theme::accent_soft());
                    }
                    c.text(r.x + 12, r.y + 9, &kit::truncate(&w.ssid, 22), 2, theme::text());
                    let tag = format!("{}{}%", if w.active { "connected  " } else if w.secured { "locked  " } else { "" }, w.signal);
                    c.text(r.x + r.w - Canvas::text_width(&tag, 2) - 12, r.y + 9, &tag, 2, theme::text_dim());
                }
                let y = 58 + 8 * 36 + 8;
                if self.wifi_sel.is_some() {
                    let f = Rect::new(CX, y, 220, 34);
                    ui::pill(c, f, theme::bg());
                    c.rrect_stroke(f, 17, if self.wifi_focus { theme::accent() } else { theme::border() });
                    c.text(f.x + 16, f.y + 10, &if self.wifi_pw.is_empty() { "Password".to_string() } else { "*".repeat(self.wifi_pw.chars().count().min(16)) }, 2, if self.wifi_pw.is_empty() { theme::text_dim() } else { theme::text() });
                    ui::button(c, Rect::new(CX + 232, y, 110, 34), "Connect", true);
                }
                c.text(CX + 352, y + 10, &kit::truncate(&self.msg, 12), 2, theme::text_dim());
            }
            "Time" => {
                ui::heading(c, CX, 28, "Time", "time zone");
                ui::card(c, Rect::new(CX, 58, CW, 150));
                let l = seed::localtime::now();
                c.text(CX + 20, 74, &format!("{}  {}", seed::localtime::clock_text(&l, true), format!("{} {} {}", l.day, seed::localtime::MONTHS[(l.month - 1) as usize], l.year)), 2, theme::text());
                c.text(CX + 20, 98, &format!("Time zone: {}", if self.current_zone.is_empty() { "unknown" } else { &self.current_zone }), 2, theme::text_dim());
                let f = Rect::new(CX + 20, 128, 240, 34);
                ui::pill(c, f, theme::bg());
                c.rrect_stroke(f, 17, if self.zone_focus { theme::accent() } else { theme::border() });
                c.text(f.x + 16, f.y + 10, &if self.zone.is_empty() { "Europe/Berlin".to_string() } else { self.zone.clone() }, 2, if self.zone.is_empty() { theme::text_dim() } else { theme::text() });
                ui::button(c, Rect::new(CX + 276, 128, 130, 34), "Apply", true);
                c.text(CX + 20, 176, &kit::truncate(if self.msg.is_empty() { "Changing it needs administrator rights" } else { &self.msg }, 34), 2, theme::text_dim());
            }
            _ => {}
        }
    }

    // ---- input ------------------------------------------------------------------------------
    /// Handle a click inside pane `name`. Returns true if it was used.
    pub fn click(&mut self, name: &str, x: i32, y: i32) -> bool {
        match name {
            "Windows" => {
                for (row, key) in ["auto_dark", "accent_auto", "dnd"].iter().enumerate() {
                    if Rect::new(CX + CW - 80, 206 + row as i32 * 56 - 2, 66, 38).contains(x, y) {
                        store::set_bool(key, !store::get_bool(key, false));
                        return true;
                    }
                }
            }
            "Dock" => {
                for (i, id) in crate::BUILTINS.iter().enumerate().take(11) {
                    if Self::row(i).contains(x, y) {
                        More::toggle_dock(id);
                        return true;
                    }
                }
            }
            "Shortcuts" => {
                self.recording = Rect::new(CX + CW - 190, 74, 170, 36).contains(x, y);
                if self.recording {
                    self.msg.clear();
                }
                return self.recording;
            }
            "Security" => {
                let on_buttons = Rect::new(CX + 224, 124, 190, 34).contains(x, y);
                if !on_buttons {
                    self.pw_focus = Rect::new(CX + 20, 124, 190, 34).contains(x, y);
                }
                if Rect::new(CX + 224, 124, 90, 34).contains(x, y) {
                    if self.pw.chars().count() >= 4 {
                        crate::lockpw::set(&self.pw);
                        self.pw.clear();
                        self.msg = "Password set".into();
                    } else {
                        self.msg = "Use at least 4 characters".into();
                    }
                } else if Rect::new(CX + 322, 124, 100, 34).contains(x, y) {
                    crate::lockpw::set("");
                    self.msg = "Password removed".into();
                } else if let Some(i) = ui::segment_at(Rect::new(CX + 20, 268, CW - 40, 32), 5, x, y) {
                    store::set("lock_timeout", &LOCK_TIMEOUTS[i].to_string());
                    self.msg = if i == 0 { "Idle lock is off".into() } else { format!("Locks after {} min", LOCK_TIMEOUTS[i]) };
                }
                return true;
            }
            "Network" => {
                if Rect::new(CX + CW - 100, 22, 100, 28).contains(x, y) {
                    self.refresh_network();
                    return true;
                }
                for i in 0..self.wifi.len().min(8) {
                    if Self::row(i).contains(x, y) {
                        self.wifi_sel = Some(i);
                        self.wifi_focus = true;
                        return true;
                    }
                }
                let ty = 58 + 8 * 36 + 8;
                self.wifi_focus = Rect::new(CX, ty, 220, 34).contains(x, y);
                if Rect::new(CX + 232, ty, 110, 34).contains(x, y) {
                    self.connect_wifi();
                }
                return true;
            }
            "Time" => {
                self.zone_focus = Rect::new(CX + 20, 128, 240, 34).contains(x, y);
                if Rect::new(CX + 276, 128, 130, 34).contains(x, y) {
                    self.apply_zone();
                }
                return true;
            }
            _ => {}
        }
        false
    }

    pub fn typed(&mut self, name: &str, ch: char) {
        if ch.is_control() {
            return;
        }
        match name {
            "Security" if self.pw_focus && self.pw.chars().count() < 64 => self.pw.push(ch),
            "Network" if self.wifi_focus && self.wifi_pw.chars().count() < 64 => self.wifi_pw.push(ch),
            "Time" if self.zone_focus && self.zone.chars().count() < 40 => self.zone.push(ch),
            _ => {}
        }
    }

    pub fn backspace(&mut self, name: &str) {
        match name {
            "Security" => drop(self.pw.pop()),
            "Network" => drop(self.wifi_pw.pop()),
            "Time" => drop(self.zone.pop()),
            _ => {}
        }
    }

    pub fn enter(&mut self, name: &str) {
        match name {
            "Security" if self.pw_focus => self.click(name, CX + 230, 130).then_some(()).unwrap_or(()),
            "Network" if self.wifi_focus => self.connect_wifi(),
            "Time" if self.zone_focus => self.apply_zone(),
            _ => {}
        }
    }
}

impl Default for More {
    fn default() -> Self {
        Self::new()
    }
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

#[allow(dead_code)]
fn _unused(_: Color, _: &str) {
    let _ = (combo::CTRL, sha256::hex(&[]));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guard() -> std::sync::MutexGuard<'static, ()> {
        let g = store::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        store::reset_for_tests();
        g
    }

    #[test]
    fn wifi_parsing_handles_escapes_duplicates_and_open_networks() {
        let t = "no:Cafe\\: Guest:62:\nyes:Home:81:WPA2\nno:Home:40:WPA2\n::50:WPA2\nno:Bad:xx:--\n";
        let w = parse_wifi(t);
        assert_eq!(w[0], Wifi { ssid: "Home".into(), signal: 81, active: true, secured: true }, "connected network first");
        assert_eq!(w.iter().find(|x| x.ssid == "Cafe: Guest").unwrap().secured, false);
        assert_eq!(w.len(), 3, "hidden (empty) SSIDs are skipped and duplicates merged");
        assert_eq!(w.iter().find(|x| x.ssid == "Bad").unwrap().signal, 0);
    }

    #[test]
    fn arguments_are_validated_before_reaching_commands() {
        for ok in ["Europe/Berlin", "UTC", "America/Argentina/Buenos_Aires", "Etc/GMT+5"] {
            assert!(valid_zone(ok), "{}", ok);
        }
        for bad in ["", "-x", "../etc", "a b", "x;y", "$(id)"] {
            assert!(!valid_zone(bad), "{:?}", bad);
        }
        assert!(valid_arg("My Wi-Fi") && !valid_arg("-evil") && !valid_arg("") && !valid_arg("a\nb"));
    }

    #[test]
    fn dock_choices_toggle_and_persist() {
        let _g = guard();
        assert!(More::dock_apps().contains(&"grove".to_string()));
        More::toggle_dock("grove");
        assert!(!More::dock_apps().contains(&"grove".to_string()));
        More::toggle_dock("roots");
        assert!(More::dock_apps().contains(&"roots".to_string()));
        store::reset_for_tests();
    }

    #[test]
    fn recording_a_shortcut_accepts_good_combos_and_refuses_taken_ones() {
        let _g = guard();
        let mut m = More::new();
        m.recording = true;
        m.record(combo::CTRL, 'c');
        assert!(m.recording && m.msg.contains("taken"));
        m.record(combo::SHIFT, 'k');
        assert!(m.recording, "needs Ctrl or Alt");
        m.record(combo::CTRL | combo::SHIFT, 'p');
        assert!(!m.recording);
        assert_eq!(store::get("search_combo").as_deref(), Some("ctrl+shift+p"));
        store::reset_for_tests();
    }

    #[test]
    fn security_pane_sets_checks_and_removes_the_password_and_idle_lock() {
        let _g = guard();
        let mut m = More::new();
        let mut c = Canvas::new(660, 520);
        m.draw(&mut c, "Security");
        m.click("Security", CX + 40, 135);
        for ch in "abc".chars() {
            m.typed("Security", ch);
        }
        m.click("Security", CX + 230, 135);
        assert!(m.msg.contains("at least"), "short passwords are refused");
        m.typed("Security", 'd');
        m.click("Security", CX + 230, 135);
        assert_eq!(m.msg, "Password set");
        assert!(sha256::check_password("abcd", &store::get("lock_hash").unwrap()));
        m.click("Security", CX + 40 + 2 * ((CW - 40) / 5) + 5, 280);
        assert_eq!(store::get_int("lock_timeout", 0), 5);
        m.click("Security", CX + 330, 135);
        assert!(store::get("lock_hash").is_none());
        m.draw(&mut c, "Security");
        store::reset_for_tests();
    }

    #[test]
    fn windows_toggles_flip_their_settings() {
        let _g = guard();
        let mut m = More::new();
        for (row, key) in ["auto_dark", "accent_auto", "dnd"].iter().enumerate() {
            m.click("Windows", CX + CW - 50, 206 + row as i32 * 56 + 8);
            assert!(store::get_bool(key, false), "{}", key);
        }
        store::reset_for_tests();
    }

    #[test]
    fn network_and_time_panes_draw_and_validate_input() {
        let _g = guard();
        let mut m = More::new();
        m.wifi = parse_wifi("yes:Home:80:WPA2\nno:Open:50:--\n");
        let mut c = Canvas::new(660, 520);
        m.draw(&mut c, "Network");
        m.click("Network", CX + 20, 58 + 36 + 5); // select the second network (open)
        assert_eq!(m.wifi_sel, Some(1));
        m.draw(&mut c, "Network");
        m.click("Network", CX, 58 + 8 * 36 + 8 + 5);
        m.typed("Network", 'x');
        assert_eq!(m.wifi_pw, "x");
        m.backspace("Network");
        assert!(m.wifi_pw.is_empty());
        m.zone_focus = true;
        for ch in "../etc".chars() {
            m.typed("Time", ch);
        }
        m.apply_zone();
        assert!(m.msg.contains("Europe/Berlin"), "bad zone names never reach a command");
        assert!(!m.busy());
        m.draw(&mut c, "Time");
        for pane in ["Dock", "Shortcuts", "Windows"] {
            m.draw(&mut c, pane);
        }
        assert!(!m.poll());
        store::reset_for_tests();
    }
}
