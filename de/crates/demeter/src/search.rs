//! Search: a centred box that finds apps, open windows, files and commands, does quick
//! arithmetic, and shows the clipboard history. Self-contained like AppGrid: it gets a backdrop
//! and a list of base items, and answers events with an `Outcome`.
use crate::app_grid::tile_color;
use seed::{clipboard, theme, Canvas, Color, Event, Key, Rect, Shortcut};
use std::path::{Path, PathBuf};

pub const ROW_H: i32 = 46;
pub const MAX_ROWS: usize = 8;
const BOX_W: i32 = 640;
const INPUT_H: i32 = 56;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Snap {
    Left,
    Right,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Power {
    Shutdown,
    Restart,
    Logout,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    OpenBundle(usize),
    FocusWindow(u32),
    OpenFile(PathBuf),
    OpenApp(String),
    SetDark(bool),
    ToggleDnd,
    Lock,
    Screenshot,
    Workspace(usize),
    MoveToWorkspace(usize),
    Snap(Snap),
    TileAll,
    Notifications,
    QuickSettings,
    Paste(String),
    Copy(String),
    Power(Power),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub label: String,
    pub hint: String,
    pub cmd: Cmd,
}

impl Item {
    pub fn new(label: &str, hint: &str, cmd: Cmd) -> Item {
        Item { label: label.into(), hint: hint.into(), cmd }
    }
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    None,
    Close,
    Run(Cmd),
}

pub struct Search {
    w: i32,
    h: i32,
    backdrop: Canvas,
    home: PathBuf,
    base: Vec<Item>,
    pub query: String,
    pub sel: usize,
    results: Vec<Item>,
}

/// How well `q` matches `label` (higher is better); `None` if it does not match at all.
pub fn score(q: &str, label: &str) -> Option<i32> {
    let (q, l) = (q.to_lowercase(), label.to_lowercase());
    if q.is_empty() {
        return Some(0);
    }
    if l == q {
        return Some(1000);
    }
    if l.starts_with(&q) {
        return Some(800 - l.len() as i32);
    }
    if l.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(&q)) {
        return Some(600 - l.len() as i32);
    }
    if l.contains(&q) {
        return Some(400 - l.len() as i32);
    }
    let mut it = l.chars();
    if q.chars().all(|qc| it.any(|lc| lc == qc)) {
        return Some(100 - l.len() as i32);
    }
    None
}

/// Files under `home` whose name contains `q` (shallow, bounded, hidden folders skipped).
pub fn find_files(home: &Path, q: &str, limit: usize) -> Vec<PathBuf> {
    let q = q.to_lowercase();
    let mut out = vec![];
    let mut stack = vec![(home.to_path_buf(), 0)];
    let mut visited = 0;
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            visited += 1;
            if visited > 4000 || out.len() >= limit {
                return out;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let path = e.path();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                if depth < 4 {
                    stack.push((path, depth + 1));
                }
            } else if ft.is_file() && name.to_lowercase().contains(&q) {
                out.push(path);
            }
        }
    }
    out
}

/// Evaluate `1 + 2 * (3 - 1) / 4` style expressions. `None` unless it has a number and an operator.
pub fn calc(expr: &str) -> Option<f64> {
    if !expr.chars().any(|c| c.is_ascii_digit()) || !expr.chars().any(|c| "+-*/^%".contains(c)) {
        return None;
    }
    let toks: Vec<char> = expr.chars().filter(|c| !c.is_whitespace()).collect();
    let mut p = 0;
    fn num(t: &[char], p: &mut usize) -> Option<f64> {
        if *p < t.len() && t[*p] == '(' {
            *p += 1;
            let v = sum(t, p)?;
            if *p < t.len() && t[*p] == ')' {
                *p += 1;
                return Some(v);
            }
            return None;
        }
        if *p < t.len() && t[*p] == '-' {
            *p += 1;
            return num(t, p).map(|v| -v);
        }
        let s = *p;
        while *p < t.len() && (t[*p].is_ascii_digit() || t[*p] == '.') {
            *p += 1;
        }
        t[s..*p].iter().collect::<String>().parse().ok()
    }
    fn pow(t: &[char], p: &mut usize) -> Option<f64> {
        let mut v = num(t, p)?;
        while *p < t.len() && t[*p] == '^' {
            *p += 1;
            v = v.powf(num(t, p)?);
        }
        Some(v)
    }
    fn prod(t: &[char], p: &mut usize) -> Option<f64> {
        let mut v = pow(t, p)?;
        while *p < t.len() && "*/%".contains(t[*p]) {
            let op = t[*p];
            *p += 1;
            let r = pow(t, p)?;
            v = match op {
                '*' => v * r,
                '/' => v / r,
                _ => v % r,
            };
        }
        Some(v)
    }
    fn sum(t: &[char], p: &mut usize) -> Option<f64> {
        let mut v = prod(t, p)?;
        while *p < t.len() && (t[*p] == '+' || t[*p] == '-') {
            let op = t[*p];
            *p += 1;
            let r = prod(t, p)?;
            v = if op == '+' { v + r } else { v - r };
        }
        Some(v)
    }
    let v = sum(&toks, &mut p)?;
    (p == toks.len() && v.is_finite()).then_some(v)
}

