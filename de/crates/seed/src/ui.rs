//! Small shared widgets with the polished look: rounded cards, pills, toggles, segmented
//! controls. Everything reads the live theme, so apps using these follow light/dark and the accent.
use crate::canvas::{Canvas, Color, Rect};
use crate::theme;

/// A rounded panel with a hairline border.
pub fn card(c: &mut Canvas, r: Rect) {
    c.rrect(r, 16, theme::surface());
    c.rrect_stroke(r, 16, theme::border());
}

pub fn pill(c: &mut Canvas, r: Rect, fill: Color) {
    c.rrect(r, r.h / 2, fill);
}

/// A rounded button; `primary` uses the accent colour.
pub fn button(c: &mut Canvas, r: Rect, label: &str, primary: bool) {
    if primary {
        pill(c, r, theme::accent());
        c.text_center_fit(r, label, 2, theme::on_accent(), r.h / 4);
    } else {
        pill(c, r, theme::surface());
        c.rrect_stroke(r, r.h / 2, theme::border());
        c.text_center_fit(r, label, 2, theme::text(), r.h / 4);
    }
}

/// An on/off switch, 46 x 26.
pub fn toggle(c: &mut Canvas, x: i32, y: i32, on: bool) -> Rect {
    let r = Rect::new(x, y, 46, 26);
    pill(c, r, if on { theme::accent() } else { theme::border() });
    let knob_x = if on { x + 46 - 13 } else { x + 13 };
    c.circle(knob_x + 0, y + 14, 11, Color::rgba(0, 0, 0, 40)); // soft shadow
    c.circle(knob_x, y + 13, 10, theme::WHITE);
    r
}

/// Segment rectangles for `n` equal segments in `r`.
pub fn segments(r: Rect, n: usize) -> Vec<Rect> {
    let w = r.w / n.max(1) as i32;
    (0..n).map(|i| Rect::new(r.x + i as i32 * w, r.y, w, r.h)).collect()
}

/// Which segment of `n` in `r` contains (x, y).
pub fn segment_at(r: Rect, n: usize, x: i32, y: i32) -> Option<usize> {
    segments(r, n).iter().position(|s| s.contains(x, y))
}

/// A pill-shaped group of options with the selected one highlighted in the accent colour.
pub fn segmented(c: &mut Canvas, r: Rect, labels: &[&str], selected: usize) {
    pill(c, r, theme::panel());
    c.rrect_stroke(r, r.h / 2, theme::border());
    for (i, seg) in segments(r, labels.len()).iter().enumerate() {
        let inner = Rect::new(seg.x + 3, seg.y + 3, seg.w - 6, seg.h - 6);
        if i == selected {
            pill(c, inner, theme::accent());
            c.text_center_fit(inner, labels[i], 2, theme::on_accent(), 6);
        } else {
            c.text_center_fit(inner, labels[i], 2, theme::text_dim(), 6);
        }
    }
}

/// A colour dot; the selected one gets a ring.
pub fn swatch(c: &mut Canvas, cx: i32, cy: i32, r: i32, color: Color, selected: bool) {
    if selected {
        c.circle(cx, cy, r + 5, theme::text().with_alpha_scaled(0.55));
        c.circle(cx, cy, r + 3, theme::surface());
    }
    c.circle(cx, cy, r, color);
}

/// Small caps heading with a muted explanation, like "WI-FI CLIENTS with signal strength".
pub fn heading(c: &mut Canvas, x: i32, y: i32, title: &str, note: &str) {
    let end = c.text(x, y, &title.to_uppercase(), 2, theme::text());
    if !note.is_empty() {
        c.text(end + 12, y, note, 2, theme::text_dim());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings;

    #[test]
    fn segment_hit_testing() {
        let r = Rect::new(10, 10, 200, 30);
        let segs = segments(r, 2);
        assert_eq!((segs[0].w, segs[1].x), (100, 110));
        assert_eq!(segment_at(r, 2, 15, 20), Some(0));
        assert_eq!(segment_at(r, 2, 150, 20), Some(1));
        assert_eq!(segment_at(r, 2, 5, 20), None);
        assert_eq!(segment_at(r, 2, 150, 60), None);
    }

    #[test]
    fn widgets_draw_with_the_live_theme() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        for dark in [false, true] {
            settings::set_dark(dark);
            let mut c = Canvas::new(300, 200);
            c.fill(theme::bg());
            card(&mut c, Rect::new(10, 10, 280, 100));
            let on = toggle(&mut c, 20, 20, true);
            toggle(&mut c, 80, 20, false);
            segmented(&mut c, Rect::new(10, 120, 200, 30), &["Light", "Dark"], 1);
            button(&mut c, Rect::new(10, 160, 80, 30), "OK", true);
            button(&mut c, Rect::new(100, 160, 80, 30), "No", false);
            swatch(&mut c, 250, 40, 8, Color::rgb(255, 0, 0), true);
            heading(&mut c, 20, 80, "Clients", "with signal");
            assert_eq!(c.get(on.x + 6, on.y + 13).unwrap(), theme::accent(), "an 'on' toggle shows the accent");
            assert_eq!(c.get(150, 25).unwrap(), theme::surface(), "card interior is the surface colour");
        }
        settings::reset_for_tests();
    }
}
