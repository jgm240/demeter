//! Clock: analog face plus digital readout (local time via `date`, UTC fallback).
use seed::{theme, ui, App, Canvas, Event, Rect};
use std::f64::consts::PI;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Clock {
    fixed: Option<(u32, u32, u32)>,
}

pub fn now_hms() -> (u32, u32, u32) {
    let local = Command::new("date")
        .arg("+%H %M %S")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| {
            let v: Vec<u32> = s.split_whitespace().filter_map(|p| p.parse().ok()).collect();
            if v.len() == 3 { Some((v[0], v[1], v[2])) } else { None }
        });
    local.unwrap_or_else(|| {
        let s = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        (((s / 3600) % 24) as u32, ((s / 60) % 60) as u32, (s % 60) as u32)
    })
}

/// End point of a hand of length `len` at `frac` of a full turn clockwise from 12 o'clock.
pub fn hand_end(cx: i32, cy: i32, len: f64, frac: f64) -> (i32, i32) {
    let a = frac * 2.0 * PI;
    ((cx as f64 + len * a.sin()).round() as i32, (cy as f64 - len * a.cos()).round() as i32)
}

impl Clock {
    pub fn new() -> Self {
        Clock { fixed: None }
    }
    pub fn at(h: u32, m: u32, s: u32) -> Self {
        Clock { fixed: Some((h, m, s)) }
    }
}

impl Default for Clock {
    fn default() -> Self {
        Self::new()
    }
}

impl App for Clock {
    fn title(&self) -> String {
        "Clock".into()
    }
    fn size(&self) -> (u32, u32) {
        (300, 360)
    }

    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        ui::card(c, Rect::new(10, 10, c.w as i32 - 20, c.h as i32 - 20));
        let (h, m, s) = self.fixed.unwrap_or_else(now_hms);
        let (cx, cy, r) = (c.w as i32 / 2, 140, 104);
        c.circle(cx, cy, r + 5, theme::accent());
        c.circle(cx, cy, r, theme::surface());
        for i in 0..12 {
            let f = i as f64 / 12.0;
            let (x0, y0) = hand_end(cx, cy, (r - 12) as f64, f);
            let (x1, y1) = hand_end(cx, cy, (r - 3) as f64, f);
            c.line(x0, y0, x1, y1, if i % 3 == 0 { 4 } else { 2 }, if i % 3 == 0 { theme::text() } else { theme::text_dim() });
        }
        let hf = ((h % 12) as f64 + m as f64 / 60.0) / 12.0;
        let mf = (m as f64 + s as f64 / 60.0) / 60.0;
        let (hx, hy) = hand_end(cx, cy, 55.0, hf);
        let (mx, my) = hand_end(cx, cy, 82.0, mf);
        let (sx, sy) = hand_end(cx, cy, 90.0, s as f64 / 60.0);
        c.line(cx, cy, hx, hy, 6, theme::text());
        c.line(cx, cy, mx, my, 4, theme::text());
        c.line(cx, cy, sx, sy, 2, theme::accent());
        c.circle(cx, cy, 6, theme::accent());
        c.circle(cx, cy, 2, theme::surface());
        let digital = format!("{:02}:{:02}:{:02}", h, m, s);
        let pr = Rect::new(c.w as i32 / 2 - 92, 282, 184, 46);
        ui::pill(c, pr, theme::panel());
        c.rrect_stroke(pr, 23, theme::border());
        c.text_center(pr, &digital, 3, theme::text());
    }

    fn event(&mut self, _e: &Event) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hand_geometry() {
        assert_eq!(hand_end(100, 100, 50.0, 0.0), (100, 50)); // 12 o'clock: straight up
        assert_eq!(hand_end(100, 100, 50.0, 0.25), (150, 100)); // 3 o'clock: right
        assert_eq!(hand_end(100, 100, 50.0, 0.5), (100, 150)); // 6 o'clock: down
        assert_eq!(hand_end(100, 100, 50.0, 0.75), (50, 100)); // 9 o'clock: left
    }
    #[test]
    fn now_is_a_valid_time() {
        let (h, m, s) = now_hms();
        assert!(h < 24 && m < 60 && s < 61);
    }
    #[test]
    fn draws_without_panic_at_edge_times() {
        for t in [(0, 0, 0), (23, 59, 59), (12, 30, 15)] {
            let mut c = Canvas::new(300, 360);
            Clock::at(t.0, t.1, t.2).draw(&mut c);
        }
    }
}
