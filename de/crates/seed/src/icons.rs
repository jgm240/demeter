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

const INK: C = Color::rgb(30, 38, 32);

/// Warm paper white for glyphs, and the one accent every icon shares.
const CREAM: C = Color::rgb(245, 238, 222);
const GOLD: C = Color::rgb(255, 196, 48);

/// The tile colour per app: bright but flat (no gradient or gloss), with earthy undertones.
fn palette(id: &str) -> Option<C> {
    Some(match id {
        "grove" => C::rgb(96, 160, 72),
        "sprout" => C::rgb(214, 170, 40),
        "stem" => C::rgb(62, 72, 76),
        "tasks" => C::rgb(38, 160, 140),
        "petal" => C::rgb(232, 98, 88),
        "calc" => C::rgb(60, 110, 200),
        "clock" => C::rgb(76, 120, 170),
        "about" => C::rgb(30, 130, 76),
        "app_grid" => C::rgb(112, 96, 200),
        "settings" => C::rgb(176, 116, 80),
        "roots" => C::rgb(214, 120, 56),
        "disks" => C::rgb(120, 134, 142),
        "logs" => C::rgb(150, 104, 76),
        "calendar" => C::rgb(206, 62, 76),
        "timer" => C::rgb(240, 150, 30),
        "welcome" => C::rgb(60, 160, 110),
        "nursery" => C::rgb(110, 176, 70),
        "gallery" => C::rgb(150, 90, 170),
        "pack" => C::rgb(200, 130, 80),
        "capture" => C::rgb(222, 82, 130),
        "sweep" => C::rgb(50, 140, 190),
        "snake" => C::rgb(150, 180, 50),
        "installer" => C::rgb(40, 150, 160),
        "news" => C::rgb(80, 100, 200),
        "weather" => C::rgb(80, 160, 220),
        _ => return None,
    })
}

