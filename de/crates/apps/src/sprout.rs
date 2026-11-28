//! Sprout: a small text editor with selection, copy/paste, scrolling, and save/open.
use crate::syntax::{self, Lang, Style};
use seed::{clipboard, theme, ui, App, Canvas, Color, Event, Key, Rect, Shortcut};
use std::fs;
use std::path::{Path, PathBuf};

const W: u32 = 480;
const H: u32 = 340;
const BAR: i32 = 30;
const FOOT: i32 = 30;
const LINE_H: i32 = 20;
const ADV: i32 = 12;
const PAD: i32 = 12;
const MAX_OPEN_BYTES: u64 = 1_000_000;

type Pos = (usize, usize); // (row, col); tuples order by row then column

enum Mode {
    Edit,
    SaveAs(String),
}

pub struct Sprout {
    lines: Vec<Vec<char>>,
    row: usize,
    col: usize,
    anchor: Option<Pos>,
    scroll: usize,
    path: Option<PathBuf>,
    home: PathBuf,
    dirty: bool,
    mode: Mode,
    status: Option<String>,
    dragging: bool,
    lang: Lang,
    /// Markdown: show formatting (bold, headings, ...) on every line but the one being edited.
    pub render_md: bool,
}

/// Draw one line one character at a time, so styling never moves a character off its column.
fn draw_line(c: &mut Canvas, y: i32, line: &[char], styles: &[Style], rendered: bool) {
    for (j, ch) in line.iter().enumerate() {
        if *ch == ' ' && !matches!(styles[j], Style::Code) {
            continue;
        }
        let x = PAD + j as i32 * ADV;
        let st = styles[j];
        let mut col = syntax::color(st);
        let shown = *ch;
        let (mut bold, mut under) = (false, false);
        if rendered {
            match st {
                Style::Heading | Style::Bold => bold = true,
                Style::Italic | Style::Link => under = true,
                Style::Bullet if matches!(*ch, '-' | '*' | '+') => {
                    c.circle(x + ADV / 2, y + 7, 3, col);
                    continue;
                }
                Style::Marker => col = theme::text_dim().with_alpha_scaled(0.35),
                _ => {}
            }
        } else if st == Style::Marker {
            col = theme::text_dim();
        }
        if st == Style::Code {
            c.fill_rect(Rect::new(x, y - 2, ADV, LINE_H), theme::panel());
        }
        if shown == ' ' {
            continue;
        }
        let s = shown.to_string();
        c.text(x, y, &s, 2, col);
        if bold {
            c.text(x + 1, y, &s, 2, col);
        }
        if under {
            c.fill_rect(Rect::new(x, y + 15, ADV, 1), col);
        }
    }
}

impl Sprout {
    fn chip_label(&self) -> String {
        if self.lang == Lang::Markdown {
            format!("Markdown: {}", if self.render_md { "styled" } else { "source" })
        } else {
            syntax::name(self.lang).to_string()
        }
    }

    pub fn new(home: PathBuf) -> Self {
        Sprout { lines: vec![vec![]], row: 0, col: 0, anchor: None, scroll: 0, path: None, home, dirty: false, mode: Mode::Edit, status: None, dragging: false, lang: Lang::Plain, render_md: true }
    }

    /// Open a text file (up to 1 MB). Problems are shown in the status line, not hidden.
    pub fn open(path: &Path, home: PathBuf) -> Self {
        let mut s = Sprout::new(home);
        match fs::metadata(path) {
            Ok(m) if m.len() > MAX_OPEN_BYTES => s.status = Some("File too large to open (limit 1 MB)".into()),
            _ => match fs::read(path) {
                Ok(bytes) => {
                    let text = String::from_utf8_lossy(&bytes);
                    s.lines = text.lines().map(|l| l.chars().collect()).collect();
                    if s.lines.is_empty() {
                        s.lines.push(vec![]);
                    }
                    s.path = Some(path.to_path_buf());
                    s.lang = syntax::detect(Some(path));
                }
                Err(e) => s.status = Some(format!("Cannot open: {}", e)),
            },
        }
        s
    }

    pub fn text(&self) -> String {
        self.lines.iter().map(|l| l.iter().collect::<String>()).collect::<Vec<_>>().join("\n")
    }

