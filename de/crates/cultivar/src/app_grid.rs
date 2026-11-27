//! AppGrid: a full-screen, searchable, paged grid of every app. Self-contained so it can be
//! tested without a Shell: it gets a blurred backdrop and a list of entries, and answers events
//! with an `Outcome`.
use seed::{clipboard, Canvas, Color, Event, Key, Rect, Shortcut};

pub const ICON: i32 = 96;
const MARGIN: i32 = 60;
const TOP: i32 = 150;

pub struct Entry {
    pub index: usize, // the shell's bundle index
    pub name: String,
    pub icon: Canvas, // ICON x ICON
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    None,
    Close,
    Launch(usize), // bundle index
}

pub struct AppGrid {
    w: i32,
    h: i32,
    backdrop: Canvas,
    entries: Vec<Entry>,
    pub query: String,
    pub page: usize,
    hover: Option<usize>, // index into the filtered list
}

pub fn tile_color(name: &str) -> Color {
    let h = name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let palette = [
        Color::rgb(67, 160, 71),
        Color::rgb(0, 150, 136),
        Color::rgb(2, 136, 209),
        Color::rgb(124, 179, 66),
        Color::rgb(0, 121, 107),
        Color::rgb(56, 142, 60),
    ];
    palette[(h % palette.len() as u32) as usize]
}

/// A coloured tile with two letters, for apps that have no icon.
pub fn fallback_icon(name: &str) -> Canvas {
    let mut c = Canvas::new(ICON as u32, ICON as u32);
    c.rrect(Rect::new(0, 0, ICON, ICON), 22, tile_color(name));
    let mut ch = name.chars();
    let abbr: String = ch.next().into_iter().flat_map(|f| f.to_uppercase()).chain(ch.next().into_iter().flat_map(|f| f.to_lowercase())).collect();
    c.text_center(Rect::new(0, 0, ICON, ICON), &abbr, 5, Color::rgb(255, 255, 255));
    c
}

struct Grid {
    cols: i32,
    rows: i32,
    cw: i32,
    ch: i32,
}

impl AppGrid {
    pub fn new(w: i32, h: i32, backdrop: Canvas, entries: Vec<Entry>) -> Self {
        AppGrid { w, h, backdrop, entries, query: String::new(), page: 0, hover: None }
    }

    fn grid(&self) -> Grid {
        let cols = ((self.w - 2 * MARGIN) / (ICON + 48)).clamp(2, 7);
        let rows = ((self.h - TOP - 100) / (ICON + 56)).clamp(1, 4);
        Grid { cols, rows, cw: (self.w - 2 * MARGIN) / cols, ch: ((self.h - TOP - 90) / rows).max(ICON + 40) }
    }

    pub fn per_page(&self) -> usize {
        let g = self.grid();
        (g.cols * g.rows) as usize
    }

    pub fn filtered(&self) -> Vec<&Entry> {
        let q = self.query.to_lowercase();
        self.entries.iter().filter(|e| e.name.to_lowercase().contains(&q)).collect()
    }

    pub fn page_count(&self) -> usize {
        let n = self.filtered().len();
        n.div_ceil(self.per_page()).max(1)
    }

    fn icon_rect(&self, slot: usize) -> Rect {
        let g = self.grid();
        let (col, row) = (slot as i32 % g.cols, slot as i32 / g.cols);
        Rect::new(MARGIN + col * g.cw + (g.cw - ICON) / 2, TOP + row * g.ch + 8, ICON, ICON)
    }

    fn dot_rect(&self, page: usize) -> Rect {
        let n = self.page_count() as i32;
        let x = self.w / 2 - (n * 24) / 2 + page as i32 * 24;
        Rect::new(x, self.h - 62, 24, 24)
    }

    /// Index into the filtered list of the icon under (x, y) on the current page.
    fn hit(&self, x: i32, y: i32) -> Option<usize> {
        let per = self.per_page();
        let count = self.filtered().len();
        (0..per).find_map(|slot| {
            let i = self.page * per + slot;
            let r = self.icon_rect(slot);
            (i < count && Rect::new(r.x - 12, r.y - 8, r.w + 24, r.h + 40).contains(x, y)).then_some(i)
        })
    }

    fn set_query(&mut self, q: String) {
        self.query = q;
        self.page = 0;
        self.hover = None;
    }

    fn go_page(&mut self, delta: i32) {
        self.page = (self.page as i32 + delta).clamp(0, self.page_count() as i32 - 1) as usize;
        self.hover = None;
    }

