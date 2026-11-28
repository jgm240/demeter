//! Stem with tabs: several terminal sessions in one window. The plain `Stem` is one session.
use crate::stem::Stem;
use seed::{theme, ui, App, Canvas, Event, Rect, Request};
use std::path::PathBuf;

const TAB_H: i32 = 34;
const MAX_TABS: usize = 8;

pub struct StemTabs {
    home: PathBuf,
    tabs: Vec<Stem>,
    active: usize,
}

impl StemTabs {
    pub fn new(home: PathBuf) -> Self {
        StemTabs { tabs: vec![Stem::new(home.clone())], home, active: 0 }
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }
    pub fn active(&self) -> usize {
        self.active
    }
    pub fn session(&mut self, i: usize) -> Option<&mut Stem> {
        self.tabs.get_mut(i)
    }

    pub fn new_tab(&mut self) {
        if self.tabs.len() < MAX_TABS {
            self.tabs.push(Stem::new(self.home.clone()));
            self.active = self.tabs.len() - 1;
        }
    }

    pub fn close_tab(&mut self, i: usize) {
        if self.tabs.len() > 1 && i < self.tabs.len() {
            self.tabs.remove(i);
            self.active = self.active.min(self.tabs.len() - 1);
        }
    }

    fn tab_width(&self, w: i32) -> i32 {
        ((w - 50) / self.tabs.len() as i32).clamp(60, 150)
    }

    fn tab_rect(&self, i: usize, w: i32) -> Rect {
        let tw = self.tab_width(w);
        Rect::new(8 + i as i32 * (tw + 4), 4, tw, TAB_H - 8)
    }

    fn plus_rect(&self, w: i32) -> Rect {
        let tw = self.tab_width(w);
        Rect::new(8 + self.tabs.len() as i32 * (tw + 4), 4, 28, TAB_H - 8)
    }
}

impl App for StemTabs {
    fn title(&self) -> String {
        "Stem".into()
    }
    fn size(&self) -> (u32, u32) {
        let (w, h) = self.tabs[0].size();
        (w, h + TAB_H as u32)
    }
    fn take_request(&mut self) -> Option<Request> {
        self.tabs[self.active].take_request()
    }
    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        let w = c.w as i32;
        for i in 0..self.tabs.len() {
            let r = self.tab_rect(i, w);
            let on = i == self.active;
            ui::pill(c, r, if on { theme::accent_soft() } else { theme::panel() });
            c.rrect_stroke(r, r.h / 2, if on { theme::accent() } else { theme::border() });
            let label = format!("Stem {}", i + 1);
            c.text(r.x + 12, r.y + (r.h - 14) / 2, &label, 2, if on { theme::accent_dark() } else { theme::text_dim() });
            if self.tabs.len() > 1 {
                c.text(r.x + r.w - 22, r.y + (r.h - 14) / 2, "x", 2, theme::text_dim());
            }
        }
        let p = self.plus_rect(w);
        if self.tabs.len() < MAX_TABS {
            ui::pill(c, p, theme::panel());
            c.text_center(p, "+", 2, theme::text());
        }
        let mut body = Canvas::new(c.w, (c.h as i32 - TAB_H).max(1) as u32);
        self.tabs[self.active].draw(&mut body);
        c.blit(&body, 0, TAB_H);
    }
    fn event(&mut self, e: &Event) {
        let w = self.size().0 as i32;
        match *e {
            Event::Down(x, y) if y < TAB_H => {
                if self.plus_rect(w).contains(x, y) {
                    self.new_tab();
                    return;
                }
                for i in 0..self.tabs.len() {
                    let r = self.tab_rect(i, w);
                    if r.contains(x, y) {
                        if self.tabs.len() > 1 && x > r.x + r.w - 28 {
                            self.close_tab(i);
                        } else {
                            self.active = i;
                        }
                        return;
                    }
                }
            }
            Event::Down(x, y) => self.tabs[self.active].event(&Event::Down(x, y - TAB_H)),
            Event::Move(x, y) => self.tabs[self.active].event(&Event::Move(x, y - TAB_H)),
            Event::Up(x, y) => self.tabs[self.active].event(&Event::Up(x, y - TAB_H)),
            Event::Scroll(x, y, d) => self.tabs[self.active].event(&Event::Scroll(x, y - TAB_H, d)),
            other => self.tabs[self.active].event(&other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seed::Key;

    #[test]
    fn tabs_open_switch_close_and_keep_their_own_history() {
        let mut t = StemTabs::new(std::env::temp_dir());
        assert_eq!(t.tab_count(), 1);
        let w = t.size().0 as i32;
        let plus = t.plus_rect(w);
        t.event(&Event::Down(plus.x + 5, plus.y + 5));
        assert_eq!((t.tab_count(), t.active()), (2, 1));
        for ch in "echo second".chars() {
            t.event(&Event::Char(ch));
        }
        t.event(&Event::Key(Key::Enter));
        assert!(t.session(1).unwrap().lines.len() > 1, "the active tab got the command");
        assert_eq!(t.session(0).unwrap().lines.len(), 1, "the other tab is untouched");
        let r0 = t.tab_rect(0, w);
        t.event(&Event::Down(r0.x + 10, r0.y + 5));
        assert_eq!(t.active(), 0);
        let r1 = t.tab_rect(1, w);
        t.event(&Event::Down(r1.x + r1.w - 8, r1.y + 5)); // the x on tab two
        assert_eq!(t.tab_count(), 1);
        t.close_tab(0);
        assert_eq!(t.tab_count(), 1, "the last tab cannot be closed");
        for _ in 0..12 {
            t.new_tab();
        }
        assert_eq!(t.tab_count(), MAX_TABS);
        let mut c = Canvas::new(w as u32, t.size().1);
        t.draw(&mut c);
        t.event(&Event::Scroll(10, 100, 3));
        t.event(&Event::Down(50, 100));
        assert!(t.take_request().is_none());
    }
}