pub fn format_number(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        let s = format!("{:.8}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

impl Search {
    pub fn new(w: i32, h: i32, backdrop: Canvas, home: PathBuf, base: Vec<Item>) -> Search {
        let mut s = Search { w, h, backdrop, home, base, query: String::new(), sel: 0, results: vec![] };
        s.refresh();
        s
    }

    pub fn with_query(mut self, q: &str) -> Search {
        self.query = q.into();
        self.refresh();
        self
    }

    pub fn results(&self) -> &[Item] {
        &self.results
    }

    fn refresh(&mut self) {
        let q = self.query.trim().to_string();
        let mut out: Vec<(i32, Item)> = vec![];
        let lower = q.to_lowercase();
        let clip_q = lower.strip_prefix("clip").or_else(|| lower.strip_prefix("paste")).map(|r| r.trim().to_string());
        if let Some(rest) = clip_q {
            for t in clipboard::history() {
                let one: String = t.split_whitespace().collect::<Vec<_>>().join(" ");
                if rest.is_empty() || one.to_lowercase().contains(&rest) {
                    out.push((900 - out.len() as i32, Item::new(&one.chars().take(60).collect::<String>(), "Paste", Cmd::Paste(t))));
                }
            }
        }
        if let Some(v) = calc(&q) {
            let s = format_number(v);
            out.push((2000, Item::new(&format!("= {}", s), "Copy result", Cmd::Copy(s))));
        }
        for it in &self.base {
            if let Some(s) = score(&q, &it.label) {
                out.push((s, it.clone()));
            }
        }
        if q.chars().count() >= 2 {
            for f in find_files(&self.home, &q, 6) {
                let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let dir = f.parent().and_then(|p| p.strip_prefix(&self.home).ok()).map(|p| format!("~/{}", p.display())).unwrap_or_default();
                out.push((50, Item::new(&name, &dir, Cmd::OpenFile(f))));
            }
        }
        out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.label.cmp(&b.1.label)));
        self.results = out.into_iter().map(|(_, i)| i).take(MAX_ROWS).collect();
        self.sel = self.sel.min(self.results.len().saturating_sub(1));
    }

    fn boxr(&self) -> Rect {
        let w = BOX_W.min(self.w - 40);
        let rows = self.results.len().max(1) as i32;
        Rect::new((self.w - w) / 2, (self.h as f32 * 0.14) as i32, w, INPUT_H + 8 + rows * ROW_H + 10)
    }

    fn row_rect(&self, i: usize) -> Rect {
        let b = self.boxr();
        Rect::new(b.x + 10, b.y + INPUT_H + 8 + i as i32 * ROW_H, b.w - 20, ROW_H)
    }

    pub fn event(&mut self, e: &Event) -> Outcome {
        match *e {
            Event::Key(Key::Escape) => return Outcome::Close,
            Event::Key(Key::Enter) => {
                return match self.results.get(self.sel) {
                    Some(i) => Outcome::Run(i.cmd.clone()),
                    None => Outcome::None,
                };
            }
            Event::Key(Key::Down) | Event::Key(Key::Tab) => {
                if !self.results.is_empty() {
                    self.sel = (self.sel + 1) % self.results.len();
                }
            }
            Event::Key(Key::Up) => {
                if !self.results.is_empty() {
                    self.sel = (self.sel + self.results.len() - 1) % self.results.len();
                }
            }
            Event::Key(Key::Backspace) => {
                self.query.pop();
                self.sel = 0;
                self.refresh();
            }
            Event::Char(c) if !c.is_control() => {
                if self.query.chars().count() < 80 {
                    self.query.push(c);
                    self.sel = 0;
                    self.refresh();
                }
            }
            Event::Shortcut(Shortcut::Paste) => {
                let t: String = clipboard::get().chars().filter(|c| !c.is_control()).take(80).collect();
                self.query.push_str(&t);
                self.sel = 0;
                self.refresh();
            }
            Event::Move(x, y) => {
                if let Some(i) = (0..self.results.len()).find(|&i| self.row_rect(i).contains(x, y)) {
                    self.sel = i;
                }
            }
            Event::Down(x, y) => {
                if let Some(i) = (0..self.results.len()).find(|&i| self.row_rect(i).contains(x, y)) {
                    return Outcome::Run(self.results[i].cmd.clone());
                }
                if !self.boxr().contains(x, y) {
                    return Outcome::Close;
                }
            }
            _ => {}
        }
        Outcome::None
    }

    pub fn draw(&self, c: &mut Canvas) {
        c.blit(&self.backdrop, 0, 0);
        c.fill_rect(Rect::new(0, 0, self.w, self.h), Color::rgba(0, 0, 0, if theme::dark() { 110 } else { 70 }));
        let b = self.boxr();
        c.shadow(b, 18);
        c.rrect(b, 18, theme::surface());
        c.rrect_stroke(b, 18, theme::border());
        let ty = b.y + (INPUT_H - 14) / 2;
        c.circle(b.x + 30, b.y + INPUT_H / 2 - 2, 8, theme::text_dim());
        c.circle(b.x + 30, b.y + INPUT_H / 2 - 2, 5, theme::surface());
        c.line(b.x + 36, b.y + INPUT_H / 2 + 4, b.x + 42, b.y + INPUT_H / 2 + 10, 3, theme::text_dim());
        if self.query.is_empty() {
            c.text(b.x + 56, ty, "Search apps, files and commands", 2, theme::text_dim());
        } else {
            let end = c.text(b.x + 56, ty, &self.query, 2, theme::text());
            c.fill_rect(Rect::new(end + 2, ty - 2, 2, 18), theme::accent());
        }
        c.fill_rect(Rect::new(b.x + 1, b.y + INPUT_H, b.w - 2, 1), theme::border());
        if self.results.is_empty() {
            c.text(b.x + 24, b.y + INPUT_H + 8 + (ROW_H - 14) / 2, "No matches", 2, theme::text_dim());
        }
        for (i, it) in self.results.iter().enumerate() {
            let r = self.row_rect(i);
            if i == self.sel {
                c.rrect(r, 12, theme::accent_soft());
            }
            let ic = Rect::new(r.x + 8, r.y + (ROW_H - 30) / 2, 30, 30);
            c.rrect(ic, 9, tile_color(&it.label));
            let letter: String = it.label.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "·".into());
            c.text_center(ic, &letter, 2, theme::WHITE);
            let hint_w = Canvas::text_width(&it.hint, 2);
            let room = ((r.w - 60 - hint_w - 24) / 12).max(4) as usize;
            let shown: String = it.label.chars().take(room).collect();
            c.text(r.x + 50, r.y + (ROW_H - 14) / 2, &shown, 2, theme::text());
            c.text(r.x + r.w - hint_w - 14, r.y + (ROW_H - 14) / 2, &it.hint, 2, theme::text_dim());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> Vec<Item> {
        vec![
            Item::new("Grove", "App", Cmd::OpenBundle(0)),
            Item::new("Sprout", "App", Cmd::OpenBundle(1)),
            Item::new("Settings", "App", Cmd::OpenBundle(7)),
            Item::new("Dark mode", "Command", Cmd::SetDark(true)),
            Item::new("Snap window left", "Command", Cmd::Snap(Snap::Left)),
        ]
    }

    fn search(home: &Path) -> Search {
        Search::new(800, 600, Canvas::new(800, 600), home.to_path_buf(), items())
    }

    fn type_str(s: &mut Search, t: &str) {
        for ch in t.chars() {
            s.event(&Event::Char(ch));
        }
    }

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("search-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn scoring_prefers_exact_then_prefix_then_word_then_substring() {
        let s = |l: &str| score("set", l);
        assert_eq!(score("settings", "Settings"), Some(1000));
        assert!(s("Settings").unwrap() > s("Quick settings").unwrap(), "prefix beats word start");
        assert!(s("Quick settings").unwrap() > s("Reset").unwrap(), "word start beats substring");
        assert!(s("Reset").unwrap() > score("sts", "Settings").unwrap(), "substring beats subsequence");
        assert_eq!(score("zzz", "Settings"), None);
        assert_eq!(score("", "anything"), Some(0));
    }

    #[test]
    fn typing_filters_and_enter_runs_the_best_match() {
        let d = tmp("filter");
        let mut s = search(&d);
        assert_eq!(s.results().len(), 5, "everything is listed when the query is empty");
        type_str(&mut s, "gro");
        assert_eq!(s.results()[0].label, "Grove");
        assert_eq!(s.event(&Event::Key(Key::Enter)), Outcome::Run(Cmd::OpenBundle(0)));
        s.event(&Event::Key(Key::Backspace));
        s.event(&Event::Key(Key::Backspace));
        s.event(&Event::Key(Key::Backspace));
        type_str(&mut s, "dark");
        assert_eq!(s.event(&Event::Key(Key::Enter)), Outcome::Run(Cmd::SetDark(true)));
        assert_eq!(s.event(&Event::Key(Key::Escape)), Outcome::Close);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn arrows_wrap_and_the_pointer_selects_and_runs_rows() {
        let d = tmp("arrows");
        let mut s = search(&d);
        s.event(&Event::Key(Key::Up));
        assert_eq!(s.sel, 4, "up from the first row wraps to the last");
        s.event(&Event::Key(Key::Down));
        assert_eq!(s.sel, 0);
        let r = s.row_rect(2);
        s.event(&Event::Move(r.x + 5, r.y + 5));
        assert_eq!(s.sel, 2);
        assert_eq!(s.event(&Event::Down(r.x + 5, r.y + 5)), Outcome::Run(Cmd::OpenBundle(7)));
        assert_eq!(s.event(&Event::Down(2, 2)), Outcome::Close, "clicking outside closes");
        let b = s.boxr();
        assert_eq!(s.event(&Event::Down(b.x + 5, b.y + 5)), Outcome::None, "clicking the box does not");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn files_are_found_in_the_home_folder_but_hidden_ones_are_not() {
        let d = tmp("files");
        std::fs::create_dir_all(d.join("Docs/sub")).unwrap();
        std::fs::create_dir_all(d.join(".cache")).unwrap();
        std::fs::write(d.join("Docs/sub/budget-2026.txt"), "x").unwrap();
        std::fs::write(d.join(".cache/budget-secret.txt"), "x").unwrap();
        let mut s = search(&d);
        type_str(&mut s, "budget");
        assert_eq!(s.results().len(), 1);
        assert_eq!(s.results()[0].label, "budget-2026.txt");
        assert_eq!(s.results()[0].hint, "~/Docs/sub");
        assert!(matches!(s.results()[0].cmd, Cmd::OpenFile(_)));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn arithmetic_shows_a_copyable_result_first() {
        assert_eq!(calc("1 + 2 * (3 - 1) / 4"), Some(2.0));
        assert_eq!(calc("2^10"), Some(1024.0));
        assert_eq!(calc("-3 * -2"), Some(6.0));
        assert_eq!(calc("10 % 4"), Some(2.0));
        for bad in ["", "42", "abc", "1 +", "(1+2", "1 / 0", "1 + * 2", "2 3"] {
            assert_eq!(calc(bad), None, "{:?}", bad);
        }
        assert_eq!(format_number(0.1 + 0.2), "0.3");
        assert_eq!(format_number(12.0), "12");
        let d = tmp("calc");
        let mut s = search(&d);
        type_str(&mut s, "6*7");
        assert_eq!(s.results()[0].label, "= 42");
        assert_eq!(s.event(&Event::Key(Key::Enter)), Outcome::Run(Cmd::Copy("42".into())));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn clipboard_history_is_searchable_with_a_clip_prefix() {
        let _g = clipboard::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        clipboard::clear_history();
        clipboard::set("first thing");
        clipboard::set("second\nthing with lines");
        let d = tmp("clip");
        let mut s = search(&d);
        type_str(&mut s, "clip");
        assert_eq!(s.results()[0].hint, "Paste");
        assert_eq!(s.results()[0].label, "second thing with lines", "newest first, whitespace collapsed");
        type_str(&mut s, " first");
        assert_eq!(s.results()[0].cmd, Cmd::Paste("first thing".into()));
        clipboard::clear_history();
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn draws_in_both_themes_and_handles_no_matches() {
        let d = tmp("draw");
        for dark in [false, true] {
            let _g = seed::settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
            seed::settings::set_dark(dark);
            let mut s = search(&d);
            type_str(&mut s, "qqqqqq");
            assert!(s.results().is_empty());
            let mut c = Canvas::new(800, 600);
            s.draw(&mut c);
            assert_eq!(s.event(&Event::Key(Key::Enter)), Outcome::None);
            let mut s2 = search(&d);
            s2.draw(&mut c);
            seed::settings::reset_for_tests();
        }
        let _ = std::fs::remove_dir_all(d);
    }
}
