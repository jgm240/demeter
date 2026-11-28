//! Small helpers shared by the built-in apps: header bar, list rows, bars, text and command helpers.
use seed::{theme, ui, Canvas, Color, Rect};
use std::process::Command;

pub const HEAD: i32 = 44;
pub const ROW: i32 = 30;

/// The rounded title bar every app starts with: a title on the left and an optional chip on the right.
pub fn header(c: &mut Canvas, title: &str, chip: &str) -> Rect {
    let head = Rect::new(10, 6, c.w as i32 - 20, HEAD - 12);
    ui::pill(c, head, theme::panel());
    c.rrect_stroke(head, head.h / 2, theme::border());
    c.text(head.x + 16, head.y + (head.h - 14) / 2, title, 2, theme::text());
    if !chip.is_empty() {
        let cw = Canvas::text_width(chip, 2) + 20;
        ui::pill(c, Rect::new(head.x + head.w - cw - 5, head.y + 4, cw, head.h - 8), theme::accent_soft());
        c.text(head.x + head.w - cw + 5, head.y + (head.h - 14) / 2, chip, 2, theme::accent_dark());
    }
    head
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max.saturating_sub(2)).chain("..".chars()).collect()
    }
}

/// A list row: `left` text, `right` text (dim), optional selection highlight.
pub fn list_row(c: &mut Canvas, r: Rect, left: &str, right: &str, selected: bool) {
    if selected {
        c.rrect(r, 10, theme::accent_soft());
    }
    let rw = Canvas::ink_width(right, 2);
    c.text_fit(r.x + 12, r.y + (r.h - 14) / 2, left, 2, theme::text(), (r.w - rw - 36).max(24));
    c.text(r.x + r.w - rw - 12, r.y + (r.h - 14) / 2, right, 2, theme::text_dim());
}

/// A horizontal progress bar, `frac` 0..=1.
pub fn bar(c: &mut Canvas, r: Rect, frac: f32, color: Color) {
    ui::pill(c, r, theme::border());
    let w = ((r.w as f32) * frac.clamp(0.0, 1.0)).round() as i32;
    if w > 0 {
        ui::pill(c, Rect::new(r.x, r.y, w.max(r.h), r.h), color);
    }
}

pub fn fmt_bytes(n: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let (mut v, mut i) = (n as f64, 0);
    while v >= 1024.0 && i < 4 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{} B", n) } else { format!("{:.1} {}", v, U[i]) }
}

/// Run a command and return its stdout (None if it cannot run or fails).
pub fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd).args(args).output().ok()?;
    if o.status.success() { Some(String::from_utf8_lossy(&o.stdout).into_owned()) } else { None }
}

/// Open a web address in the system's browser (best effort; false if there is none).
pub fn open_url(url: &str) -> bool {
    use std::process::Stdio;
    if !crate::net::url_ok(url) || crate::net::offline() {
        return false;
    }
    ["xdg-open", "open"].iter().any(|prog| Command::new(prog).arg(url).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok())
}

/// `lines` cut to `n`, with ".." added to the last one when something was left out.
pub fn clamp_lines(mut lines: Vec<String>, n: usize) -> Vec<String> {
    if lines.len() > n && n > 0 {
        lines.truncate(n);
        let last = lines.last_mut().unwrap();
        let keep = last.chars().count().saturating_sub(2);
        *last = last.chars().take(keep).collect::<String>() + "..";
    }
    lines
}

/// Move a scroll offset by `lines`, keeping it inside the list.
pub fn scroll(off: &mut usize, lines: i32, total: usize, visible: usize) {
    let max = total.saturating_sub(visible) as i32;
    *off = (*off as i32 + lines).clamp(0, max) as usize;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn helpers() {
        assert_eq!(truncate("hello", 10), "hello");
        assert_eq!(truncate("hello world", 8), "hello ..");
        assert_eq!(fmt_bytes(512), "512 B");
        assert_eq!(fmt_bytes(1536), "1.5 KB");
        assert_eq!(fmt_bytes(5 * 1024 * 1024 * 1024), "5.0 GB");
        let mut o = 0;
        scroll(&mut o, 5, 10, 4);
        assert_eq!(o, 5);
        scroll(&mut o, 50, 10, 4);
        assert_eq!(o, 6);
        scroll(&mut o, -50, 10, 4);
        assert_eq!(o, 0);
        let mut c = Canvas::new(300, 100);
        header(&mut c, "T", "chip");
        bar(&mut c, Rect::new(10, 50, 100, 10), 0.5, theme::accent());
        list_row(&mut c, Rect::new(10, 60, 200, 30), "a very long label that must be cut", "right", true);
    }
}
