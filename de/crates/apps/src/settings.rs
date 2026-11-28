//! Settings: appearance (light/dark, accent colour), wallpaper, windows and dock, about.
use crate::settings_more::More;
use seed::settings as store;
use seed::{icons, theme, ui, wallpaper, App, Canvas, Color, Event, Key, Rect};

const W: u32 = 660;
const H: u32 = 520;
const SIDEBAR: i32 = 172;
const CX: i32 = 196; // content left edge
const CW: i32 = 440; // content width

const SECTIONS: [&str; 9] = ["Appearance", "Wallpaper", "Windows", "Dock", "Shortcuts", "Security", "Network", "Time", "About"];

pub const PRESETS: [(&str, Color); 8] = [
    ("Green", Color::rgb(76, 175, 80)),
    ("Blue", Color::rgb(10, 132, 255)),
    ("Purple", Color::rgb(175, 82, 222)),
    ("Pink", Color::rgb(255, 55, 95)),
    ("Red", Color::rgb(255, 69, 58)),
    ("Orange", Color::rgb(255, 159, 10)),
    ("Yellow", Color::rgb(255, 214, 10)),
    ("Graphite", Color::rgb(142, 142, 147)),
];

pub struct Settings {
    section: usize,
    hex: String,
    hex_focus: bool,
    msg: Option<String>,
    thumbs: Vec<(String, Canvas)>,
    thumb_key: (bool, u32),
    more: More,
}

impl Settings {
    pub fn new() -> Self {
        Settings { section: 0, hex: store::to_hex(store::accent()), hex_focus: false, msg: None, thumbs: vec![], thumb_key: (false, u32::MAX), more: More::new() }
    }

    pub fn section(&self) -> usize {
        self.section
    }

    // ---- layout (shared by drawing and hit testing) -------------------------------------
    fn sidebar_item(i: usize) -> Rect {
        Rect::new(12, 70 + i as i32 * 42, SIDEBAR - 24, 34)
    }
    fn mode_control() -> Rect {
        Rect::new(CX + CW - 214, 78, 190, 34)
    }
    fn swatch_center(i: usize) -> (i32, i32) {
        (CX + 40 + i as i32 * 52, 236)
    }
    fn hex_field() -> Rect {
        Rect::new(CX + 112, 282, 130, 34)
    }
    fn hex_apply() -> Rect {
        Rect::new(CX + 256, 282, 84, 34)
    }
    fn hex_preview() -> Rect {
        Rect::new(CX + 354, 282, 70, 34)
    }
    fn thumb(i: usize) -> Rect {
        Rect::new(CX + (i as i32 % 3) * 148, 70 + (i as i32 / 3) * 122, 136, 86)
    }
    fn toggle_pos(row: usize) -> (i32, i32) {
        (CX + CW - 70, 78 + row as i32 * 56)
    }

    fn apply_hex(&mut self) {
        match store::parse_hex(&self.hex) {
            Some(c) => {
                store::set_accent(c);
                self.hex = store::to_hex(c);
                self.hex_focus = false;
                self.msg = Some(format!("Accent set to {}", self.hex));
            }
            None => self.msg = Some("Not a colour. Try #ff8800".into()),
        }
    }

    fn refresh_thumbs(&mut self) {
        let key = (store::dark(), {
            let a = store::accent();
            ((a.r as u32) << 16) | ((a.g as u32) << 8) | a.b as u32
        });
        if self.thumb_key != key || self.thumbs.len() != wallpaper::names().len() {
            self.thumbs = wallpaper::names().iter().map(|n| (n.to_string(), wallpaper::render(n, 136, 86))).collect();
            self.thumb_key = key;
        }
    }

