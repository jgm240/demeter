//! About DiomedesOS.
use seed::{icons, theme, ui, App, Canvas, Event, Rect};
use std::process::Command;

pub fn kernel_string() -> String {
    Command::new("uname")
        .args(["-sr"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Darwin".into())
}

pub struct About {
    kernel: String,
}

impl About {
    pub fn new(kernel: String) -> Self {
        About { kernel }
    }
}

impl App for About {
    fn title(&self) -> String {
        "About DiomedesOS".into()
    }
    fn size(&self) -> (u32, u32) {
        (380, 270)
    }

    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        ui::card(c, Rect::new(12, 12, c.w as i32 - 24, c.h as i32 - 24));
        let mid = c.w as i32 / 2;
        c.blit(&icons::logo(96), mid - 48, 28);
        let t = "DiomedesOS";
        c.text(mid - (Canvas::text_width(t, 3) - 3) / 2, 134, t, 3, theme::text());
        let lines = [
            "Version 0.1 (prototype)".to_string(),
            format!("Kernel: {}", self.kernel),
            "Shell: DiomedesOS Shell".to_string(),
            "Toolkit: seed".to_string(),
        ];
        for (i, l) in lines.iter().enumerate() {
            let w = Canvas::text_width(l, 2) - 2;
            c.text(mid - w / 2, 170 + i as i32 * 22, l, 2, theme::text_dim());
        }
    }

    fn event(&mut self, _e: &Event) {}
}
