//! The two menu-bar drop-downs: the notification centre and quick settings.
use crate::search::Power;
use seed::{settings, theme, ui, Canvas, Color, Event, Key, Rect};

pub const PANEL_W: i32 = 372;
const TOP: i32 = 38; // below the menu bar

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub title: String,
    pub text: String,
    pub when: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Notifications,
    Quick,
}

#[derive(Debug, PartialEq)]
pub enum Out {
    None,
    Close,
    Lock,
    OpenSettings,
    Power(Power),
    ClearAll,
    Dismiss(usize),
    /// A setting changed that the shell must react to (theme, wallpaper-derived accent, ...).
    Changed,
}

pub const ACCENTS: [(u8, u8, u8); 8] = [
    (76, 175, 80), (0, 150, 136), (2, 136, 209), (92, 107, 192), (171, 71, 188), (233, 30, 99), (255, 112, 67), (255, 179, 0),
];

/// (setting key or "dark"/"animations"/"clock24", label)
pub const TILES: [(&str, &str); 6] = [
    ("dark", "Dark mode"),
    ("dnd", "Do not disturb"),
    ("animations", "Animations"),
    ("auto_dark", "Auto dark"),
    ("clock24", "24-hour clock"),
    ("accent_auto", "Accent from wallpaper"),
];

pub fn tile_on(key: &str) -> bool {
    match key {
        "dark" => settings::dark(),
        "animations" => settings::animations(),
        "clock24" => settings::clock24(),
        k => settings::get_bool(k, false),
    }
}

fn tile_toggle(key: &str) {
    let v = !tile_on(key);
    match key {
        "dark" => {
            settings::set_dark(v);
            settings::set_bool("auto_dark", false); // choosing by hand switches the schedule off
        }
        "animations" => settings::set_animations(v),
        "clock24" => settings::set_clock24(v),
        k => settings::set_bool(k, v),
    }
}

pub struct Panel {
    pub kind: Kind,
    w: i32,
}

impl Panel {
    pub fn new(kind: Kind, screen_w: i32) -> Panel {
        Panel { kind, w: screen_w }
    }

    pub fn rect(&self, notices: usize) -> Rect {
        let h = match self.kind {
            Kind::Quick => 14 + 28 + 3 * 70 + 16 + 40 + 16 + 46 + 18,
            Kind::Notifications => 14 + 36 + (notices.clamp(1, 6) as i32) * 70 + 14,
        };
        Rect::new(self.w - PANEL_W - 12, TOP, PANEL_W, h)
    }

    fn tile_rect(&self, i: usize) -> Rect {
        let r = self.rect(0);
        Rect::new(r.x + 14 + (i as i32 % 2) * 170, r.y + 14 + 28 + (i as i32 / 2) * 70, 164, 62)
    }
    fn swatch_pos(&self, i: usize) -> (i32, i32) {
        let r = self.rect(0);
        (r.x + 34 + i as i32 * 42, r.y + 14 + 28 + 3 * 70 + 16 + 20)
    }
    fn button_rect(&self, i: usize) -> Rect {
        let r = self.rect(0);
        let y = r.y + r.h - 18 - 46;
        Rect::new(r.x + 14 + i as i32 * 87, y, 80, 46)
    }
    fn clear_rect(&self, notices: usize) -> Rect {
        let r = self.rect(notices);
        Rect::new(r.x + r.w - 14 - 90, r.y + 12, 90, 28)
    }
    fn notice_rect(&self, i: usize, notices: usize) -> Rect {
        let r = self.rect(notices);
        Rect::new(r.x + 12, r.y + 14 + 36 + i as i32 * 70, r.w - 24, 64)
    }