    pub fn cursor(&self) -> (usize, usize) {
        (self.row, self.col)
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn rows() -> usize {
        ((H as i32 - BAR - PAD - FOOT) / LINE_H) as usize
    }

    fn max_scroll(&self) -> usize {
        self.lines.len().saturating_sub(Self::rows())
    }

    fn ensure_visible(&mut self) {
        if self.row < self.scroll {
            self.scroll = self.row;
        } else if self.row >= self.scroll + Self::rows() {
            self.scroll = self.row + 1 - Self::rows();
        }
    }

    // ---- selection ---------------------------------------------------------------------
    fn sel(&self) -> Option<(Pos, Pos)> {
        let a = self.anchor?;
        let c = (self.row, self.col);
        if a == c { None } else if a < c { Some((a, c)) } else { Some((c, a)) }
    }

    pub fn selected_text(&self) -> String {
        let Some((s, e)) = self.sel() else { return String::new() };
        let mut out = String::new();
        for r in s.0..=e.0 {
            let line = &self.lines[r];
            let (from, to) = (if r == s.0 { s.1 } else { 0 }, if r == e.0 { e.1 } else { line.len() });
            out.extend(&line[from.min(line.len())..to.min(line.len())]);
            if r < e.0 {
                out.push('\n');
            }
        }
        out
    }

    fn delete_selection(&mut self) -> bool {
        let Some((s, e)) = self.sel() else {
            self.anchor = None;
            return false;
        };
        if s.0 == e.0 {
            self.lines[s.0].drain(s.1..e.1);
        } else {
            let tail: Vec<char> = self.lines[e.0][e.1..].to_vec();
            self.lines[s.0].truncate(s.1);
            self.lines[s.0].extend(tail);
            self.lines.drain(s.0 + 1..=e.0);
        }
        self.row = s.0;
        self.col = s.1;
        self.anchor = None;
        self.dirty = true;
        true
    }

    // ---- editing -----------------------------------------------------------------------
    pub fn insert(&mut self, ch: char) {
        self.delete_selection();
        if ch == '\n' {
            let tail = self.lines[self.row].split_off(self.col);
            self.row += 1;
            self.col = 0;
            self.lines.insert(self.row, tail);
        } else if !ch.is_control() {
            self.lines[self.row].insert(self.col, ch);
            self.col += 1;
        } else {
            return;
        }
        self.dirty = true;
        self.status = None;
        self.ensure_visible();
    }

    pub fn backspace(&mut self) {
        if self.delete_selection() {
            self.ensure_visible();
            return;
        }
        if self.col > 0 {
            self.col -= 1;
            self.lines[self.row].remove(self.col);
            self.dirty = true;
        } else if self.row > 0 {
            let cur = self.lines.remove(self.row);
            self.row -= 1;
            self.col = self.lines[self.row].len();
            self.lines[self.row].extend(cur);
            self.dirty = true;
        }
        self.ensure_visible();
    }

    fn paste(&mut self) {
        for ch in clipboard::get().chars() {
            match ch {
                '\r' => {}
                '\t' => (0..4).for_each(|_| self.insert(' ')),
                c => self.insert(c),
            }
        }
    }

    fn clamp_col(&mut self) {
        self.col = self.col.min(self.lines[self.row].len());
    }

    pub fn key(&mut self, k: Key) {
        match k {
            Key::Enter => self.insert('\n'),
            Key::Backspace => self.backspace(),
            Key::Tab => (0..4).for_each(|_| self.insert(' ')),
            Key::Escape => self.anchor = None,
            Key::Left => {
                self.anchor = None;
                if self.col > 0 {
                    self.col -= 1;
                } else if self.row > 0 {
                    self.row -= 1;
                    self.col = self.lines[self.row].len();
                }
            }
            Key::Right => {
                self.anchor = None;
                if self.col < self.lines[self.row].len() {
                    self.col += 1;
                } else if self.row + 1 < self.lines.len() {
                    self.row += 1;
                    self.col = 0;
                }
            }
            Key::Up => {
                self.anchor = None;
                self.row = self.row.saturating_sub(1);
                self.clamp_col();
            }
            Key::Down => {
                self.anchor = None;
                if self.row + 1 < self.lines.len() {
                    self.row += 1;
                }
                self.clamp_col();
            }
        }
        self.ensure_visible();
    }

    // ---- files -------------------------------------------------------------------------
    fn write_to(&mut self, path: PathBuf) {
        let mut body = self.text();
        if !body.is_empty() {
            body.push('\n');
        }
        match fs::write(&path, body) {
            Ok(()) => {
                self.status = Some(format!("Saved {}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                self.lang = syntax::detect(Some(&path));
                self.path = Some(path);
                self.dirty = false;
                self.mode = Mode::Edit;
            }
            Err(e) => self.status = Some(format!("Save failed: {}", e)),
        }
    }

    fn save(&mut self) {
        match self.path.clone() {
            Some(p) => self.write_to(p),
            None => self.mode = Mode::SaveAs("untitled.txt".into()),
        }
    }

    fn shortcut(&mut self, s: Shortcut) {
        match s {
            Shortcut::Copy => {
                if self.sel().is_some() {
                    clipboard::set(&self.selected_text());
                }
            }
            Shortcut::Cut => {
                if self.sel().is_some() {
                    clipboard::set(&self.selected_text());
                    self.delete_selection();
                    self.ensure_visible();
                }
            }
            Shortcut::Paste => self.paste(),
            Shortcut::SelectAll => {
                self.anchor = Some((0, 0));
                self.row = self.lines.len() - 1;
                self.col = self.lines[self.row].len();
            }
            Shortcut::Save => self.save(),
            _ => {}
        }
    }

    fn save_as_event(&mut self, e: &Event) {
        let Mode::SaveAs(name) = &mut self.mode else { return };
        match *e {
            Event::Char(c) if !c.is_control() => name.push(c),
            Event::Key(Key::Backspace) => {
                name.pop();
            }
            Event::Key(Key::Escape) => self.mode = Mode::Edit,
            Event::Shortcut(Shortcut::Paste) => {
                let clip = clipboard::get();
                name.extend(clip.lines().next().unwrap_or("").chars().filter(|c| !c.is_control()));
            }
            Event::Key(Key::Enter) => {
                let name = name.trim().to_string();
                if name.is_empty() {
                    self.mode = Mode::Edit;
                } else {
                    let p = if name.starts_with('/') { PathBuf::from(&name) } else { self.home.join(&name) };
                    self.write_to(p);
                }
            }
            _ => {}
        }
    }

    // ---- geometry ----------------------------------------------------------------------
    fn pos_at(&self, x: i32, y: i32) -> Pos {
        let r = (((y - BAR - PAD).max(0) / LINE_H) as usize + self.scroll).min(self.lines.len() - 1);
        let c = (((x - PAD).max(0) + ADV / 2) / ADV) as usize;
        (r, c.min(self.lines[r].len()))
    }

    fn display_name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Untitled".into())
    }
}

impl App for Sprout {
    fn title(&self) -> String {
        format!("Sprout - {}{}", self.display_name(), if self.dirty { " *" } else { "" })
    }
    fn size(&self) -> (u32, u32) {
        (W, H)
    }

    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        let head = Rect::new(8, 4, c.w as i32 - 16, BAR - 8);
        ui::pill(c, head, theme::panel());
        c.rrect_stroke(head, head.h / 2, theme::border());
        let words = self.text().split_whitespace().count();
        c.text(head.x + 14, (BAR - 14) / 2, &format!("{} lines   {} words", self.lines.len(), words), 2, theme::text_dim());
        if self.lang != Lang::Plain {
            let label = self.chip_label();
            let cw = Canvas::text_width(&label, 2) + 20;
            ui::pill(c, Rect::new(head.x + head.w - cw - 3, head.y + 3, cw, head.h - 6), theme::accent_soft());
            c.text(head.x + head.w - cw + 7, (BAR - 14) / 2, &label, 2, theme::accent_dark());
        }
        ui::card(c, Rect::new(8, BAR + 2, c.w as i32 - 16, c.h as i32 - BAR - FOOT - 2));

        let rows = Self::rows();
        let y_of = |r: usize| BAR + PAD + (r - self.scroll) as i32 * LINE_H;
        if let Some((s, e)) = self.sel() {
            for r in s.0.max(self.scroll)..=e.0.min(self.scroll + rows - 1) {
                let len = self.lines[r].len();
                let (from, to) = (if r == s.0 { s.1 } else { 0 }, if r == e.0 { e.1 } else { len + 1 });
                c.fill_rect(Rect::new(PAD + from as i32 * ADV, y_of(r) - 2, ((to - from) as i32 * ADV).max(ADV / 2), LINE_H), theme::select());
            }
        }
        let mut state = false;
        for l in &self.lines[..self.scroll.min(self.lines.len())] {
            state = syntax::next_state(self.lang, l, state);
        }
        for (i, l) in self.lines.iter().enumerate().skip(self.scroll).take(rows) {
            let styles = syntax::styles(self.lang, l, state);
            let rendered = self.lang == Lang::Markdown && self.render_md && i != self.row;
            draw_line(c, y_of(i), l, &styles, rendered);
            state = syntax::next_state(self.lang, l, state);
        }
        if self.row >= self.scroll && self.row < self.scroll + rows && matches!(self.mode, Mode::Edit) {
            c.fill_rect(Rect::new(PAD + self.col as i32 * ADV, y_of(self.row) - 2, 2, 18), theme::accent_dark());
        }
        if self.lines.len() > rows {
            let track = c.h as i32 - BAR - FOOT - 8;
            let thumb = (track * rows as i32 / self.lines.len() as i32).max(16);
            let top = BAR + 4 + (track - thumb) * self.scroll as i32 / self.max_scroll().max(1) as i32;
            c.rrect(Rect::new(c.w as i32 - 7, top, 4, thumb), 2, Color::rgba(0, 0, 0, 70));
        }

        let fy = c.h as i32 - FOOT;
        let foot = Rect::new(8, fy + 2, c.w as i32 - 16, FOOT - 6);
        ui::pill(c, foot, theme::panel());
        c.rrect_stroke(foot, foot.h / 2, theme::border());
        let max_chars = ((c.w as i32 - PAD * 2) / ADV) as usize;
        let tail = |s: String| -> String {
            let n = s.chars().count();
            s.chars().skip(n.saturating_sub(max_chars)).collect()
        };
        match &self.mode {
            Mode::SaveAs(name) => {
                let end = c.text(PAD, fy + 8, &tail(format!("Save as: {}", name)), 2, theme::text());
                c.fill_rect(Rect::new(end, fy + 7, 2, 16), theme::accent_dark());
            }
            Mode::Edit => {
                let msg = self.status.clone().unwrap_or_else(|| match &self.path {
                    Some(p) => p.display().to_string(),
                    None => "Untitled - save with Ctrl/Cmd+S".into(),
                });
                c.text(PAD, fy + 8, &tail(msg), 2, theme::text_dim());
            }
        }
    }

    fn event(&mut self, e: &Event) {
        if matches!(self.mode, Mode::SaveAs(_)) {
            self.save_as_event(e);
            return;
        }
        match *e {
            Event::Char(ch) => self.insert(ch),
            Event::Key(k) => self.key(k),
            Event::Shortcut(s) => self.shortcut(s),
            Event::Scroll(_, _, dy) => self.scroll = (self.scroll as i32 + dy).clamp(0, self.max_scroll() as i32) as usize,
            Event::Down(x, y) if y < BAR => {
                if self.lang == Lang::Markdown && x > W as i32 - Canvas::text_width(&self.chip_label(), 2) - 24 {
                    self.render_md = !self.render_md;
                }
            }
            Event::Down(x, y) if y >= BAR && y < H as i32 - FOOT => {
                let p = self.pos_at(x, y);
                (self.row, self.col) = p;
                self.anchor = Some(p);
                self.dragging = true;
            }
            Event::Move(x, y) if self.dragging => {
                let p = self.pos_at(x, y.clamp(BAR, H as i32 - FOOT - 1));
                (self.row, self.col) = p;
                self.ensure_visible();
            }
            Event::Up(..) => {
                self.dragging = false;
                if self.anchor == Some((self.row, self.col)) {
                    self.anchor = None;
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sp() -> Sprout {
        Sprout::new(std::env::temp_dir())
    }
    fn typed(s: &str) -> Sprout {
        let mut sp = sp();
        s.chars().for_each(|c| sp.event(&if c == '\n' { Event::Key(Key::Enter) } else { Event::Char(c) }));
        sp
    }
    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sprout-{}-{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn types_splits_and_joins_lines() {
        let mut s = typed("ab\ncd");
        assert_eq!(s.text(), "ab\ncd");
        assert_eq!(s.cursor(), (1, 2));
        s.key(Key::Left);
        s.key(Key::Left);
        s.backspace();
        assert_eq!(s.text(), "abcd");
        let mut empty = sp();
        empty.backspace(); // no-op
        assert_eq!(empty.text(), "");
    }

    #[test]
    fn arrows_clamp_and_mid_line_insert() {
        let mut s = typed("hello\nhi");
        s.key(Key::Up);
        assert_eq!(s.cursor(), (0, 2));
        s.insert('X');
        assert_eq!(s.text(), "heXllo\nhi");
    }

    #[test]
    fn selection_copy_cut_paste_single_and_multi_line() {
        let _g = clipboard::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = typed("hello world\nsecond line");
        s.event(&Event::Shortcut(Shortcut::SelectAll));
        assert_eq!(s.selected_text(), "hello world\nsecond line");
        s.event(&Event::Shortcut(Shortcut::Copy));
        assert_eq!(clipboard::get(), "hello world\nsecond line");
        // select "world\nsec" with the mouse: from (0,6) to (1,3)
        s.event(&Event::Down(PAD + 6 * ADV, BAR + PAD + 2));
        s.event(&Event::Move(PAD + 3 * ADV, BAR + PAD + LINE_H + 2));
        s.event(&Event::Up(0, 0));
        assert_eq!(s.selected_text(), "world\nsec");
        s.event(&Event::Shortcut(Shortcut::Cut));
        assert_eq!(s.text(), "hello ond line");
        assert_eq!(clipboard::get(), "world\nsec");
        s.event(&Event::Shortcut(Shortcut::Paste));
        assert_eq!(s.text(), "hello world\nsecond line");
        assert_eq!(s.lines.len(), 2);
    }

    #[test]
    fn typing_or_backspace_replaces_selection_and_arrows_clear_it() {
        let mut s = typed("abcdef");
        s.event(&Event::Shortcut(Shortcut::SelectAll));
        s.event(&Event::Char('X'));
        assert_eq!(s.text(), "X");
        let mut s = typed("abcdef");
        s.event(&Event::Shortcut(Shortcut::SelectAll));
        s.event(&Event::Key(Key::Backspace));
        assert_eq!(s.text(), "");
        let mut s = typed("abc");
        s.event(&Event::Shortcut(Shortcut::SelectAll));
        s.event(&Event::Key(Key::Left));
        assert!(s.sel().is_none());
        assert_eq!(s.text(), "abc");
    }

    #[test]
    fn paste_normalises_line_endings_and_tabs() {
        let _g = clipboard::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        clipboard::set("a\r\nb\tc");
        let mut s = sp();
        s.event(&Event::Shortcut(Shortcut::Paste));
        assert_eq!(s.text(), "a\nb    c");
    }

    #[test]
    fn click_places_cursor_and_plain_click_has_no_selection() {
        let mut s = typed("hello");
        s.event(&Event::Down(PAD + ADV * 2, BAR + PAD + 3));
        s.event(&Event::Up(0, 0));
        assert_eq!(s.cursor(), (0, 2));
        assert!(s.sel().is_none());
    }

    #[test]
    fn scrolling_clamps_and_cursor_stays_visible() {
        let text: String = (0..40).map(|i| format!("line {}\n", i)).collect();
        let mut s = typed(&text);
        let rows = Sprout::rows();
        assert!(s.scroll > 0 && s.row < s.scroll + rows, "typing at the end scrolls to the cursor");
        s.event(&Event::Scroll(0, 0, -1000));
        assert_eq!(s.scroll, 0);
        s.event(&Event::Scroll(0, 0, 1000));
        assert_eq!(s.scroll, s.max_scroll());
        // keyboard to the top scrolls back
        for _ in 0..45 {
            s.key(Key::Up);
        }
        assert_eq!(s.scroll, 0);
        // a click maps through the scroll offset
        s.event(&Event::Scroll(0, 0, 10));
        s.event(&Event::Down(PAD, BAR + PAD + 1));
        s.event(&Event::Up(0, 0));
        assert_eq!(s.cursor().0, 10);
    }

    #[test]
    fn save_as_then_save_and_reopen_roundtrip() {
        let d = tmp("save");
        let mut s = Sprout::new(d.clone());
        "my note".chars().for_each(|c| s.insert(c));
        s.insert('\n');
        "line two".chars().for_each(|c| s.insert(c));
        assert!(s.is_dirty() && s.title().ends_with(" *"));
        s.event(&Event::Shortcut(Shortcut::Save)); // no path yet: asks for a name
        assert!(matches!(s.mode, Mode::SaveAs(_)));
        for _ in 0.."untitled.txt".len() {
            s.event(&Event::Key(Key::Backspace));
        }
        "note.txt".chars().for_each(|c| s.event(&Event::Char(c)));
        s.event(&Event::Key(Key::Enter));
        assert_eq!(fs::read_to_string(d.join("note.txt")).unwrap(), "my note\nline two\n");
        assert!(!s.is_dirty());
        assert_eq!(s.title(), "Sprout - note.txt");
        s.insert('!');
        s.event(&Event::Shortcut(Shortcut::Save)); // has a path now: saves straight away
        assert_eq!(fs::read_to_string(d.join("note.txt")).unwrap(), "my note\nline two!\n");
        let back = Sprout::open(&d.join("note.txt"), d.clone());
        assert_eq!(back.text(), "my note\nline two!");
        assert!(!back.is_dirty());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn save_as_can_be_cancelled_and_errors_are_shown() {
        let d = tmp("cancel");
        let mut s = Sprout::new(d.clone());
        s.insert('x');
        s.event(&Event::Shortcut(Shortcut::Save));
        s.event(&Event::Key(Key::Escape));
        assert!(matches!(s.mode, Mode::Edit));
        assert!(s.is_dirty());
        s.event(&Event::Shortcut(Shortcut::Save));
        for _ in 0..20 {
            s.event(&Event::Key(Key::Backspace));
        }
        "/definitely/not/a/dir/x.txt".chars().for_each(|c| s.event(&Event::Char(c)));
        s.event(&Event::Key(Key::Enter));
        assert!(s.status.as_deref().unwrap_or("").starts_with("Save failed"));
        assert!(s.is_dirty());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn open_handles_missing_big_and_empty_files() {
        let d = tmp("open");
        let missing = Sprout::open(&d.join("nope.txt"), d.clone());
        assert!(missing.status.as_deref().unwrap().starts_with("Cannot open"));
        assert!(missing.path().is_none());
        fs::write(d.join("empty.txt"), "").unwrap();
        assert_eq!(Sprout::open(&d.join("empty.txt"), d.clone()).text(), "");
        fs::write(d.join("big.txt"), vec![b'a'; 1_100_000]).unwrap();
        assert!(Sprout::open(&d.join("big.txt"), d.clone()).status.as_deref().unwrap().contains("too large"));
        fs::write(d.join("crlf.txt"), "a\r\nb\r\n").unwrap();
        assert_eq!(Sprout::open(&d.join("crlf.txt"), d.clone()).text(), "a\nb");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn language_follows_the_file_and_markdown_styling_can_be_toggled() {
        let d = std::env::temp_dir().join(format!("sprout-lang-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("a.rs"), "fn main() { /* hi */ }\n").unwrap();
        fs::write(d.join("n.md"), "# Title\n\nsome **bold** text\n```\ncode\n```\n").unwrap();
        let mut rs = Sprout::open(&d.join("a.rs"), d.clone());
        assert_eq!(rs.lang, Lang::Rust);
        let mut c = Canvas::new(W, H);
        rs.draw(&mut c);
        let mut md = Sprout::open(&d.join("n.md"), d.clone());
        assert_eq!(md.lang, Lang::Markdown);
        assert!(md.render_md);
        md.draw(&mut c);
        md.event(&Event::Down(W as i32 - 20, 10)); // the chip toggles styled/source
        assert!(!md.render_md);
        md.draw(&mut c);
        md.event(&Event::Down(W as i32 - 20, 10));
        assert!(md.render_md);
        let plain = Sprout::new(d.clone());
        assert_eq!(plain.lang, Lang::Plain);
        // the cursor line shows its source: moving the cursor does not change the text or panic
        md.event(&Event::Key(Key::Down));
        md.draw(&mut c);
        assert_eq!(md.text().lines().next(), Some("# Title"));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn draws_selection_scrollbar_and_save_bar_without_panicking() {
        let mut s = typed(&(0..40).map(|i| format!("row {}\n", i)).collect::<String>());
        s.event(&Event::Shortcut(Shortcut::SelectAll));
        let mut c = Canvas::new(W, H);
        s.draw(&mut c);
        s.event(&Event::Shortcut(Shortcut::Save));
        s.draw(&mut c);
    }
}

