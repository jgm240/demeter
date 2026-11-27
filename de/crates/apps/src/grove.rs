//! Grove: file browser backed by the real filesystem.
use seed::{theme, ui, App, Canvas, Event, Key, Rect, Request};
use std::fs;
use std::path::PathBuf;

const BAR: i32 = 34;
const ROW: i32 = 28;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
}

pub struct Grove {
    pub dir: PathBuf,
    pub entries: Vec<Entry>,
    pub selected: Option<usize>,
    pub scroll: usize,
    request: Option<Request>,
}

impl Grove {
    pub fn new(dir: PathBuf) -> Self {
        let mut g = Grove { dir, entries: vec![], selected: None, scroll: 0, request: None };
        g.reload();
        g
    }

    pub fn reload(&mut self) {
        let mut v: Vec<Entry> = fs::read_dir(&self.dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| Entry { name: e.file_name().to_string_lossy().into_owned(), is_dir: e.path().is_dir() })
                    .filter(|e| !e.name.starts_with('.'))
                    .collect()
            })
            .unwrap_or_default();
        v.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        if self.dir.parent().is_some() {
            v.insert(0, Entry { name: "..".into(), is_dir: true });
        }
        self.entries = v;
        self.selected = None;
        self.scroll = 0;
    }

    pub fn open_selected(&mut self) {
        if let Some(i) = self.selected {
            let e = self.entries[i].clone();
            if e.is_dir {
                if e.name == ".." {
                    self.up();
                } else {
                    self.dir.push(&e.name);
                    self.reload();
                }
            } else {
                self.request = Some(Request::OpenFile(self.dir.join(&e.name)));
            }
        }
    }

    fn rows() -> usize {
        ((400 - BAR) / ROW) as usize
    }

    fn ensure_visible(&mut self) {
        if let Some(i) = self.selected {
            if i < self.scroll {
                self.scroll = i;
            } else if i >= self.scroll + Self::rows() {
                self.scroll = i + 1 - Self::rows();
            }
        }
    }

    pub fn up(&mut self) {
        if self.dir.pop() {
            self.reload();
        }
    }
}

