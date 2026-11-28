//! Calendar: a month view with today highlighted and notes per day, saved to a text file
//! (`YYYY-MM-DD text` per line).
use crate::kit::{self, HEAD};
use seed::localtime::{self, days_in_month, weekday, MONTHS, WEEKDAYS};
use seed::{theme, ui, App, Canvas, Event, Key, Rect, Request};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

pub struct Calendar {
    year: i32,
    month: u32,
    sel: u32,
    today: (i32, u32, u32),
    notes: BTreeMap<String, Vec<String>>,
    input: String,
    store: Option<PathBuf>,
    req: Option<Request>,
}

fn key(y: i32, m: u32, d: u32) -> String {
    format!("{:04}-{:02}-{:02}", y, m, d)
}

impl Calendar {
    pub fn new(store: Option<PathBuf>) -> Self {
        let t = localtime::now();
        Calendar::at(t.year, t.month, t.day, store)
    }

    pub fn at(y: i32, m: u32, d: u32, store: Option<PathBuf>) -> Self {
        let mut c = Calendar { year: y, month: m, sel: d, today: (y, m, d), notes: BTreeMap::new(), input: String::new(), store, req: None };
        if let Some(text) = c.store.as_ref().and_then(|p| fs::read_to_string(p).ok()) {
            for l in text.lines() {
                if let Some((k, v)) = l.split_once(' ') {
                    c.notes.entry(k.to_string()).or_default().push(v.to_string());
                }
            }
        }
        c
    }

    fn save(&self) {
        if let Some(p) = &self.store {
            if let Some(d) = p.parent() {
                let _ = fs::create_dir_all(d);
            }
            let body: String = self.notes.iter().flat_map(|(k, v)| v.iter().map(move |n| format!("{} {}\n", k, n))).collect();
            let _ = fs::write(p, body);
        }
    }

    pub fn notes_on(&self, d: u32) -> &[String] {
        self.notes.get(&key(self.year, self.month, d)).map(|v| v.as_slice()).unwrap_or(&[])
    }

    pub fn shift(&mut self, months: i32) {
        let n = self.year * 12 + (self.month as i32 - 1) + months;
        self.year = n.div_euclid(12);
        self.month = (n.rem_euclid(12) + 1) as u32;
        self.sel = self.sel.min(days_in_month(self.year, self.month));
    }

    fn cell(&self, c_w: i32, d: u32) -> Rect {
        let first = weekday(self.year, self.month, 1) as i32;
        let (col, row) = ((first + d as i32 - 1) % 7, (first + d as i32 - 1) / 7);
        let cw = (c_w - 20) / 7;
        Rect::new(10 + col * cw, HEAD + 66 + row * 48, cw - 4, 44)
    }
}