    fn click(&mut self, x: i32, y: i32) {
        for i in 0..SECTIONS.len() {
            if Self::sidebar_item(i).contains(x, y) {
                self.section = i;
                self.hex_focus = false;
                self.msg = None;
                self.more.recording = false;
                self.more.pw_focus = false;
                self.more.msg.clear();
                match SECTIONS[i] {
                    "Network" => self.more.refresh_network(),
                    "Time" => self.more.refresh_time(),
                    _ => {}
                }
                return;
            }
        }
        if self.more.click(SECTIONS[self.section], x, y) && !(SECTIONS[self.section] == "Windows") {
            return;
        }
        match self.section {
            0 => {
                if let Some(i) = ui::segment_at(Self::mode_control(), 2, x, y) {
                    store::set_dark(i == 1);
                    return;
                }
                for (i, (_, color)) in PRESETS.iter().enumerate() {
                    let (cx, cy) = Self::swatch_center(i);
                    if (x - cx).pow(2) + (y - cy).pow(2) <= 18 * 18 {
                        store::set_accent(*color);
                        self.hex = store::to_hex(*color);
                        self.hex_focus = false;
                        self.msg = None;
                        return;
                    }
                }
                if Self::hex_field().contains(x, y) {
                    self.hex_focus = true;
                    self.hex = store::to_hex(store::accent());
                    self.msg = None;
                } else if Self::hex_apply().contains(x, y) {
                    self.apply_hex();
                } else {
                    self.hex_focus = false;
                }
            }
            1 => {
                self.refresh_thumbs();
                for (i, (name, _)) in self.thumbs.clone().iter().enumerate() {
                    if Self::thumb(i).contains(x, y) {
                        store::set_wallpaper(name);
                    }
                }
            }
            2 => {
                for row in 0..2 {
                    let (tx, ty) = Self::toggle_pos(row);
                    if Rect::new(tx - 10, ty - 6, 66, 38).contains(x, y) {
                        if row == 0 {
                            store::set_animations(!store::animations());
                        } else {
                            store::set_clock24(!store::clock24());
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn type_char(&mut self, ch: char) {
        self.more.typed(SECTIONS[self.section], ch);
        if self.hex_focus && self.hex.chars().count() < 7 && (ch == '#' || ch.is_ascii_hexdigit()) {
            self.hex.push(ch);
            self.msg = None;
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::new()
    }
}

impl App for Settings {
    fn title(&self) -> String {
        "Settings".into()
    }
    fn size(&self) -> (u32, u32) {
        (W, H)
    }

    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        // sidebar
        c.fill_rect(Rect::new(0, 0, SIDEBAR, H as i32), theme::panel());
        c.fill_rect(Rect::new(SIDEBAR - 1, 0, 1, H as i32), theme::border());
        c.text(20, 28, "Settings", 3, theme::text());
        for (i, name) in SECTIONS.iter().enumerate() {
            let r = Self::sidebar_item(i);
            if i == self.section {
                c.rrect(r, 10, theme::accent_soft());
                c.text(r.x + 12, r.y + 10, name, 2, theme::accent_dark());
            } else {
                c.text(r.x + 12, r.y + 10, name, 2, theme::text_dim());
            }
        }

        match self.section {
            0 => {
                ui::heading(c, CX, 28, "Appearance", "mode and colour");
                ui::card(c, Rect::new(CX, 58, CW, 68));
                c.text(CX + 20, 78, "Mode", 2, theme::text());
                c.text(CX + 20, 100, "Window colours", 2, theme::text_dim());
                ui::segmented(c, Self::mode_control(), &["Light", "Dark"], store::dark() as usize);

                ui::card(c, Rect::new(CX, 144, CW, 220));
                c.text(CX + 20, 164, "Accent colour", 2, theme::text());
                c.text(CX + 20, 186, "Buttons and highlights", 2, theme::text_dim());
                for (i, (_, color)) in PRESETS.iter().enumerate() {
                    let (cx, cy) = Self::swatch_center(i);
                    ui::swatch(c, cx, cy, 14, *color, *color == store::accent());
                }
                c.text(CX + 20, 292, "Custom", 2, theme::text());
                let f = Self::hex_field();
                ui::pill(c, f, theme::bg());
                c.rrect_stroke(f, 17, if self.hex_focus { theme::accent() } else { theme::border() });
                let shown = if self.hex_focus { self.hex.clone() } else { store::to_hex(store::accent()) };
                let end = c.text(f.x + 16, f.y + 10, &shown, 2, theme::text());
                if self.hex_focus {
                    c.fill_rect(Rect::new(end, f.y + 8, 2, 18), theme::accent());
                }
                ui::button(c, Self::hex_apply(), "Apply", true);
                let p = Self::hex_preview();
                ui::pill(c, p, theme::accent());
                c.text_center(p, "Aa", 2, theme::on_accent());
                let hint = self.msg.clone().unwrap_or_else(|| "Type a hex colour, press Enter".into());
                c.text(CX + 20, 334, &hint, 2, theme::text_dim());
            }
            1 => {
                ui::heading(c, CX, 28, "Wallpaper", "follows your theme");
                self.refresh_thumbs();
                let current = store::wallpaper();
                for (i, (name, img)) in self.thumbs.iter().enumerate() {
                    let r = Self::thumb(i);
                    let mut t = img.clone();
                    t.erase_outside_rrect(12);
                    c.blit(&t, r.x, r.y);
                    if *name == current {
                        c.rrect_stroke(Rect::new(r.x - 3, r.y - 3, r.w + 6, r.h + 6), 15, theme::accent());
                        c.rrect_stroke(Rect::new(r.x - 2, r.y - 2, r.w + 4, r.h + 4), 14, theme::accent());
                    } else {
                        c.rrect_stroke(r, 12, theme::border());
                    }
                    let label = wallpaper::label(name);
                    c.text(r.x + (r.w - Canvas::text_width(label, 2)) / 2, r.y + r.h + 12, label, 2, if *name == current { theme::text() } else { theme::text_dim() });
                }
            }
            2 => {
                ui::heading(c, CX, 28, "Windows", "effects and clock");
                ui::card(c, Rect::new(CX, 58, CW, 116));
                for (row, (label, note, on)) in [("Animations", "Open, minimize, zoom", store::animations()), ("24-hour clock", "13:05 instead of 1:05 PM", store::clock24())].iter().enumerate() {
                    let y = 74 + row as i32 * 56;
                    c.text(CX + 20, y, label, 2, theme::text());
                    c.text(CX + 20, y + 22, note, 2, theme::text_dim());
                    let (tx, ty) = Self::toggle_pos(row);
                    ui::toggle(c, tx, ty, *on);
                }
                c.fill_rect(Rect::new(CX + 20, 118, CW - 40, 1), theme::border());
                self.more.draw(c, "Windows");
            }
            3..=7 => self.more.draw(c, SECTIONS[self.section]),
            _ => {
                ui::heading(c, CX, 28, "About", "");
                ui::card(c, Rect::new(CX, 58, CW, 150));
                c.blit(&icons::logo(72), CX + 24, 80);
                c.text(CX + 116, 88, "DiomedesOS", 3, theme::text());
                c.text(CX + 116, 122, "Version 0.1 (prototype)", 2, theme::text_dim());
                c.text(CX + 116, 146, "Shell: DiomedesOS Shell", 2, theme::text_dim());
                c.text(CX + 116, 170, "Toolkit: seed", 2, theme::text_dim());
            }
        }
    }

    fn wants_combos(&self) -> bool {
        self.more.recording
    }
    fn tick(&mut self, _now: u64) -> bool {
        self.more.poll()
    }
    fn event(&mut self, e: &Event) {
        match *e {
            Event::Combo(m, k) if self.more.recording => self.more.record(m, k),
            Event::Key(Key::Backspace) if !self.hex_focus => self.more.backspace(SECTIONS[self.section]),
            Event::Key(Key::Enter) if !self.hex_focus => self.more.enter(SECTIONS[self.section]),
            Event::Down(x, y) => self.click(x, y),
            Event::Char(ch) => self.type_char(ch),
            Event::Key(Key::Backspace) if self.hex_focus => {
                self.hex.pop();
                self.msg = None;
            }
            Event::Key(Key::Enter) if self.hex_focus => self.apply_hex(),
            Event::Key(Key::Escape) => self.hex_focus = false,
            Event::Shortcut(seed::Shortcut::Paste) if self.hex_focus => {
                let clip = seed::clipboard::get();
                for ch in clip.trim().chars() {
                    self.type_char(ch);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guard() -> std::sync::MutexGuard<'static, ()> {
        let g = store::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        store::reset_for_tests();
        g
    }
    fn click(s: &mut Settings, r: Rect) {
        s.event(&Event::Down(r.x + r.w / 2, r.y + r.h / 2));
    }
    fn type_str(s: &mut Settings, text: &str) {
        text.chars().for_each(|c| s.event(&Event::Char(c)));
    }

    #[test]
    fn sidebar_switches_sections() {
        let _g = guard();
        let mut s = Settings::new();
        for i in [1, 2, 3, 0] {
            click(&mut s, Settings::sidebar_item(i));
            assert_eq!(s.section(), i);
        }
    }

    #[test]
    fn mode_control_switches_light_and_dark() {
        let _g = guard();
        let mut s = Settings::new();
        let seg = ui::segments(Settings::mode_control(), 2);
        click(&mut s, seg[1]);
        assert!(store::dark());
        click(&mut s, seg[0]);
        assert!(!store::dark());
        store::reset_for_tests();
    }

    #[test]
    fn swatches_set_the_accent() {
        let _g = guard();
        let mut s = Settings::new();
        for (i, (_, color)) in PRESETS.iter().enumerate() {
            let (cx, cy) = Settings::swatch_center(i);
            s.event(&Event::Down(cx, cy));
            assert_eq!(store::accent(), *color, "preset {}", i);
        }
        assert_eq!(s.hex, store::to_hex(PRESETS[7].1));
        // a click on empty card space changes nothing
        s.event(&Event::Down(CX + 300, 190));
        assert_eq!(store::accent(), PRESETS[7].1);
        store::reset_for_tests();
    }

    #[test]
    fn custom_hex_entry_applies_valid_and_rejects_invalid_colours() {
        let _g = guard();
        let mut s = Settings::new();
        type_str(&mut s, "#123456"); // not focused: typing does nothing
        assert_eq!(store::accent(), PRESETS[0].1);
        click(&mut s, Settings::hex_field());
        assert!(s.hex_focus);
        for _ in 0..8 {
            s.event(&Event::Key(Key::Backspace));
        }
        type_str(&mut s, "#ff8800zz"); // non-hex characters are ignored
        assert_eq!(s.hex, "#ff8800");
        type_str(&mut s, "1"); // already 7 characters
        assert_eq!(s.hex, "#ff8800");
        s.event(&Event::Key(Key::Enter));
        assert_eq!(store::accent(), Color::rgb(255, 136, 0));
        assert!(s.msg.as_deref().unwrap().contains("#ff8800"));
        assert!(!s.hex_focus);
        // invalid input keeps the old accent and explains
        click(&mut s, Settings::hex_field());
        for _ in 0..8 {
            s.event(&Event::Key(Key::Backspace));
        }
        type_str(&mut s, "#12");
        click(&mut s, Settings::hex_apply());
        assert_eq!(store::accent(), Color::rgb(255, 136, 0));
        assert!(s.msg.as_deref().unwrap().contains("Not a colour"));
        s.event(&Event::Key(Key::Escape));
        assert!(!s.hex_focus);
        store::reset_for_tests();
    }

    #[test]
    fn hex_paste() {
        let _g = guard();
        seed::clipboard::set("  #0a84ff \n");
        let mut s = Settings::new();
        click(&mut s, Settings::hex_field());
        for _ in 0..8 {
            s.event(&Event::Key(Key::Backspace));
        }
        s.event(&Event::Shortcut(seed::Shortcut::Paste));
        s.event(&Event::Key(Key::Enter));
        assert_eq!(store::accent(), Color::rgb(10, 132, 255));
        store::reset_for_tests();
    }

    #[test]
    fn toggles_change_animations_and_clock() {
        let _g = guard();
        let mut s = Settings::new();
        click(&mut s, Settings::sidebar_item(2));
        assert!(store::animations() && !store::clock24());
        let (x, y) = Settings::toggle_pos(0);
        s.event(&Event::Down(x + 20, y + 13));
        assert!(!store::animations());
        let (x, y) = Settings::toggle_pos(1);
        s.event(&Event::Down(x + 20, y + 13));
        assert!(store::clock24());
        let (x, y) = Settings::toggle_pos(0);
        s.event(&Event::Down(x + 20, y + 13));
        assert!(store::animations());
        store::reset_for_tests();
    }

    #[test]
    fn wallpaper_picker_selects_by_click() {
        let _g = guard();
        let mut s = Settings::new();
        click(&mut s, Settings::sidebar_item(1));
        let names = wallpaper::names();
        for (i, n) in names.iter().enumerate() {
            click(&mut s, Settings::thumb(i));
            assert_eq!(store::wallpaper(), *n);
        }
        store::reset_for_tests();
    }

    #[test]
    fn every_section_draws_in_both_modes_and_follows_the_theme() {
        let _g = guard();
        for dark in [false, true] {
            store::set_dark(dark);
            let mut s = Settings::new();
            for sec in 0..SECTIONS.len() {
                click(&mut s, Settings::sidebar_item(sec));
                let mut c = Canvas::new(W, H);
                s.draw(&mut c);
                assert_eq!(c.get(W as i32 - 4, H as i32 - 4).unwrap(), theme::bg(), "section {} dark={}", sec, dark);
                assert_eq!(c.get(4, H as i32 - 4).unwrap(), theme::panel(), "sidebar uses the panel colour");
            }
        }
        store::reset_for_tests();
    }

    #[test]
    fn changes_are_saved_to_disk() {
        let _g = guard();
        let path = std::env::temp_dir().join(format!("settings-app-{}/s.txt", std::process::id()));
        store::load_from(&path);
        let mut s = Settings::new();
        let seg = ui::segments(Settings::mode_control(), 2);
        click(&mut s, seg[1]);
        let (cx, cy) = Settings::swatch_center(1);
        s.event(&Event::Down(cx, cy));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("dark=true") && text.contains("accent=#0a84ff"), "{}", text);
        store::reset_for_tests();
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
