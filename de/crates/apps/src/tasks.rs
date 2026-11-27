//! Tasks: a checklist that saves itself to a plain text file (`[x] done` / `[ ] todo`).
use seed::{theme, ui, App, Canvas, Event, Key, Rect};
use std::fs;
use std::path::PathBuf;

const HEAD: i32 = 44;
const ROW: i32 = 30;
const FOOT: i32 = 48;

pub struct Tasks {
    pub items: Vec<(String, bool)>,
    pub input: String,
    store: Option<PathBuf>,
}

impl Tasks {
    pub fn new(store: Option<PathBuf>) -> Self {
        let mut t = Tasks { items: vec![], input: String::new(), store };
        if let Some(text) = t.store.as_ref().and_then(|p| fs::read_to_string(p).ok()) {
            for l in text.lines() {
                if let Some(rest) = l.strip_prefix("[x] ") {
                    t.items.push((rest.to_string(), true));
                } else if let Some(rest) = l.strip_prefix("[ ] ") {
                    t.items.push((rest.to_string(), false));
                }
            }
        }
        t
    }

    fn save(&self) {
        if let Some(p) = &self.store {
            if let Some(dir) = p.parent() {
                let _ = fs::create_dir_all(dir);
            }
            let body: String = self.items.iter().map(|(t, d)| format!("[{}] {}\n", if *d { 'x' } else { ' ' }, t)).collect();
            let _ = fs::write(p, body); // best effort: a read-only disk must not crash the app
        }
    }

    pub fn add(&mut self) {
        let t = self.input.trim().to_string();
        self.input.clear();
        if !t.is_empty() {
            self.items.push((t, false));
            self.save();
        }
    }

    fn visible(&self, h: u32) -> usize {
        ((h as i32 - HEAD - FOOT) / ROW).max(0) as usize
    }
}

impl App for Tasks {
    fn title(&self) -> String {
        "Tasks".into()
    }
    fn size(&self) -> (u32, u32) {
        (360, 420)
    }

    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        let head = Rect::new(10, 6, c.w as i32 - 20, HEAD - 12);
        ui::pill(c, head, theme::panel());
        c.rrect_stroke(head, head.h / 2, theme::border());
        c.text(head.x + 16, head.y + (head.h - 14) / 2, "Tasks", 2, theme::text());
        let done = self.items.iter().filter(|i| i.1).count();
        let chip = format!("{} of {} done", done, self.items.len());
        let cw = Canvas::text_width(&chip, 2) + 20;
        ui::pill(c, Rect::new(head.x + head.w - cw - 5, head.y + 4, cw, head.h - 8), theme::accent_soft());
        c.text(head.x + head.w - cw + 5, head.y + (head.h - 14) / 2, &chip, 2, theme::accent_dark());
        for (i, (t, d)) in self.items.iter().take(self.visible(c.h)).enumerate() {
            let y = HEAD + i as i32 * ROW;
            ui::card(c, Rect::new(10, y + 2, c.w as i32 - 20, ROW - 4));
            let (bx, by) = (29, y + 15);
            c.circle(bx, by, 9, if *d { theme::accent() } else { theme::border() });
            if !*d {
                c.circle(bx, by, 7, theme::surface());
            } else {
                c.line(bx - 4, by, bx - 1, by + 3, 2, theme::on_accent());
                c.line(bx - 1, by + 3, bx + 5, by - 4, 2, theme::on_accent());
            }
            let color = if *d { theme::text_dim() } else { theme::text() };
            let max = ((c.w as i32 - 46 - 44) / 12) as usize;
            let shown: String = if t.chars().count() > max {
                t.chars().take(max.saturating_sub(2)).chain("..".chars()).collect()
            } else {
                t.clone()
            };
            c.text(46, y + 8, &shown, 2, color);
            if *d {
                c.fill_rect(Rect::new(46, y + 15, Canvas::text_width(&shown, 2), 2), theme::text_dim());
            }
            c.text(c.w as i32 - 30, y + 8, "x", 2, theme::text_dim());
        }
        let input = Rect::new(12, c.h as i32 - FOOT + 8, c.w as i32 - 24, 32);
        ui::pill(c, input, theme::surface());
        c.rrect_stroke(input, 16, if self.input.is_empty() { theme::border() } else { theme::accent() });
        if self.input.is_empty() {
            c.text(input.x + 16, input.y + 9, "Add a task...", 2, theme::text_dim());
        } else {
            let end = c.text(input.x + 16, input.y + 9, &self.input, 2, theme::text());
            c.fill_rect(Rect::new(end, input.y + 8, 2, 16), theme::accent());
        }
    }

    fn event(&mut self, e: &Event) {
        let (w, h) = self.size();
        match *e {
            Event::Char(ch) if !ch.is_control() => self.input.push(ch),
            Event::Shortcut(seed::Shortcut::Paste) => {
                let clip = seed::clipboard::get();
                self.input.extend(clip.lines().next().unwrap_or("").chars().filter(|c| !c.is_control()));
            }
            Event::Key(Key::Backspace) => {
                self.input.pop();
            }
            Event::Key(Key::Enter) => self.add(),
            Event::Down(x, y) if y >= HEAD => {
                let i = ((y - HEAD) / ROW) as usize;
                if i < self.items.len().min(self.visible(h)) {
                    if x >= w as i32 - 40 {
                        self.items.remove(i);
                        self.save();
                    } else if x < 44 {
                        self.items[i].1 = !self.items[i].1;
                        self.save();
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn type_str(t: &mut Tasks, s: &str) {
        s.chars().for_each(|c| t.event(&Event::Char(c)));
        t.event(&Event::Key(Key::Enter));
    }
    #[test]
    fn add_toggle_delete() {
        let mut t = Tasks::new(None);
        type_str(&mut t, "buy milk");
        type_str(&mut t, "   ");
        type_str(&mut t, "ship cultivaros");
        assert_eq!(t.items.len(), 2); // blank ignored
        t.event(&Event::Down(20, HEAD + 5));
        assert!(t.items[0].1);
        t.event(&Event::Down(340, HEAD + 5 + ROW)); // delete second
        assert_eq!(t.items, vec![("buy milk".to_string(), true)]);
    }
    #[test]
    fn persists_roundtrip() {
        let p = std::env::temp_dir().join(format!("tasks-{}/t.txt", std::process::id()));
        let mut t = Tasks::new(Some(p.clone()));
        type_str(&mut t, "one");
        type_str(&mut t, "two");
        t.event(&Event::Down(20, HEAD + 5));
        let again = Tasks::new(Some(p.clone()));
        assert_eq!(again.items, vec![("one".to_string(), true), ("two".to_string(), false)]);
        let _ = fs::remove_dir_all(p.parent().unwrap());
    }

    #[test]
    fn paste_goes_into_the_new_task_box() {
        let _g = seed::clipboard::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        seed::clipboard::set("call mum\nignored second line");
        let mut t = Tasks::new(None);
        t.event(&Event::Shortcut(seed::Shortcut::Paste));
        t.event(&Event::Key(Key::Enter));
        assert_eq!(t.items, vec![("call mum".to_string(), false)]);
    }
}
