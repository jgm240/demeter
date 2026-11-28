//! Logs: the system journal (`journalctl`) with a filter box. Falls back to /var/log/syslog.
use crate::kit::{self, HEAD};
use seed::{theme, ui, App, Canvas, Event, Key, Rect, Shortcut};

pub struct Logs {
    lines: Vec<String>,
    filter: String,
    off: usize,
    follow: bool,
}

pub fn filter_lines<'a>(lines: &'a [String], q: &str) -> Vec<&'a String> {
    let q = q.to_lowercase();
    lines.iter().filter(|l| q.is_empty() || l.to_lowercase().contains(&q)).collect()
}

impl Logs {
    pub fn new() -> Self {
        let text = kit::run("journalctl", &["-n", "400", "--no-pager", "-o", "short"]).or_else(|| std::fs::read_to_string("/var/log/syslog").ok()).unwrap_or_else(|| "No system log is available here.".into());
        Logs::from_text(&text)
    }
    pub fn from_text(text: &str) -> Self {
        let lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
        Logs { off: lines.len(), lines, filter: String::new(), follow: true }
    }
    fn visible(&self, h: i32) -> usize {
        ((h - HEAD - 50) / 18).max(1) as usize
    }
}

impl Default for Logs {
    fn default() -> Self {
        Self::new()
    }
}

impl App for Logs {
    fn title(&self) -> String {
        "Logs".into()
    }
    fn size(&self) -> (u32, u32) {
        (760, 480)
    }
    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        let shown = filter_lines(&self.lines, &self.filter);
        kit::header(c, "Logs", &format!("{} lines", shown.len()));
        let vis = self.visible(c.h as i32);
        let max_off = shown.len().saturating_sub(vis);
        if self.follow {
            self.off = max_off;
        }
        self.off = self.off.min(max_off);
        let area = Rect::new(10, HEAD + 2, c.w as i32 - 20, c.h as i32 - HEAD - 52);
        ui::card(c, area);
        for (i, l) in shown.iter().skip(self.off).take(vis).enumerate() {
            c.text(area.x + 10, area.y + 8 + i as i32 * 18, &kit::truncate(l, ((area.w - 20) / 12) as usize), 2, theme::text());
        }
        let input = Rect::new(12, c.h as i32 - 40, c.w as i32 - 24, 30);
        ui::pill(c, input, theme::surface());
        c.rrect_stroke(input, 15, if self.filter.is_empty() { theme::border() } else { theme::accent() });
        if self.filter.is_empty() {
            c.text(input.x + 16, input.y + 8, "Filter...", 2, theme::text_dim());
        } else {
            let end = c.text(input.x + 16, input.y + 8, &self.filter, 2, theme::text());
            c.fill_rect(Rect::new(end, input.y + 7, 2, 16), theme::accent());
        }
    }
    fn event(&mut self, e: &Event) {
        match *e {
            Event::Char(ch) if !ch.is_control() => {
                self.filter.push(ch);
                self.follow = true;
            }
            Event::Key(Key::Backspace) => {
                self.filter.pop();
            }
            Event::Shortcut(Shortcut::Paste) => self.filter.push_str(&seed::clipboard::get().replace('\n', " ")),
            Event::Scroll(_, _, d) => {
                let (n, vis) = (filter_lines(&self.lines, &self.filter).len(), self.visible(self.size().1 as i32));
                self.follow = false;
                kit::scroll(&mut self.off, d, n, vis);
                if self.off >= n.saturating_sub(vis) {
                    self.follow = true;
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filtering_scrolling_and_drawing() {
        let text: String = (0..100).map(|i| format!("Nov 27 host app[{}]: message {}\n", i, if i % 10 == 0 { "ERROR" } else { "ok" })).collect();
        let mut l = Logs::from_text(&text);
        let mut c = Canvas::new(760, 480);
        l.draw(&mut c);
        assert!(l.follow && l.off > 0, "starts at the newest lines");
        l.event(&Event::Scroll(10, 10, -500));
        assert!(!l.follow && l.off == 0, "scrolling up stops following");
        l.draw(&mut c);
        l.event(&Event::Scroll(10, 10, 500));
        assert!(l.follow, "reaching the bottom follows again");
        for ch in "error".chars() {
            l.event(&Event::Char(ch));
        }
        assert_eq!(filter_lines(&l.lines, &l.filter).len(), 10);
        l.draw(&mut c);
        for _ in 0..5 {
            l.event(&Event::Key(Key::Backspace));
        }
        assert!(l.filter.is_empty());
        let empty = Logs::from_text("");
        assert_eq!(empty.lines.len(), 0);
    }
}
