//! DiomedesOS branding, drawn procedurally so it scales to any size: app icons, the logo,
//! the boot screen, and a preview sheet. Shapes are authored on a 100x100 grid and rendered
//! supersampled for smooth edges.
//!
//! The logo itself lives in `logo.rs`.
use crate::canvas::{Canvas, Color, Rect};

type C = Color;

/// Render at `size` px with an authoring grid of 100 units (`k` = pixels per unit).
fn render(size: u32, draw: impl Fn(&mut Canvas, f32)) -> Canvas {
    let ss = if size >= 512 { 2 } else { 4 };
    let mut c = Canvas::new(size * ss, size * ss);
    draw(&mut c, (size * ss) as f32 / 100.0);
    c.downscale(ss)
}

fn p(k: f32, v: f32) -> i32 {
    (v * k).round() as i32
}
fn rr(c: &mut Canvas, k: f32, x: f32, y: f32, w: f32, h: f32, r: f32, col: C) {
    c.rrect(Rect::new(p(k, x), p(k, y), p(k, w), p(k, h)), p(k, r), col);
}
fn ci(c: &mut Canvas, k: f32, x: f32, y: f32, r: f32, col: C) {
    c.circle(p(k, x), p(k, y), p(k, r), col);
}
fn ln(c: &mut Canvas, k: f32, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, col: C) {
    c.line(p(k, x0), p(k, y0), p(k, x1), p(k, y1), p(k, t).max(1), col);
}
/// Point at `len` from (cx, cy) along `deg` degrees clockwise from 12 o'clock.
fn polar(cx: f32, cy: f32, len: f32, deg: f32) -> (f32, f32) {
    let a = deg.to_radians();
    (cx + len * a.sin(), cy - len * a.cos())
}

const WHITE: C = Color::rgb(255, 255, 255);
const INK: C = Color::rgb(30, 38, 32);

/// (top, bottom) tile colours per app.
fn palette(id: &str) -> Option<(C, C)> {
    Some(match id {
        "grove" => (C::rgb(102, 187, 106), C::rgb(46, 125, 50)),
        "sprout" => (C::rgb(174, 213, 129), C::rgb(104, 159, 56)),
        "stem" => (C::rgb(69, 90, 100), C::rgb(20, 28, 32)),
        "tasks" => (C::rgb(77, 182, 172), C::rgb(0, 121, 107)),
        "petal" => (C::rgb(255, 171, 145), C::rgb(239, 83, 80)),
        "calc" => (C::rgb(144, 164, 174), C::rgb(69, 90, 100)),
        "clock" => (C::rgb(129, 212, 250), C::rgb(2, 136, 209)),
        "about" => (C::rgb(102, 187, 106), C::rgb(27, 94, 32)),
        "app_grid" => (C::rgb(140, 120, 245), C::rgb(70, 48, 170)),
        "settings" => (C::rgb(255, 188, 84), C::rgb(236, 104, 0)),
        "roots" => (C::rgb(124, 179, 66), C::rgb(51, 105, 30)),
        "disks" => (C::rgb(120, 144, 156), C::rgb(55, 71, 79)),
        "logs" => (C::rgb(141, 110, 99), C::rgb(78, 52, 46)),
        "calendar" => (C::rgb(239, 154, 154), C::rgb(198, 40, 40)),
        "timer" => (C::rgb(255, 213, 79), C::rgb(245, 124, 0)),
        "welcome" => (C::rgb(129, 212, 250), C::rgb(1, 87, 155)),
        "nursery" => (C::rgb(165, 214, 167), C::rgb(46, 125, 50)),
        "gallery" => (C::rgb(179, 157, 219), C::rgb(81, 45, 168)),
        "pack" => (C::rgb(188, 170, 164), C::rgb(93, 64, 55)),
        "capture" => (C::rgb(244, 143, 177), C::rgb(173, 20, 87)),
        "sweep" => (C::rgb(144, 202, 249), C::rgb(21, 101, 192)),
        "snake" => (C::rgb(174, 213, 129), C::rgb(27, 94, 32)),
        "installer" => (C::rgb(128, 222, 234), C::rgb(0, 96, 100)),
        "news" => (C::rgb(159, 168, 218), C::rgb(40, 53, 147)),
        "weather" => (C::rgb(129, 212, 250), C::rgb(2, 119, 189)),
        _ => return None,
    })
}

