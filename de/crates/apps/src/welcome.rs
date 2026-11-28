//! Welcome: a short tour and the keyboard shortcuts, including your own Search shortcut.
use crate::kit::{self, HEAD};
use seed::combo::Combo;
use seed::{settings, theme, ui, App, Canvas, Event, Rect, Request};

const TIPS: [(&str, &str); 6] = [
    ("Search", "Find apps, files, windows and commands; type a sum to calculate"),
    ("Workspaces", "Ctrl+Alt+Left/Right to switch, Ctrl+Alt+1-4 to jump"),
    ("Snap windows", "Ctrl+Shift+Left/Right to snap, Up to maximize, Down to restore"),
    ("Tile windows", "Ctrl+Shift+T arranges every window on the workspace"),
    ("Lock screen", "Ctrl+Alt+L locks; set a password in Settings > Security"),
    ("Screenshot", "Ctrl+Shift+S or Print Screen saves a PNG"),
];

pub struct Welcome {
    req: Option<Request>,
}

impl Welcome {
    pub fn new() -> Self {
        Welcome { req: None }
    }
    pub fn search_shortcut() -> String {
        Combo::parse(&settings::get_or("search_combo", "ctrl+space")).map(|c| c.display()).unwrap_or_else(|| "Ctrl+Space".into())
    }
}

impl Default for Welcome {
    fn default() -> Self {
        Self::new()
    }
}

impl App for Welcome {
    fn title(&self) -> String {
        "Welcome".into()
    }
    fn size(&self) -> (u32, u32) {
        (620, 470)
    }
    fn take_request(&mut self) -> Option<Request> {
        self.req.take()
    }
    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        kit::header(c, "Welcome to DiomedesOS", "");
        let logo = seed::icons::logo(64);
        c.blit(&logo, 24, HEAD + 10);
        c.text(104, HEAD + 18, "A small, friendly desktop,", 2, theme::text());
        c.text(104, HEAD + 40, "based on Debian.", 2, theme::text_dim());
        let key = Welcome::search_shortcut();
        let r = Rect::new(10, HEAD + 84, c.w as i32 - 20, 40);
        ui::card(c, r);
        c.text(r.x + 16, r.y + 13, &format!("Press {} to search anything", key), 2, theme::accent_dark());
        for (i, (t, d)) in TIPS.iter().enumerate() {
            let y = HEAD + 136 + i as i32 * 44;
            c.text(20, y, t, 2, theme::text());
            c.text(20, y + 18, &kit::truncate(d, ((c.w as i32 - 40) / 12) as usize), 2, theme::text_dim());
        }
        ui::button(c, Rect::new(c.w as i32 - 200, c.h as i32 - 48, 180, 36), "Open Settings", true);
    }
    fn event(&mut self, e: &Event) {
        if let Event::Down(x, y) = *e {
            if Rect::new(620 - 200, 470 - 48, 180, 36).contains(x, y) {
                self.req = Some(Request::OpenApp("settings".into()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shows_the_current_search_shortcut_and_opens_settings() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        assert_eq!(Welcome::search_shortcut(), "Ctrl+Space");
        settings::set("search_combo", "alt+k");
        assert_eq!(Welcome::search_shortcut(), "Alt+K");
        let mut w = Welcome::new();
        let mut c = Canvas::new(620, 470);
        w.draw(&mut c);
        w.event(&Event::Down(500, 450));
        assert_eq!(w.take_request(), Some(Request::OpenApp("settings".into())));
        settings::reset_for_tests();
    }
}