fn glyph(id: &str, c: &mut Canvas, k: f32) {
    let deep = palette(id).unwrap_or(INK);
    let dark = C::rgb(deep.r / 2, deep.g / 2, deep.b / 2);
    match id {
        "grove" => {
            rr(c, k, 18.0, 24.0, 28.0, 18.0, 5.0, C::rgba(245, 238, 222, 170)); // tab
            rr(c, k, 14.0, 34.0, 72.0, 48.0, 8.0, C::rgba(245, 238, 222, 170)); // back
            rr(c, k, 14.0, 46.0, 72.0, 36.0, 8.0, CREAM); // front
            rr(c, k, 24.0, 58.0, 20.0, 5.0, 2.5, GOLD);
        }
        "sprout" => {
            rr(c, k, 24.0, 14.0, 52.0, 72.0, 7.0, CREAM);
            for (i, w) in [34.0, 34.0, 34.0, 20.0].iter().enumerate() {
                rr(c, k, 33.0, 27.0 + i as f32 * 11.0, *w, 5.0, 2.5, deep);
            }
            c.ellipse(p(k, 66.0), p(k, 76.0), p(k, 10.0), p(k, 5.0), -0.7, C::rgb(70, 130, 50));
        }
        "stem" => {
            rr(c, k, 10.0, 20.0, 80.0, 60.0, 8.0, CREAM);
            rr(c, k, 14.0, 24.0, 72.0, 52.0, 5.0, C::rgb(24, 28, 27));
            ln(c, k, 25.0, 40.0, 38.0, 50.0, 5.5, GOLD);
            ln(c, k, 38.0, 50.0, 25.0, 60.0, 5.5, GOLD);
            rr(c, k, 46.0, 57.0, 24.0, 5.5, 2.5, CREAM);
        }
        "tasks" => {
            for (i, y) in [30.0, 50.0, 70.0].iter().enumerate() {
                ci(c, k, 28.0, *y, 8.0, CREAM);
                ci(c, k, 28.0, *y, 5.0, deep);
                if i == 0 {
                    ln(c, k, 23.5, *y, 27.0, *y + 4.0, 3.2, GOLD);
                    ln(c, k, 27.0, *y + 4.0, 33.0, *y - 5.0, 3.2, GOLD);
                }
                rr(c, k, 43.0, *y - 3.5, 38.0 - i as f32 * 6.0, 7.0, 3.5, if i == 0 { C::rgba(245, 238, 222, 130) } else { CREAM });
            }
        }
        "petal" => {
            for i in 0..5 {
                let (x, y) = polar(50.0, 50.0, 23.0, i as f32 * 72.0);
                ci(c, k, x, y, 15.5, CREAM);
            }
            ci(c, k, 50.0, 50.0, 11.5, GOLD);
        }
        "calc" => {
            // an abacus: a frame, three rods and beads pushed to either side
            rr(c, k, 14.0, 20.0, 72.0, 60.0, 8.0, CREAM);
            rr(c, k, 19.0, 25.0, 62.0, 50.0, 4.0, deep);
            for (j, (left, total)) in [(3usize, 5usize), (2, 5), (4, 5)].iter().enumerate() {
                let y = 34.0 + j as f32 * 16.0;
                ln(c, k, 19.0, y, 81.0, y, 1.6, C::rgba(245, 238, 222, 120));
                for b in 0..*total {
                    let x = if b < *left { 28.0 + b as f32 * 9.5 } else { 72.0 - (*total - 1 - b) as f32 * 9.5 };
                    ci(c, k, x, y, 4.6, if (j + b) % 4 == 0 { GOLD } else { CREAM });
                }
            }
        }
        "clock" => {
            // a sundial: a dial with hour marks and a slanted shadow
            ci(c, k, 50.0, 50.0, 38.0, CREAM);
            ci(c, k, 50.0, 50.0, 33.0, deep);
            for i in 0..12 {
                let (x0, y0) = polar(50.0, 50.0, 26.0, i as f32 * 30.0);
                let (x1, y1) = polar(50.0, 50.0, 30.0, i as f32 * 30.0);
                ln(c, k, x0, y0, x1, y1, if i % 3 == 0 { 2.8 } else { 1.5 }, CREAM);
            }
            ln(c, k, 50.0, 56.0, 63.0, 38.0, 6.0, GOLD); // shadow
            ln(c, k, 50.0, 58.0, 50.0, 28.0, 5.0, CREAM); // gnomon
            ci(c, k, 50.0, 58.0, 4.0, CREAM);
        }
        "about" => crate::logo::draw_mark_on_grid(c, k, 0.66),
        "settings" => {
            // a cog
            for i in 0..8 {
                let (x0, y0) = polar(50.0, 50.0, 24.0, i as f32 * 45.0);
                let (x1, y1) = polar(50.0, 50.0, 35.0, i as f32 * 45.0);
                ln(c, k, x0, y0, x1, y1, 11.0, CREAM);
            }
            ci(c, k, 50.0, 50.0, 28.0, CREAM);
            ci(c, k, 50.0, 50.0, 12.0, deep);
            ci(c, k, 50.0, 50.0, 5.0, GOLD);
        }
        "roots" => {
            for (i, h) in [28.0f32, 44.0, 60.0].iter().enumerate() {
                rr(c, k, 24.0 + i as f32 * 20.0, 76.0 - h, 14.0, *h, 4.0, CREAM);
            }
            rr(c, k, 18.0, 79.0, 64.0, 5.0, 2.5, GOLD);
        }
        "disks" => {
            rr(c, k, 22.0, 30.0, 56.0, 40.0, 10.0, CREAM);
            ci(c, k, 67.0, 56.0, 4.0, GOLD);
            rr(c, k, 30.0, 52.0, 22.0, 4.5, 2.2, deep);
            rr(c, k, 30.0, 60.0, 15.0, 4.5, 2.2, deep);
        }
        "logs" => {
            for (i, w) in [52.0f32, 40.0, 56.0, 34.0].iter().enumerate() {
                rr(c, k, 24.0, 28.0 + i as f32 * 14.0, *w, 7.0, 3.5, if i == 2 { GOLD } else { CREAM });
            }
        }
        "calendar" => {
            rr(c, k, 22.0, 26.0, 56.0, 52.0, 8.0, CREAM);
            rr(c, k, 22.0, 26.0, 56.0, 15.0, 7.0, GOLD);
            rr(c, k, 22.0, 34.0, 56.0, 7.0, 0.0, GOLD);
            rr(c, k, 34.0, 20.0, 5.0, 12.0, 2.5, CREAM);
            rr(c, k, 61.0, 20.0, 5.0, 12.0, 2.5, CREAM);
            for i in 0..6 {
                ci(c, k, 34.0 + (i % 3) as f32 * 16.0, 55.0 + (i / 3) as f32 * 13.0, 3.6, if i == 4 { deep } else { C::rgba(60, 50, 40, 90) });
            }
        }
        "timer" => {
            ci(c, k, 50.0, 56.0, 29.0, CREAM);
            ci(c, k, 50.0, 56.0, 24.0, deep);
            ln(c, k, 50.0, 56.0, 50.0, 38.0, 4.2, CREAM);
            ln(c, k, 50.0, 56.0, 63.0, 63.0, 3.4, dark);
            rr(c, k, 43.0, 17.0, 14.0, 7.0, 3.0, CREAM);
            ln(c, k, 50.0, 24.0, 50.0, 28.0, 4.0, CREAM);
        }
        "welcome" => {
            // a laurel wreath
            for i in 0..12 {
                if i == 6 {
                    continue;
                }
                let th = i as f32 * 30.0;
                let (x, y) = polar(50.0, 50.0, 29.0, th);
                c.ellipse(p(k, x), p(k, y), p(k, 10.0), p(k, 5.0), th.to_radians(), CREAM);
            }
            ci(c, k, 50.0, 50.0, 9.0, GOLD);
        }
        "nursery" => {
            rr(c, k, 32.0, 56.0, 36.0, 24.0, 6.0, CREAM);
            rr(c, k, 27.0, 51.0, 46.0, 9.0, 4.0, C::rgba(245, 238, 222, 200));
            ln(c, k, 50.0, 52.0, 50.0, 34.0, 4.0, CREAM);
            c.ellipse(p(k, 39.0), p(k, 34.0), p(k, 11.0), p(k, 6.0), -0.5, CREAM);
            c.ellipse(p(k, 61.0), p(k, 28.0), p(k, 11.0), p(k, 6.0), 0.5, GOLD);
        }
        "gallery" => {
            rr(c, k, 18.0, 24.0, 64.0, 52.0, 8.0, CREAM);
            ci(c, k, 36.0, 40.0, 6.5, GOLD);
            ln(c, k, 24.0, 68.0, 42.0, 50.0, 6.5, deep);
            ln(c, k, 42.0, 50.0, 58.0, 66.0, 6.5, deep);
            ln(c, k, 54.0, 62.0, 72.0, 48.0, 6.5, C::rgba(104, 70, 100, 170));
        }
        "pack" => {
            rr(c, k, 24.0, 26.0, 52.0, 52.0, 8.0, CREAM);
            for i in 0..5 {
                rr(c, k, 46.0, 28.0 + i as f32 * 9.0, 8.0, 4.0, 1.0, if i % 2 == 0 { deep } else { C::rgba(150, 104, 76, 120) });
            }
            rr(c, k, 43.0, 70.0, 14.0, 10.0, 3.0, GOLD);
        }
        "capture" => {
            for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let (cx, cy) = (50.0 + sx * 26.0, 50.0 + sy * 22.0);
                ln(c, k, cx, cy, cx - sx * 14.0, cy, 5.0, CREAM);
                ln(c, k, cx, cy, cx, cy - sy * 14.0, 5.0, CREAM);
            }
            ci(c, k, 50.0, 50.0, 9.0, GOLD);
        }
        "sweep" => {
            ci(c, k, 50.0, 50.0, 17.0, CREAM);
            for i in 0..8 {
                let (x0, y0) = polar(50.0, 50.0, 14.0, i as f32 * 45.0);
                let (x1, y1) = polar(50.0, 50.0, 28.0, i as f32 * 45.0);
                ln(c, k, x0, y0, x1, y1, 5.0, CREAM);
            }
            ci(c, k, 44.0, 44.0, 4.5, GOLD);
        }
        "snake" => {
            let pts = [(24.0f32, 66.0f32), (42.0, 66.0), (42.0, 46.0), (62.0, 46.0), (62.0, 30.0)];
            for w in pts.windows(2) {
                ln(c, k, w[0].0, w[0].1, w[1].0, w[1].1, 11.0, CREAM);
            }
            ci(c, k, 62.0, 28.0, 9.0, CREAM);
            ci(c, k, 66.0, 26.0, 2.6, dark);
            ln(c, k, 62.0, 19.0, 62.0, 12.0, 2.4, GOLD);
            ci(c, k, 24.0, 66.0, 5.5, CREAM);
        }
        "news" => {
            rr(c, k, 20.0, 22.0, 60.0, 56.0, 7.0, CREAM);
            rr(c, k, 27.0, 29.0, 46.0, 11.0, 3.0, deep);
            rr(c, k, 27.0, 46.0, 18.0, 18.0, 3.0, GOLD);
            for i in 0..3 {
                ln(c, k, 51.0, 49.0 + i as f32 * 6.0, 73.0, 49.0 + i as f32 * 6.0, 3.0, deep);
            }
            ln(c, k, 27.0, 70.0, 73.0, 70.0, 3.0, C::rgba(50, 64, 110, 130));
        }
        "weather" => {
            ci(c, k, 38.0, 38.0, 13.0, GOLD);
            for i in 0..8 {
                let (x0, y0) = polar(38.0, 38.0, 18.0, i as f32 * 45.0);
                let (x1, y1) = polar(38.0, 38.0, 24.0, i as f32 * 45.0);
                ln(c, k, x0, y0, x1, y1, 4.0, GOLD);
            }
            ci(c, k, 44.0, 64.0, 13.0, CREAM);
            ci(c, k, 60.0, 58.0, 17.0, CREAM);
            ci(c, k, 74.0, 66.0, 11.0, CREAM);
            rr(c, k, 32.0, 62.0, 52.0, 15.0, 7.0, CREAM);
        }
        "installer" => {
            ln(c, k, 50.0, 22.0, 50.0, 56.0, 8.0, CREAM);
            ln(c, k, 34.0, 42.0, 50.0, 58.0, 8.0, CREAM);
            ln(c, k, 66.0, 42.0, 50.0, 58.0, 8.0, CREAM);
            rr(c, k, 26.0, 70.0, 48.0, 8.0, 4.0, GOLD);
        }
        "app_grid" => {
            // a 3x3 grid of dots (centre one larger)
            for i in 0..9 {
                let (x, y) = (30.0 + (i % 3) as f32 * 20.0, 30.0 + (i / 3) as f32 * 20.0);
                ci(c, k, x, y, if i == 4 { 8.5 } else { 6.2 }, if i == 4 { GOLD } else { CREAM });
            }
        }
        _ => {}
    }
}