    pub fn event(&mut self, e: &Event, notices: usize) -> Out {
        match *e {
            Event::Key(Key::Escape) => Out::Close,
            Event::Down(x, y) => {
                let r = self.rect(notices);
                if !r.contains(x, y) {
                    return Out::Close;
                }
                match self.kind {
                    Kind::Quick => {
                        for (i, (key, _)) in TILES.iter().enumerate() {
                            if self.tile_rect(i).contains(x, y) {
                                tile_toggle(key);
                                return Out::Changed;
                            }
                        }
                        for (i, (cr, cg, cb)) in ACCENTS.iter().enumerate() {
                            let (sx, sy) = self.swatch_pos(i);
                            if (x - sx).pow(2) + (y - sy).pow(2) <= 17 * 17 {
                                settings::set_accent(Color::rgb(*cr, *cg, *cb));
                                settings::set_bool("accent_auto", false);
                                return Out::Changed;
                            }
                        }
                        match (0..4).find(|&i| self.button_rect(i).contains(x, y)) {
                            Some(0) => Out::Lock,
                            Some(1) => Out::OpenSettings,
                            Some(2) => Out::Power(Power::Restart),
                            Some(3) => Out::Power(Power::Shutdown),
                            _ => Out::None,
                        }
                    }
                    Kind::Notifications => {
                        if notices > 0 && self.clear_rect(notices).contains(x, y) {
                            return Out::ClearAll;
                        }
                        (0..notices.min(6)).find(|&i| self.notice_rect(i, notices).contains(x, y)).map_or(Out::None, Out::Dismiss)
                    }
                }
            }
            _ => Out::None,
        }
    }