fn glyph(id: &str, c: &mut Canvas, k: f32) {
    match id {
        "grove" => {
            rr(c, k, 18.0, 24.0, 28.0, 18.0, 5.0, C::rgb(200, 230, 201)); // tab
            rr(c, k, 14.0, 34.0, 72.0, 48.0, 8.0, C::rgb(200, 230, 201)); // back
            rr(c, k, 14.0, 46.0, 72.0, 36.0, 8.0, WHITE); // front
        }
        "sprout" => {
            rr(c, k, 24.0, 14.0, 52.0, 72.0, 7.0, WHITE);
            for (i, w) in [34.0, 34.0, 34.0, 20.0].iter().enumerate() {
                rr(c, k, 33.0, 27.0 + i as f32 * 11.0, *w, 5.0, 2.5, C::rgb(139, 180, 96));
            }
            c.ellipse(p(k, 66.0), p(k, 76.0), p(k, 9.0), p(k, 4.5), -0.7, C::rgb(76, 175, 80));
            ln(c, k, 60.0, 80.0, 68.0, 73.0, 1.6, C::rgb(46, 125, 50));
        }
        "stem" => {
            rr(c, k, 10.0, 20.0, 80.0, 60.0, 8.0, C::rgb(16, 22, 18));
            for (i, col) in [C::rgb(236, 95, 86), C::rgb(245, 191, 79), C::rgb(98, 197, 84)].iter().enumerate() {
                ci(c, k, 20.0 + i as f32 * 8.0, 29.0, 2.6, *col);
            }
            ln(c, k, 25.0, 46.0, 38.0, 56.0, 5.5, C::rgb(129, 199, 132));
            ln(c, k, 38.0, 56.0, 25.0, 66.0, 5.5, C::rgb(129, 199, 132));
            rr(c, k, 46.0, 63.0, 24.0, 5.5, 2.5, WHITE);
        }
        "tasks" => {
            for (i, y) in [30.0, 50.0, 70.0].iter().enumerate() {
                ci(c, k, 28.0, *y, 8.0, WHITE);
                if i == 0 {
                    ln(c, k, 23.5, *y, 27.0, *y + 4.0, 3.0, C::rgb(0, 121, 107));
                    ln(c, k, 27.0, *y + 4.0, 33.0, *y - 4.0, 3.0, C::rgb(0, 121, 107));
                } else {
                    ci(c, k, 28.0, *y, 5.2, C::rgb(20, 146, 133));
                }
                rr(c, k, 43.0, *y - 3.5, if i == 0 { 38.0 } else { 34.0 - i as f32 * 4.0 }, 7.0, 3.5, C::rgba(255, 255, 255, if i == 0 { 150 } else { 240 }));
            }
        }
        "petal" => {
            for i in 0..5 {
                let (x, y) = polar(50.0, 50.0, 23.0, i as f32 * 72.0);
                ci(c, k, x, y, 15.5, WHITE);
            }
            ci(c, k, 50.0, 50.0, 11.5, C::rgb(255, 213, 79));
        }
        "calc" => {
            rr(c, k, 22.0, 10.0, 56.0, 80.0, 9.0, C::rgb(236, 240, 236));
            rr(c, k, 28.0, 17.0, 44.0, 18.0, 4.0, C::rgb(38, 50, 56));
            rr(c, k, 52.0, 23.0, 14.0, 4.0, 2.0, C::rgb(129, 199, 132));
            for j in 0..3 {
                for i in 0..3 {
                    let col = if i == 2 && j == 2 { C::rgb(76, 175, 80) } else { C::rgb(176, 190, 197) };
                    rr(c, k, 28.5 + i as f32 * 15.0, 42.0 + j as f32 * 15.0, 12.0, 10.5, 3.0, col);
                }
            }
        }
        "clock" => {
            ci(c, k, 50.0, 50.0, 38.0, WHITE);
            ci(c, k, 50.0, 50.0, 34.0, C::rgb(247, 250, 247));
            for i in 0..12 {
                let (x0, y0) = polar(50.0, 50.0, 28.0, i as f32 * 30.0);
                let (x1, y1) = polar(50.0, 50.0, 32.0, i as f32 * 30.0);
                ln(c, k, x0, y0, x1, y1, if i % 3 == 0 { 2.6 } else { 1.4 }, INK);
            }
            let (hx, hy) = polar(50.0, 50.0, 20.0, 305.0); // 10:10
            let (mx, my) = polar(50.0, 50.0, 28.0, 60.0);
            ln(c, k, 50.0, 50.0, hx, hy, 4.6, INK);
            ln(c, k, 50.0, 50.0, mx, my, 3.4, INK);
            ci(c, k, 50.0, 50.0, 3.4, C::rgb(46, 125, 50));
        }
        "about" => crate::logo::draw_mark_on_grid(c, k, 0.66),
        "settings" => {
            // three sliders: tracks with round knobs
            for (i, (y, knob)) in [(30.0, 64.0), (50.0, 36.0), (70.0, 56.0)].iter().enumerate() {
                let _ = i;
                rr(c, k, 20.0, y - 3.5, 60.0, 7.0, 3.5, C::rgba(255, 255, 255, 120));
                ci(c, k, *knob, *y, 9.5, WHITE);
                ci(c, k, *knob, *y, 3.8, C::rgb(240, 130, 20));
            }
        }
        "roots" => {
            for (i, h) in [28.0f32, 44.0, 60.0].iter().enumerate() {
                rr(c, k, 24.0 + i as f32 * 20.0, 76.0 - h, 14.0, *h, 4.0, WHITE);
            }
            rr(c, k, 18.0, 78.0, 64.0, 5.0, 2.5, C::rgba(255, 255, 255, 150));
        }
        "disks" => {
            rr(c, k, 24.0, 30.0, 52.0, 40.0, 10.0, WHITE);
            ci(c, k, 66.0, 56.0, 4.0, C::rgb(55, 71, 79));
            rr(c, k, 32.0, 52.0, 20.0, 4.0, 2.0, C::rgba(55, 71, 79, 160));
            rr(c, k, 32.0, 60.0, 14.0, 4.0, 2.0, C::rgba(55, 71, 79, 160));
        }
        "logs" => {
            for (i, w) in [52.0f32, 40.0, 56.0, 34.0].iter().enumerate() {
                rr(c, k, 24.0, 28.0 + i as f32 * 14.0, *w, 7.0, 3.5, if i == 2 { C::rgb(255, 224, 130) } else { WHITE });
            }
        }
        "calendar" => {
            rr(c, k, 22.0, 26.0, 56.0, 52.0, 9.0, WHITE);
            rr(c, k, 22.0, 26.0, 56.0, 14.0, 7.0, C::rgb(255, 205, 210));
            for i in 0..6 {
                ci(c, k, 34.0 + (i % 3) as f32 * 16.0, 54.0 + (i / 3) as f32 * 14.0, 3.6, if i == 4 { C::rgb(198, 40, 40) } else { C::rgb(158, 158, 158) });
            }
        }
        "timer" => {
            ci(c, k, 50.0, 56.0, 28.0, WHITE);
            ci(c, k, 50.0, 56.0, 23.0, C::rgb(255, 243, 224));
            ln(c, k, 50.0, 56.0, 50.0, 40.0, 4.0, C::rgb(230, 81, 0));
            ln(c, k, 50.0, 56.0, 62.0, 62.0, 3.0, C::rgb(230, 81, 0));
            rr(c, k, 44.0, 20.0, 12.0, 7.0, 3.0, WHITE);
        }
        "welcome" => {
            ci(c, k, 50.0, 50.0, 14.0, WHITE);
            for i in 0..8 {
                let (x0, y0) = polar(50.0, 50.0, 22.0, i as f32 * 45.0);
                let (x1, y1) = polar(50.0, 50.0, 32.0, i as f32 * 45.0);
                ln(c, k, x0, y0, x1, y1, 5.0, WHITE);
            }
        }
        "nursery" => {
            rr(c, k, 32.0, 56.0, 36.0, 24.0, 6.0, WHITE);
            rr(c, k, 28.0, 52.0, 44.0, 8.0, 4.0, C::rgb(200, 230, 201));
            ln(c, k, 50.0, 52.0, 50.0, 34.0, 4.0, WHITE);
            ci(c, k, 40.0, 32.0, 9.0, WHITE);
            ci(c, k, 60.0, 28.0, 9.0, C::rgb(255, 224, 130));
        }
        "gallery" => {
            rr(c, k, 20.0, 26.0, 60.0, 48.0, 8.0, WHITE);
            ci(c, k, 38.0, 42.0, 6.0, C::rgb(255, 193, 7));
            ln(c, k, 26.0, 68.0, 44.0, 52.0, 6.0, C::rgb(149, 117, 205));
            ln(c, k, 44.0, 52.0, 60.0, 66.0, 6.0, C::rgb(149, 117, 205));
            ln(c, k, 56.0, 62.0, 72.0, 50.0, 6.0, C::rgb(179, 157, 219));
        }
        "pack" => {
            rr(c, k, 24.0, 28.0, 52.0, 48.0, 8.0, WHITE);
            for i in 0..5 {
                rr(c, k, 46.0, 30.0 + i as f32 * 9.0, 8.0, 4.0, 1.0, if i % 2 == 0 { C::rgb(121, 85, 72) } else { C::rgb(188, 170, 164) });
            }
            rr(c, k, 44.0, 70.0, 12.0, 10.0, 3.0, C::rgb(121, 85, 72));
        }
        "capture" => {
            for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let (cx, cy) = (50.0 + sx * 26.0, 50.0 + sy * 22.0);
                ln(c, k, cx, cy, cx - sx * 14.0, cy, 5.0, WHITE);
                ln(c, k, cx, cy, cx, cy - sy * 14.0, 5.0, WHITE);
            }
            ci(c, k, 50.0, 50.0, 9.0, WHITE);
        }
        "sweep" => {
            ci(c, k, 50.0, 50.0, 17.0, WHITE);
            for i in 0..8 {
                let (x0, y0) = polar(50.0, 50.0, 14.0, i as f32 * 45.0);
                let (x1, y1) = polar(50.0, 50.0, 28.0, i as f32 * 45.0);
                ln(c, k, x0, y0, x1, y1, 5.0, WHITE);
            }
            ci(c, k, 44.0, 44.0, 4.0, C::rgb(21, 101, 192));
        }
        "snake" => {
            let pts = [(24.0f32, 66.0f32), (42.0, 66.0), (42.0, 46.0), (62.0, 46.0), (62.0, 30.0)];
            for w in pts.windows(2) {
                ln(c, k, w[0].0, w[0].1, w[1].0, w[1].1, 11.0, WHITE);
            }
            ci(c, k, 62.0, 28.0, 9.0, WHITE);
            ci(c, k, 66.0, 26.0, 2.5, C::rgb(27, 94, 32));
            ci(c, k, 24.0, 66.0, 5.0, C::rgb(255, 255, 255));
        }
        "news" => {
            rr(c, k, 22.0, 24.0, 56.0, 52.0, 7.0, WHITE);
            rr(c, k, 30.0, 32.0, 40.0, 10.0, 3.0, C::rgb(40, 53, 147));
            for i in 0..3 {
                ln(c, k, 30.0, 52.0 + i as f32 * 8.0, 70.0, 52.0 + i as f32 * 8.0, 3.5, C::rgb(159, 168, 218));
            }
        }
        "weather" => {
            ci(c, k, 40.0, 38.0, 13.0, C::rgb(255, 213, 79));
            for i in 0..8 {
                let (x0, y0) = polar(40.0, 38.0, 18.0, i as f32 * 45.0);
                let (x1, y1) = polar(40.0, 38.0, 24.0, i as f32 * 45.0);
                ln(c, k, x0, y0, x1, y1, 4.0, C::rgb(255, 213, 79));
            }
            ci(c, k, 44.0, 64.0, 13.0, WHITE);
            ci(c, k, 60.0, 58.0, 17.0, WHITE);
            ci(c, k, 74.0, 66.0, 11.0, WHITE);
            rr(c, k, 32.0, 62.0, 52.0, 15.0, 7.0, WHITE);
        }
        "installer" => {
            ln(c, k, 50.0, 24.0, 50.0, 58.0, 8.0, WHITE);
            ln(c, k, 34.0, 44.0, 50.0, 60.0, 8.0, WHITE);
            ln(c, k, 66.0, 44.0, 50.0, 60.0, 8.0, WHITE);
            rr(c, k, 26.0, 70.0, 48.0, 8.0, 4.0, WHITE);
        }
        "app_grid" => {
            // a 3x3 grid of dots (centre one larger)
            for i in 0..9 {
                let (x, y) = (30.0 + (i % 3) as f32 * 20.0, 30.0 + (i / 3) as f32 * 20.0);
                ci(c, k, x, y, if i == 4 { 8.5 } else { 6.2 }, WHITE);
            }
        }
        _ => {}
    }
}