impl App for Calendar {
    fn title(&self) -> String {
        "Calendar".into()
    }
    fn size(&self) -> (u32, u32) {
        (560, 560)
    }
    fn take_request(&mut self) -> Option<Request> {
        self.req.take()
    }
    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        kit::header(c, &format!("{} {}", MONTHS[(self.month - 1) as usize], self.year), "< Today >");
        let cw = (c.w as i32 - 20) / 7;
        for (i, w) in WEEKDAYS.iter().enumerate() {
            c.text(10 + i as i32 * cw + 8, HEAD + 44, w, 2, theme::text_dim());
        }
        for d in 1..=days_in_month(self.year, self.month) {
            let r = self.cell(c.w as i32, d);
            let is_today = (self.year, self.month, d) == self.today;
            if d == self.sel {
                c.rrect(r, 12, theme::accent());
            } else if is_today {
                c.rrect_stroke(r, 12, theme::accent());
            } else {
                c.rrect(r, 12, theme::surface());
            }
            let fg = if d == self.sel { theme::on_accent() } else { theme::text() };
            c.text(r.x + 8, r.y + 8, &d.to_string(), 2, fg);
            if !self.notes_on(d).is_empty() {
                c.circle(r.x + r.w - 12, r.y + 12, 4, if d == self.sel { theme::on_accent() } else { theme::accent() });
            }
        }
        let y = c.h as i32 - 110;
        let panel = Rect::new(10, y, c.w as i32 - 20, 100);
        ui::card(c, panel);
        for (i, n) in self.notes_on(self.sel).iter().take(2).enumerate() {
            c.text(panel.x + 16, panel.y + 10 + i as i32 * 20, &kit::truncate(n, ((panel.w - 40) / 12) as usize), 2, theme::text());
        }
        let input = Rect::new(panel.x + 10, panel.y + 58, panel.w - 20, 32);
        ui::pill(c, input, theme::bg());
        c.rrect_stroke(input, 16, if self.input.is_empty() { theme::border() } else { theme::accent() });
        if self.input.is_empty() {
            c.text(input.x + 14, input.y + 9, "Add a note to this day...", 2, theme::text_dim());
        } else {
            let end = c.text(input.x + 14, input.y + 9, &self.input, 2, theme::text());
            c.fill_rect(Rect::new(end, input.y + 8, 2, 16), theme::accent());
        }
    }
    fn event(&mut self, e: &Event) {
        match *e {
            Event::Down(x, y) => {
                let w = self.size().0 as i32;
                if y < HEAD {
                    let right = w - 10 - 100;
                    if x >= right + 70 {
                        self.shift(1);
                    } else if x >= right + 10 && x < right + 60 {
                        let t = self.today;
                        (self.year, self.month, self.sel) = t;
                    } else if x >= right - 10 && x < right + 10 {
                        self.shift(-1);
                    }
                    return;
                }
                for d in 1..=days_in_month(self.year, self.month) {
                    if self.cell(w, d).contains(x, y) {
                        self.sel = d;
                    }
                }
            }
            Event::Char(ch) if !ch.is_control() => self.input.push(ch),
            Event::Key(Key::Backspace) => {
                self.input.pop();
            }
            Event::Key(Key::Enter) => {
                let t = self.input.trim().to_string();
                self.input.clear();
                if !t.is_empty() {
                    self.notes.entry(key(self.year, self.month, self.sel)).or_default().push(t.clone());
                    self.save();
                    self.req = Some(Request::Notify("Calendar".into(), format!("Added: {}", t)));
                }
            }
            Event::Key(Key::Left) => self.sel = self.sel.saturating_sub(1).max(1),
            Event::Key(Key::Right) => self.sel = (self.sel + 1).min(days_in_month(self.year, self.month)),
            Event::Key(Key::Up) => self.sel = if self.sel > 7 { self.sel - 7 } else { self.sel },
            Event::Key(Key::Down) => self.sel = (self.sel + 7).min(days_in_month(self.year, self.month)),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn month_navigation_wraps_years_and_clamps_the_day() {
        let mut c = Calendar::at(2026, 1, 31, None);
        c.shift(1);
        assert_eq!((c.year, c.month, c.sel), (2026, 2, 28));
        c.shift(-2);
        assert_eq!((c.year, c.month), (2025, 12));
        c.shift(13);
        assert_eq!((c.year, c.month), (2027, 1));
    }
    #[test]
    fn notes_save_and_load_and_keys_move_the_selection() {
        let p = std::env::temp_dir().join(format!("cal-{}/c.txt", std::process::id()));
        let _ = fs::remove_dir_all(p.parent().unwrap());
        let mut c = Calendar::at(2026, 11, 27, Some(p.clone()));
        for ch in "Dentist 3pm".chars() {
            c.event(&Event::Char(ch));
        }
        c.event(&Event::Key(Key::Enter));
        assert_eq!(c.notes_on(27), ["Dentist 3pm"]);
        assert!(matches!(c.take_request(), Some(Request::Notify(..))));
        let again = Calendar::at(2026, 11, 1, Some(p.clone()));
        assert_eq!(again.notes.get("2026-11-27").unwrap()[0], "Dentist 3pm");
        c.event(&Event::Key(Key::Left));
        assert_eq!(c.sel, 26);
        c.event(&Event::Key(Key::Down));
        assert_eq!(c.sel, 30);
        c.event(&Event::Key(Key::Down));
        assert_eq!(c.sel, 30, "clamped to the last day");
        let r = c.cell(560, 5);
        c.event(&Event::Down(r.x + 3, r.y + 3));
        assert_eq!(c.sel, 5);
        let mut cv = Canvas::new(560, 560);
        c.draw(&mut cv);
        let _ = fs::remove_dir_all(p.parent().unwrap());
    }
}