    pub fn draw(&self, c: &mut Canvas, notices: &[Notice]) {
        let r = self.rect(notices.len());
        c.shadow(r, 20);
        c.rrect(r, 20, theme::surface());
        c.rrect_stroke(r, 20, theme::border());
        match self.kind {
            Kind::Quick => {
                c.text(r.x + 18, r.y + 18, "QUICK SETTINGS", 2, theme::text_dim());
                for (i, (key, label)) in TILES.iter().enumerate() {
                    let t = self.tile_rect(i);
                    let on = tile_on(key);
                    c.rrect(t, 16, if on { theme::accent() } else { theme::panel() });
                    if !on {
                        c.rrect_stroke(t, 16, theme::border());
                    }
                    let fg = if on { theme::on_accent() } else { theme::text() };
                    let shown: String = label.chars().take(13).collect();
                    c.text(t.x + 14, t.y + 12, &shown, 2, fg);
                    c.text(t.x + 14, t.y + 36, if on { "On" } else { "Off" }, 2, if on { fg } else { theme::text_dim() });
                }
                for (i, (cr, cg, cb)) in ACCENTS.iter().enumerate() {
                    let (sx, sy) = self.swatch_pos(i);
                    let col = Color::rgb(*cr, *cg, *cb);
                    ui::swatch(c, sx, sy, 12, col, settings::accent() == col && !settings::get_bool("accent_auto", false));
                }
                for (i, label) in ["Lock", "Settings", "Restart", "Shut down"].iter().enumerate() {
                    let b = self.button_rect(i);
                    c.rrect(b, 14, if i == 3 { Color::rgb(214, 69, 65) } else { theme::panel() });
                    if i != 3 {
                        c.rrect_stroke(b, 14, theme::border());
                    }
                    let shown: String = label.chars().take(6).collect();
                    c.text_center(b, &shown, 2, if i == 3 { theme::WHITE } else { theme::text() });
                }
            }
            Kind::Notifications => {
                c.text(r.x + 18, r.y + 18, "NOTIFICATIONS", 2, theme::text_dim());
                if notices.is_empty() {
                    c.text_center(Rect::new(r.x, r.y + 50, r.w, 70), "You're all caught up", 2, theme::text_dim());
                    return;
                }
                ui::button(c, self.clear_rect(notices.len()), "Clear all", false);
                for (i, n) in notices.iter().take(6).enumerate() {
                    let nr = self.notice_rect(i, notices.len());
                    c.rrect(nr, 14, theme::panel());
                    let title: String = n.title.chars().take(24).collect();
                    c.text(nr.x + 14, nr.y + 10, &title, 2, theme::text());
                    let ww = Canvas::text_width(&n.when, 2);
                    c.text(nr.x + nr.w - ww - 14, nr.y + 10, &n.when, 2, theme::text_dim());
                    let body: String = n.text.chars().take(((nr.w - 28) / 12) as usize).collect();
                    c.text(nr.x + 14, nr.y + 36, &body, 2, theme::text_dim());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(t: &str) -> Notice {
        Notice { title: t.into(), text: "something happened".into(), when: "12:00".into() }
    }

    #[test]
    fn quick_tiles_toggle_settings_and_report_a_change() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        let mut p = Panel::new(Kind::Quick, 1280);
        let t = p.tile_rect(0);
        assert_eq!(p.event(&Event::Down(t.x + 10, t.y + 10), 0), Out::Changed);
        assert!(settings::dark());
        let dnd = p.tile_rect(1);
        p.event(&Event::Down(dnd.x + 10, dnd.y + 10), 0);
        assert!(settings::get_bool("dnd", false));
        p.event(&Event::Down(dnd.x + 10, dnd.y + 10), 0);
        assert!(!settings::get_bool("dnd", false));
        settings::set_bool("auto_dark", true);
        p.event(&Event::Down(t.x + 10, t.y + 10), 0);
        assert!(!settings::dark() && !settings::get_bool("auto_dark", true), "a manual choice switches the schedule off");
        settings::reset_for_tests();
    }

    #[test]
    fn swatches_set_the_accent_and_buttons_report_actions() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        settings::set_bool("accent_auto", true);
        let mut p = Panel::new(Kind::Quick, 1280);
        let (sx, sy) = p.swatch_pos(2);
        assert_eq!(p.event(&Event::Down(sx, sy), 0), Out::Changed);
        assert_eq!(settings::accent(), Color::rgb(2, 136, 209));
        assert!(!settings::get_bool("accent_auto", true));
        let pts: Vec<(i32, i32)> = (0..4).map(|i| { let r = p.button_rect(i); (r.x + 5, r.y + 5) }).collect();
        let outs: Vec<Out> = pts.iter().map(|&(x, y)| p.event(&Event::Down(x, y), 0)).collect();
        assert_eq!(outs, vec![Out::Lock, Out::OpenSettings, Out::Power(Power::Restart), Out::Power(Power::Shutdown)]);
        assert_eq!(p.event(&Event::Down(5, 500), 0), Out::Close, "clicking outside closes");
        assert_eq!(p.event(&Event::Key(Key::Escape), 0), Out::Close);
        settings::reset_for_tests();
    }

    #[test]
    fn notifications_can_be_dismissed_or_cleared() {
        let mut p = Panel::new(Kind::Notifications, 1280);
        let n = 3;
        let r = p.notice_rect(1, n);
        assert_eq!(p.event(&Event::Down(r.x + 5, r.y + 5), n), Out::Dismiss(1));
        let c = p.clear_rect(n);
        assert_eq!(p.event(&Event::Down(c.x + 5, c.y + 5), n), Out::ClearAll);
        assert_eq!(p.event(&Event::Down(c.x + 5, c.y + 5), 0), Out::None, "no clear button when empty");
    }

    #[test]
    fn panels_draw_in_both_themes() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        for dark in [false, true] {
            settings::set_dark(dark);
            for kind in [Kind::Quick, Kind::Notifications] {
                let p = Panel::new(kind, 1280);
                let mut c = Canvas::new(1280, 720);
                p.draw(&mut c, &[]);
                p.draw(&mut c, &(0..9).map(|i| notice(&format!("N{}", i))).collect::<Vec<_>>());
                assert!(p.rect(9).h <= 14 + 36 + 6 * 70 + 14);
            }
        }
        settings::reset_for_tests();
    }
}