    pub fn event(&mut self, e: &Event) -> Outcome {
        match *e {
            Event::Key(Key::Escape) => Outcome::Close,
            Event::Key(Key::Enter) => {
                let f = self.filtered();
                let pick = self.hover.and_then(|i| f.get(i)).or_else(|| f.first());
                pick.map_or(Outcome::None, |e| Outcome::Launch(e.index))
            }
            Event::Key(Key::Left) => {
                self.go_page(-1);
                Outcome::None
            }
            Event::Key(Key::Right) => {
                self.go_page(1);
                Outcome::None
            }
            Event::Key(Key::Backspace) => {
                let mut q = self.query.clone();
                q.pop();
                self.set_query(q);
                Outcome::None
            }
            Event::Char(c) if !c.is_control() => {
                let q = format!("{}{}", self.query, c);
                self.set_query(q);
                Outcome::None
            }
            Event::Shortcut(Shortcut::Paste) => {
                let clip = clipboard::get();
                let q = format!("{}{}", self.query, clip.lines().next().unwrap_or("").chars().filter(|c| !c.is_control()).collect::<String>());
                self.set_query(q);
                Outcome::None
            }
            Event::Scroll(_, _, dy) if dy != 0 => {
                self.go_page(dy.signum());
                Outcome::None
            }
            Event::Move(x, y) => {
                self.hover = self.hit(x, y);
                Outcome::None
            }
            Event::Down(x, y) => {
                if let Some(i) = self.hit(x, y) {
                    return self.filtered().get(i).map_or(Outcome::None, |e| Outcome::Launch(e.index));
                }
                for p in 0..self.page_count() {
                    if self.page_count() > 1 && self.dot_rect(p).contains(x, y) {
                        self.page = p;
                        return Outcome::None;
                    }
                }
                if Rect::new(self.w / 2 - 190, 36, 380, 56).contains(x, y) {
                    return Outcome::None; // clicking the search box keeps it open
                }
                Outcome::Close
            }
            _ => Outcome::None,
        }
    }