/// Square app icon (rounded tile with a glyph) at `size` px; `None` for unknown ids.
pub fn app_icon(id: &str, size: u32) -> Option<Canvas> {
    let (top, bot) = palette(id)?;
    Some(render(size, |c, k| {
        c.gradient_v(top, bot);
        let half = c.h as i32 / 2;
        for y in 0..half {
            let a = (22.0 * (1.0 - y as f32 / half as f32)) as u8; // fades out, no hard edge
            c.fill_rect(Rect::new(0, y, c.w as i32, 1), C::rgba(255, 255, 255, a));
        }
        glyph(id, c, k);
        c.erase_outside_rrect(p(k, 22.5));
    }))
}

/// The DiomedesOS mark on a transparent background (see [`crate::logo`] for the full set).
pub fn logo(size: u32) -> Canvas {
    crate::logo::mark(size, crate::logo::Scheme::Colour)
}

/// Boot splash: logo, name and a progress bar (`progress` is clamped to 0..=1).
pub fn boot_frame(w: u32, h: u32, progress: f32) -> Canvas {
    crate::logo::boot_frame(w, h, progress)
}

/// Preview sheet: every icon at 160 px with its name, the logo, and a legibility strip at 48 and 24 px.
pub fn icon_sheet(ids: &[&str]) -> Canvas {
    let (cols, cell, pad) = (5usize, 160i32, 44i32);
    let cells = ids.len() + 1; // + logo
    let rows = (cells + cols - 1) / cols;
    let w = pad + cols as i32 * (cell + pad);
    let h = pad + rows as i32 * (cell + pad + 28) + 130;
    let mut s = Canvas::new(w as u32, h as u32);
    s.gradient_v(C::rgb(244, 247, 244), C::rgb(222, 232, 223));
    for i in 0..cells {
        let (x, y) = (pad + (i % cols) as i32 * (cell + pad), pad + (i / cols) as i32 * (cell + pad + 28));
        let name = if i < ids.len() {
            if let Some(icon) = app_icon(ids[i], cell as u32) {
                s.rrect(Rect::new(x + 4, y + 10, cell - 8, cell - 8), 34, C::rgba(0, 0, 0, 30)); // shadow
                s.blit(&icon, x, y);
            }
            ids[i].chars().take(1).flat_map(|c| c.to_uppercase()).chain(ids[i].chars().skip(1)).collect::<String>()
        } else {
            s.blit(&logo(cell as u32), x, y);
            "Logo".to_string()
        };
        let tw = Canvas::text_width(&name, 2) - 2;
        s.text(x + (cell - tw) / 2, y + cell + 12, &name, 2, C::rgb(30, 38, 32));
    }
    // small-size strip on dark: how the icons hold up at 48 and 24 px
    let y0 = h - 130;
    s.fill_rect(Rect::new(0, y0, w, 130), C::rgb(18, 26, 20));
    let mut x = pad;
    for id in ids {
        for size in [48u32, 24] {
            if let Some(icon) = app_icon(id, size) {
                s.blit(&icon, x, y0 + 65 - size as i32 / 2);
                x += size as i32 + 10;
            }
        }
        x += 8;
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    const IDS: [&str; 8] = ["grove", "sprout", "stem", "tasks", "petal", "calc", "clock", "about"];

    #[test]
    fn every_icon_is_a_rounded_tile() {
        for id in IDS {
            let i = app_icon(id, 64).unwrap();
            assert_eq!((i.w, i.h), (64, 64));
            assert_eq!(i.get(0, 0).unwrap().a, 0, "{} corner should be transparent", id);
            assert_eq!(i.get(32, 4).unwrap().a, 255, "{} edge centre should be opaque", id);
        }
        assert!(app_icon("nope", 64).is_none());
    }

    #[test]
    fn settings_icon_shows_sliders_not_a_gear() {
        let i = app_icon("settings", 128).unwrap();
        assert_eq!(i.get(0, 0).unwrap().a, 0);
        let white = |x, y| i.get(x, y).map_or(false, |p| p.b > 200 && p.r > 240);
        assert!(white(87, 38), "ring of the first knob (64,30) + 9 units");
        let hub = i.get(82, 38).unwrap();
        assert!(hub.b < 120, "knob hub shows the tile colour: {:?}", hub);
        assert!(!white(64, 64 + 40), "nothing where a gear tooth used to stick out");
        let orange = i.get(10, 100).unwrap();
        assert!(orange.r > 200 && orange.b < 140, "tile is orange, not grey: {:?}", orange);
    }

    #[test]
    fn app_grid_icon_is_a_dot_grid_on_a_purple_tile() {
        let i = app_icon("app_grid", 128).unwrap();
        assert_eq!(i.get(0, 0).unwrap().a, 0);
        assert_eq!(i.get(64, 4).unwrap().a, 255);
        let tile = i.get(8, 64).unwrap();
        assert!(tile.b > tile.g && tile.r > tile.g, "violet tile: {:?}", tile);
        assert!(i.get(64, 64).unwrap().g > 240, "centre dot is white");
        assert!(i.get(38, 38).unwrap().g > 240, "corner dot is white");
        let colourful = i.pixels_where(|p| p.g > 200 && (p.r < 150 || p.b < 150));
        assert_eq!(colourful, 0, "no rainbow squares: it is monochrome dots");
    }

    #[test]
    fn glyphs_actually_draw() {
        // the centre must differ from a plain gradient tile for every app
        for id in IDS {
            let with = app_icon(id, 64).unwrap();
            let (top, bot) = palette(id).unwrap();
            let plain = top.lerp(bot, 0.5);
            let dist = |q: &[u8]| (q[0] as i32 - plain.r as i32).abs() + (q[1] as i32 - plain.g as i32).abs() + (q[2] as i32 - plain.b as i32).abs();
            let px = with.px.chunks(4).filter(|q| q[3] == 255 && dist(q) > 60).count();
            assert!(px > 100, "{} looks empty ({} distinct px)", id, px);
        }
    }

    #[test]
    fn sheet_builds() {
        let s = icon_sheet(&IDS);
        assert!(s.w > 900 && s.h > 400);
    }
}