/// Square app icon (a flat enamel-style tile with a thin inset ring and a cream glyph) at `size`
/// px; `None` for unknown ids.
pub fn app_icon(id: &str, size: u32) -> Option<Canvas> {
    let tile = palette(id)?;
    let paper = tile.luma() > 200.0; // light tiles get a dark ring
    Some(render(size, |c, k| {
        c.fill(tile);
        // a hairline ring just inside the edge
        let ring = if paper { C::rgba(60, 50, 30, 60) } else { C::rgba(245, 238, 222, 60) };
        rr(c, k, 4.5, 4.5, 91.0, 91.0, 16.5, ring);
        rr(c, k, 6.0, 6.0, 88.0, 88.0, 15.0, tile);
        glyph(id, c, k);
        c.erase_outside_rrect(p(k, 19.0));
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
    fn settings_icon_is_a_cog_on_a_clay_tile() {
        let i = app_icon("settings", 128).unwrap();
        assert_eq!(i.get(0, 0).unwrap().a, 0);
        let cream = |x, y| i.get(x, y).map_or(false, |p| p.r > 230 && p.g > 220 && p.b > 200);
        assert!(cream(64 + 30, 64), "the cog's body");
        assert!(!cream(64, 64 - 8), "a hole in the middle of the cog");
        let hub = i.get(64, 64).unwrap();
        assert!(hub.r > 200 && hub.b < 120, "gold hub: {:?}", hub);
        let tile = i.get(12, 100).unwrap();
        assert!(tile.r > tile.b && tile.r < 180, "clay tile, not a neon one: {:?}", tile);
    }

    #[test]
    fn tiles_are_flat_and_muted_not_glossy_rainbow() {
        for id in IDS {
            let i = app_icon(id, 128).unwrap();
            // the tile corner area is one flat colour (no gradient, no highlight)
            let (a, b) = (i.get(9, 40).unwrap(), i.get(9, 100).unwrap());
            if b.a == 255 && a.a == 255 {
                let d = (a.r as i32 - b.r as i32).abs() + (a.g as i32 - b.g as i32).abs() + (a.b as i32 - b.b as i32).abs();
                assert!(d < 12, "{} has a gradient: {:?} vs {:?}", id, a, b);
            }
            // bright, but no tile is a fully saturated colour
            let t = palette(id).unwrap();
            let (mx, mn) = (t.r.max(t.g).max(t.b) as i32, t.r.min(t.g).min(t.b) as i32);
            assert!(mx - mn < 190, "{} is too saturated", id);
        }
    }

    #[test]
    fn app_grid_icon_is_a_dot_grid_with_one_gold_dot() {
        let i = app_icon("app_grid", 128).unwrap();
        assert_eq!(i.get(0, 0).unwrap().a, 0);
        assert_eq!(i.get(64, 4).unwrap().a, 255);
        let gold = i.get(64, 64).unwrap();
        assert!(gold.r > 200 && gold.b < 100, "centre dot is gold: {:?}", gold);
        let corner = i.get(38, 38).unwrap();
        assert!(corner.r > 230 && corner.g > 220, "corner dot is cream: {:?}", corner);
    }

    #[test]
    fn glyphs_actually_draw() {
        // the centre must differ from a plain gradient tile for every app
        for id in IDS {
            let with = app_icon(id, 64).unwrap();
            let plain = palette(id).unwrap();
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