    pub fn draw(&self, c: &mut Canvas) {
        c.blit(&self.backdrop, 0, 0);
        c.fill_rect(Rect::new(0, 0, c.w as i32, c.h as i32), Color::rgba(0, 0, 0, 85));
        let white = Color::rgb(255, 255, 255);
        let dim = Color::rgba(255, 255, 255, 150);

        let pill = Rect::new(self.w / 2 - 180, 44, 360, 40);
        c.rrect(pill, 20, Color::rgba(255, 255, 255, 55));
        c.circle(pill.x + 24, pill.y + 19, 7, dim);
        c.circle(pill.x + 24, pill.y + 19, 4, Color::rgba(0, 0, 0, 110));
        c.line(pill.x + 29, pill.y + 24, pill.x + 34, pill.y + 29, 3, dim);
        if self.query.is_empty() {
            c.text(pill.x + 48, pill.y + 13, "Search", 2, dim);
        } else {
            let end = c.text(pill.x + 48, pill.y + 13, &self.query, 2, white);
            c.fill_rect(Rect::new(end, pill.y + 11, 2, 18), white);
        }

        let per = self.per_page();
        let f = self.filtered();
        let g = self.grid();
        for (slot, e) in f.iter().skip(self.page * per).take(per).enumerate() {
            let r = self.icon_rect(slot);
            if self.hover == Some(self.page * per + slot) {
                c.rrect(Rect::new(r.x - 14, r.y - 10, r.w + 28, r.h + 48), 22, Color::rgba(255, 255, 255, 40));
            }
            c.blit(&e.icon, r.x, r.y);
            let max = ((g.cw - 8) / 12).max(4) as usize;
            let label: String = if e.name.chars().count() > max { e.name.chars().take(max - 2).chain("..".chars()).collect() } else { e.name.clone() };
            let w = Canvas::text_width(&label, 2) - 2;
            c.text(r.x + r.w / 2 - w / 2, r.y + r.h + 14, &label, 2, white);
        }
        if f.is_empty() {
            let msg = "No apps match";
            c.text(self.w / 2 - (Canvas::text_width(msg, 3) - 3) / 2, self.h / 2 - 10, msg, 3, dim);
        }
        if self.page_count() > 1 {
            for p in 0..self.page_count() {
                let r = self.dot_rect(p);
                c.circle(r.x + 12, r.y + 12, 5, if p == self.page { white } else { Color::rgba(255, 255, 255, 90) });
            }
        }
        c.text(20, self.h - 34, "Esc to close", 2, Color::rgba(255, 255, 255, 110));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(names: &[&str]) -> Vec<Entry> {
        names.iter().enumerate().map(|(i, n)| Entry { index: i * 10, name: n.to_string(), icon: fallback_icon(n) }).collect()
    }
    fn pad(names: &[&str]) -> AppGrid {
        AppGrid::new(1280, 800, Canvas::new(1280, 800), entries(names))
    }
    fn centre(l: &AppGrid, slot: usize) -> (i32, i32) {
        let r = l.icon_rect(slot);
        (r.x + r.w / 2, r.y + r.h / 2)
    }

    #[test]
    fn layout_scales_with_the_screen() {
        assert_eq!(pad(&[]).per_page(), 7 * 3);
        let tiny = AppGrid::new(320, 240, Canvas::new(320, 240), vec![]);
        assert_eq!(tiny.per_page(), 2); // 2 columns x 1 row, never zero
        let mut c = Canvas::new(320, 240);
        tiny.draw(&mut c); // must not panic
    }

    #[test]
    fn filter_is_case_insensitive_substring_and_resets_page() {
        let mut l = pad(&["Calc", "Clock", "Grove", "Petal"]);
        assert_eq!(l.filtered().len(), 4);
        l.event(&Event::Char('C'));
        assert_eq!(l.filtered().iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Calc", "Clock", "Grove"].iter().filter(|n| n.to_lowercase().contains('c')).copied().collect::<Vec<_>>());
        l.event(&Event::Char('l'));
        l.event(&Event::Char('O'));
        assert_eq!(l.filtered().len(), 1);
        assert_eq!(l.event(&Event::Key(Key::Enter)), Outcome::Launch(10)); // Clock is entry 1 -> index 10
        l.event(&Event::Key(Key::Backspace));
        l.event(&Event::Key(Key::Backspace));
        l.event(&Event::Key(Key::Backspace));
        assert_eq!(l.filtered().len(), 4);
        l.event(&Event::Char('z'));
        assert!(l.filtered().is_empty());
        assert_eq!(l.event(&Event::Key(Key::Enter)), Outcome::None);
        let mut c = Canvas::new(1280, 800);
        l.draw(&mut c); // "No apps match" path
    }

    #[test]
    fn paging_with_keys_scroll_and_dots() {
        let names: Vec<String> = (0..50).map(|i| format!("App{:02}", i)).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut l = pad(&refs);
        assert_eq!(l.page_count(), 3); // 21 per page
        l.event(&Event::Key(Key::Right));
        assert_eq!(l.page, 1);
        l.event(&Event::Scroll(0, 0, 5));
        l.event(&Event::Scroll(0, 0, 5));
        assert_eq!(l.page, 2, "clamped at the last page");
        l.event(&Event::Key(Key::Left));
        assert_eq!(l.page, 1);
        l.event(&Event::Scroll(0, 0, -1));
        assert_eq!(l.page, 0);
        l.event(&Event::Key(Key::Left));
        assert_eq!(l.page, 0);
        let d = l.dot_rect(2);
        assert_eq!(l.event(&Event::Down(d.x + 12, d.y + 12)), Outcome::None);
        assert_eq!(l.page, 2);
        // slot 0 of page 2 is the 43rd app
        let (x, y) = centre(&l, 0);
        assert_eq!(l.event(&Event::Down(x, y)), Outcome::Launch(42 * 10));
        l.draw(&mut Canvas::new(1280, 800));
    }

    #[test]
    fn clicks_launch_hover_selects_and_outside_closes() {
        let mut l = pad(&["A", "B", "C"]);
        let (x, y) = centre(&l, 1);
        l.event(&Event::Move(x, y));
        assert_eq!(l.hover, Some(1));
        assert_eq!(l.event(&Event::Key(Key::Enter)), Outcome::Launch(10), "Enter launches the hovered icon");
        assert_eq!(l.event(&Event::Down(x, y)), Outcome::Launch(10));
        assert_eq!(l.event(&Event::Down(5, 400)), Outcome::Close);
        assert_eq!(l.event(&Event::Down(640, 60)), Outcome::None, "clicking the search box keeps it open");
        // an empty slot on the page is not an icon
        let (ex, ey) = centre(&l, 5);
        assert_eq!(l.event(&Event::Down(ex, ey)), Outcome::Close);
        assert_eq!(l.event(&Event::Key(Key::Escape)), Outcome::Close);
    }

    #[test]
    fn paste_goes_into_the_search_box() {
        let _g = clipboard::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        clipboard::set("pet\nignored");
        let mut l = pad(&["Petal", "Grove"]);
        l.event(&Event::Shortcut(Shortcut::Paste));
        assert_eq!(l.query, "pet");
        assert_eq!(l.filtered().len(), 1);
    }

    #[test]
    fn long_names_are_truncated_and_fallback_icons_are_square() {
        let l = pad(&["A very long application name indeed"]);
        let mut c = Canvas::new(1280, 800);
        l.draw(&mut c);
        let i = fallback_icon("Zed");
        assert_eq!((i.w, i.h), (96, 96));
        assert_eq!(i.get(0, 0).unwrap().a, 0);
        assert_eq!(i.get(48, 48).unwrap().a, 255);
    }
}