impl App for Grove {
    fn title(&self) -> String {
        "Grove".into()
    }
    fn size(&self) -> (u32, u32) {
        (520, 400)
    }

    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        let bar = Rect::new(10, 5, c.w as i32 - 20, BAR - 10);
        ui::pill(c, bar, theme::panel());
        c.rrect_stroke(bar, bar.h / 2, theme::border());
        let path = self.dir.to_string_lossy().into_owned();
        let max = (bar.w - 28) / 12;
        let shown = if path.chars().count() as i32 > max {
            format!("...{}", path.chars().skip(path.chars().count() - (max as usize - 3)).collect::<String>())
        } else {
            path
        };
        c.text(bar.x + 14, bar.y + (bar.h - 14) / 2, &shown, 2, theme::text());
        let rows = ((c.h as i32 - BAR) / ROW) as usize;
        for (i, e) in self.entries.iter().skip(self.scroll).take(rows).enumerate() {
            let y = BAR + i as i32 * ROW;
            if self.selected == Some(i + self.scroll) {
                c.rrect(Rect::new(8, y + 1, c.w as i32 - 16, ROW - 2), 10, theme::select());
            }
            let icon = if e.is_dir { theme::accent() } else { theme::border().lerp(theme::text_dim(), 0.5) };
            c.rrect(Rect::new(18, y + 6, 20, 16), 5, icon);
            let name = if e.is_dir && e.name != ".." { format!("{}/", e.name) } else { e.name.clone() };
            c.text(50, y + 7, &name, 2, theme::text());
        }
        if self.entries.is_empty() {
            c.text(50, BAR + 10, "(empty)", 2, theme::text_dim());
        }
    }

    fn event(&mut self, e: &Event) {
        match *e {
            Event::Down(_, y) if y >= BAR => {
                let i = ((y - BAR) / ROW) as usize + self.scroll;
                if i < self.entries.len() {
                    if self.selected == Some(i) {
                        self.open_selected();
                    } else {
                        self.selected = Some(i);
                    }
                }
            }
            Event::Key(Key::Enter) => self.open_selected(),
            Event::Key(Key::Backspace) => self.up(),
            Event::Key(Key::Down) => {
                self.selected = Some(self.selected.map_or(0, |i| (i + 1).min(self.entries.len().saturating_sub(1))));
                self.ensure_visible();
            }
            Event::Key(Key::Up) => {
                self.selected = Some(self.selected.map_or(0, |i| i.saturating_sub(1)));
                self.ensure_visible();
            }
            Event::Scroll(_, _, dy) => {
                let max = self.entries.len().saturating_sub(Self::rows()) as i32;
                self.scroll = (self.scroll as i32 + dy).clamp(0, max) as usize;
            }
            _ => {}
        }
    }

    fn take_request(&mut self) -> Option<Request> {
        self.request.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sandbox(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("grove-{}-{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("Zeta/inner")).unwrap();
        fs::create_dir_all(d.join("alpha")).unwrap();
        fs::write(d.join("b.txt"), "x").unwrap();
        fs::write(d.join(".hidden"), "x").unwrap();
        d
    }
    #[test]
    fn sorts_dirs_first_hides_dotfiles() {
        let d = sandbox("sort");
        let g = Grove::new(d.clone());
        let names: Vec<_> = g.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["..", "alpha", "Zeta", "b.txt"]);
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn click_twice_enters_dir_and_back_goes_up() {
        let d = sandbox("nav");
        let mut g = Grove::new(d.clone());
        let y = BAR + ROW * 2 + 3; // "Zeta"
        g.event(&Event::Down(50, y));
        assert_eq!(g.selected, Some(2));
        g.event(&Event::Down(50, y));
        assert_eq!(g.dir, d.join("Zeta"));
        assert!(g.entries.iter().any(|e| e.name == "inner"));
        g.event(&Event::Key(Key::Backspace));
        assert_eq!(g.dir, d);
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn missing_dir_is_empty_not_a_panic() {
        let g = Grove::new(PathBuf::from("/definitely/not/here"));
        assert!(g.entries.iter().all(|e| e.name == ".."));
    }

    #[test]
    fn scrolls_keeps_selection_visible_and_requests_file_open() {
        let d = sandbox("scroll");
        for i in 0..40 {
            fs::write(d.join(format!("f{:02}.txt", i)), "x").unwrap();
        }
        let mut g = Grove::new(d.clone());
        let rows = Grove::rows();
        g.event(&Event::Scroll(0, 0, 5));
        assert_eq!(g.scroll, 5);
        g.event(&Event::Scroll(0, 0, 1000));
        assert_eq!(g.scroll, g.entries.len() - rows);
        g.event(&Event::Scroll(0, 0, -1000));
        assert_eq!(g.scroll, 0);
        for _ in 0..25 {
            g.event(&Event::Key(Key::Down));
        }
        let sel = g.selected.unwrap();
        assert!(g.scroll > 0 && sel >= g.scroll && sel < g.scroll + rows, "selection scrolled into view");
        // click maps through the scroll offset
        let y = BAR + 2 * ROW + 3;
        g.event(&Event::Down(50, y));
        assert_eq!(g.selected, Some(g.scroll + 2));
        let mut c = Canvas::new(520, 400);
        g.draw(&mut c);
        // opening a file asks the desktop to open it; folders just navigate
        let b = g.entries.iter().position(|e| e.name == "b.txt").unwrap();
        g.selected = Some(b);
        g.event(&Event::Key(Key::Enter));
        assert_eq!(g.take_request(), Some(Request::OpenFile(d.join("b.txt"))));
        assert_eq!(g.take_request(), None);
        assert_eq!(g.dir, d);
        let _ = fs::remove_dir_all(d);
    }
}
