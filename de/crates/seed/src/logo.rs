//! The DiomedesOS logo set, drawn in code (no fonts, no image files): the mark, a geometric
//! "DiomedesOS" wordmark, horizontal and stacked lockups, favicons, the boot logo and a social card.
//!
//! The mark is a lowercase **c** drawn as a thick ring, with a leaf growing out of its opening:
//! the "c" of diomedes, and a seedling. Everything is authored in grid units and rendered
//! supersampled so edges are smooth at any size.
use crate::canvas::{Canvas, Color, Rect};

type C = Color;

pub const GREEN_DEEP: C = Color::rgb(27, 94, 32);
pub const GREEN_MID: C = Color::rgb(67, 160, 71);
pub const GREEN_LIGHT: C = Color::rgb(129, 199, 132);
pub const LEAF_TOP: C = Color::rgb(255, 224, 102);
pub const LEAF_BASE: C = Color::rgb(255, 160, 0);
/// Dark text/ink for light backgrounds.
pub const INK: C = Color::rgb(22, 40, 28);
/// Light text for dark backgrounds.
pub const PAPER: C = Color::rgb(232, 245, 233);

/// How the mark is coloured.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Scheme {
    /// Green ring and golden leaf, for light backgrounds.
    Colour,
    /// Lighter greens, for dark backgrounds.
    OnDark,
    /// One flat colour (black, white, or any brand colour).
    Mono(C),
}

/// Placement of the 100x100 mark grid: pixel origin and pixels per unit.
#[derive(Clone, Copy)]
struct Pl {
    ox: f32,
    oy: f32,
    k: f32,
}
impl Pl {
    fn x(&self, u: f32) -> f32 {
        self.ox + u * self.k
    }
    fn y(&self, u: f32) -> f32 {
        self.oy + u * self.k
    }
}

fn disc(c: &mut Canvas, x: f32, y: f32, r: f32, col: C) {
    c.circle(x.round() as i32, y.round() as i32, r.round().max(1.0) as i32, col);
}

/// Point at radius `r` from (cx, cy), `deg` degrees clockwise from 12 o'clock.
fn polar(cx: f32, cy: f32, r: f32, deg: f32) -> (f32, f32) {
    let a = deg.to_radians();
    (cx + r * a.sin(), cy - r * a.cos())
}

/// Round-capped arc stroke. Angles are clockwise degrees from 12 o'clock; `a1` may be below `a0`.
/// `col_at` is given the pixel y of each sample so colour can vary across the shape.
fn stroke_arc(c: &mut Canvas, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, t: f32, col_at: &dyn Fn(f32) -> C) {
    let len = r * (a1 - a0).abs().to_radians();
    let n = (len / (t / 8.0).max(1.0)).ceil().max(2.0) as usize;
    for i in 0..=n {
        let a = a0 + (a1 - a0) * i as f32 / n as f32;
        let (x, y) = polar(cx, cy, r, a);
        disc(c, x, y, t / 2.0, col_at(y));
    }
}

fn stroke_line(c: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, col_at: &dyn Fn(f32) -> C) {
    let len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
    let n = (len / (t / 8.0).max(1.0)).ceil().max(1.0) as usize;
    for i in 0..=n {
        let f = i as f32 / n as f32;
        let y = y0 + (y1 - y0) * f;
        disc(c, x0 + (x1 - x0) * f, y, t / 2.0, col_at(y));
    }
}

// ---- the mark ----------------------------------------------------------------------------

/// The D: a stem at x = D_X, a flat top and bottom of length D_FLAT, and a half circle of radius D_R.
const D_X: f32 = 26.5;
const D_FLAT: f32 = 14.0;
const D_R: f32 = 33.0;
const D_T: f32 = 17.0;
/// The leaf: base point, direction (clockwise degrees from 12 o'clock), length, half-width.
const LEAF_B: (f32, f32) = (38.0, 67.0);
const LEAF_DIR: f32 = 55.0;
const LEAF_LEN: f32 = 31.0;
const LEAF_W: f32 = 7.0;

fn ring_colour(s: Scheme, t: f32) -> C {
    // t: 0 at the bottom of the ring, 1 at the top
    let (deep, mid, light) = match s {
        Scheme::Colour => (GREEN_DEEP, GREEN_MID, GREEN_LIGHT),
        Scheme::OnDark => (C::rgb(56, 142, 60), C::rgb(102, 187, 106), C::rgb(174, 224, 176)),
        Scheme::Mono(m) => (m, m, m),
    };
    if t < 0.5 { deep.lerp(mid, t * 2.0) } else { mid.lerp(light, (t - 0.5) * 2.0) }
}

fn leaf_colour(s: Scheme, t: f32) -> C {
    match s {
        Scheme::Mono(m) => m,
        _ => LEAF_BASE.lerp(LEAF_TOP, t),
    }
}

fn draw_mark(c: &mut Canvas, p: Pl, s: Scheme) {
    let (top, bottom) = (p.y(50.0 - D_R - D_T / 2.0), p.y(50.0 + D_R + D_T / 2.0));
    let col = |y: f32| ring_colour(s, ((bottom - y) / (bottom - top)).clamp(0.0, 1.0));
    let t = D_T * p.k;
    let (x0, x1) = (p.x(D_X), p.x(D_X + D_FLAT));
    let (yt, yb) = (p.y(50.0 - D_R), p.y(50.0 + D_R));
    stroke_line(c, x0, yt, x0, yb, t, &col); // stem
    stroke_line(c, x0, yt, x1, yt, t, &col); // top
    stroke_line(c, x0, yb, x1, yb, t, &col); // bottom
    stroke_arc(c, x1, p.y(50.0), D_R * p.k, 0.0, 180.0, t, &col); // bowl
    // the leaf: a pointed lens whose width follows 4t(1-t)
    let (bx, by) = (p.x(LEAF_B.0), p.y(LEAF_B.1));
    let (ux, uy) = polar(0.0, 0.0, 1.0, LEAF_DIR);
    let (len, w) = (LEAF_LEN * p.k, LEAF_W * p.k);
    let (tx, ty) = (bx + ux * len, by + uy * len);
    let (x0, x1) = ((bx.min(tx) - w - 1.0).floor() as i32, (bx.max(tx) + w + 1.0).ceil() as i32);
    let (y0, y1) = ((by.min(ty) - w - 1.0).floor() as i32, (by.max(ty) + w + 1.0).ceil() as i32);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f32 + 0.5 - bx, y as f32 + 0.5 - by);
            let t = (dx * ux + dy * uy) / len;
            if !(0.0..=1.0).contains(&t) {
                continue;
            }
            let v = (-dx * uy + dy * ux).abs();
            if v <= w * 4.0 * t * (1.0 - t) {
                c.put(x, y, leaf_colour(s, t));
            }
        }
    }
}

fn render_wh(w: u32, h: u32, draw: impl Fn(&mut Canvas, f32)) -> Canvas {
    let ss = if w.max(h) >= 512 { 2 } else { 4 };
    let mut c = Canvas::new(w * ss, h * ss);
    draw(&mut c, ss as f32);
    c.downscale(ss)
}

/// The mark on a transparent square of `size` px.
pub fn mark(size: u32, s: Scheme) -> Canvas {
    render_wh(size, size, |c, ss| draw_mark(c, Pl { ox: 0.0, oy: 0.0, k: size as f32 * ss / 100.0 }, s))
}

/// The mark in white on a green rounded tile: the app-icon form (About, touch icons).
pub fn tile(size: u32) -> Canvas {
    let mut c = render_wh(size, size, |c, ss| {
        let s = size as f32 * ss;
        c.gradient_v(C::rgb(102, 187, 106), C::rgb(27, 94, 32));
        let k = s / 100.0 * 0.6;
        draw_mark(c, Pl { ox: s * 0.2, oy: s * 0.2, k }, Scheme::Mono(C::rgb(255, 255, 255)));
    });
    c.erase_outside_rrect((size as f32 * 0.225).round() as i32);
    c
}

/// Same as [`tile`] but drawn into an existing app-icon canvas on the 100-unit grid (used by the
/// About icon so that it matches the logo exactly).
pub fn draw_mark_on_grid(c: &mut Canvas, k: f32, scale: f32) {
    let off = 50.0 * (1.0 - scale);
    draw_mark(c, Pl { ox: off * k, oy: off * k, k: k * scale }, Scheme::Mono(C::rgb(245, 238, 222)));
}

/// The mark as an SVG file (vector master; matches the raster drawing).
pub fn mark_svg() -> String {
    let (ux, uy) = polar(0.0, 0.0, 1.0, LEAF_DIR);
    let (bx, by) = LEAF_B;
    let (tx, ty) = (bx + ux * LEAF_LEN, by + uy * LEAF_LEN);
    let (mx, my) = ((bx + tx) / 2.0, (by + ty) / 2.0);
    let (nx, ny) = (-uy * 2.0 * LEAF_W, ux * 2.0 * LEAF_W);
    let hex = |c: C| format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    let (top, bottom) = (50.0 - D_R - D_T / 2.0, 50.0 + D_R + D_T / 2.0);
    let (yt, yb, xr) = (50.0 - D_R, 50.0 + D_R, D_X + D_FLAT);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 100\" width=\"512\" height=\"512\">\n\
         <title>DiomedesOS</title>\n\
         <defs>\n\
         <linearGradient id=\"ring\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" y1=\"{bottom:.1}\" x2=\"0\" y2=\"{top:.1}\">\n\
         <stop offset=\"0\" stop-color=\"{d}\"/><stop offset=\"0.5\" stop-color=\"{m}\"/><stop offset=\"1\" stop-color=\"{l}\"/>\n\
         </linearGradient>\n\
         <linearGradient id=\"leaf\" gradientUnits=\"userSpaceOnUse\" x1=\"{bx:.2}\" y1=\"{by:.2}\" x2=\"{tx:.2}\" y2=\"{ty:.2}\">\n\
         <stop offset=\"0\" stop-color=\"{lb}\"/><stop offset=\"1\" stop-color=\"{lt}\"/>\n\
         </linearGradient>\n\
         </defs>\n\
         <path d=\"M {x0:.2} {yt:.2} H {xr:.2} A {r} {r} 0 0 1 {xr:.2} {yb:.2} H {x0:.2} Z\" fill=\"none\" stroke=\"url(#ring)\" stroke-width=\"{t}\" stroke-linejoin=\"round\" stroke-linecap=\"round\"/>\n\
         <path d=\"M {bx:.2} {by:.2} Q {c1x:.2} {c1y:.2} {tx:.2} {ty:.2} Q {c2x:.2} {c2y:.2} {bx:.2} {by:.2} Z\" fill=\"url(#leaf)\"/>\n\
         </svg>\n",
        d = hex(GREEN_DEEP),
        m = hex(GREEN_MID),
        l = hex(GREEN_LIGHT),
        lb = hex(LEAF_BASE),
        lt = hex(LEAF_TOP),
        x0 = D_X,
        r = D_R,
        t = D_T,
        c1x = mx + nx,
        c1y = my + ny,
        c2x = mx - nx,
        c2y = my - ny,
    )
}

// ---- the wordmark ------------------------------------------------------------------------

/// Stroke thickness of the letters, in letter units (x-height is 10).
const STROKE: f32 = 2.4;
const GAP: f32 = 3.4;
/// The wordmark's box in letter units: ascender top .. below the baseline.
const BOX_TOP: f32 = -17.4;
const BOX_H: f32 = 19.0;

enum S {
    Line(f32, f32, f32, f32),
    Arc(f32, f32, f32, f32, f32),
    Dot(f32, f32),
}

/// Strokes and advance width for a letter. Letter units: baseline y = 0, x-height 10, y grows down.
fn letter(ch: char) -> Option<(Vec<S>, f32)> {
    use S::*;
    Some(match ch {
        'c' => (vec![Arc(5.0, -5.0, 5.0, 130.0, 410.0)], 8.8),
        'o' => (vec![Arc(5.0, -5.0, 5.0, 0.0, 360.0)], 10.0),
        'a' => (vec![Arc(5.0, -5.0, 5.0, 0.0, 360.0), Line(10.0, -10.0, 10.0, 0.0)], 10.0),
        'u' => (vec![Line(0.0, -10.0, 0.0, -5.0), Arc(5.0, -5.0, 5.0, 270.0, 90.0), Line(10.0, -10.0, 10.0, 0.0)], 10.0),
        'l' => (vec![Line(0.0, -16.0, 0.0, 0.0)], 0.0),
        'i' => (vec![Line(0.0, -10.0, 0.0, 0.0), Dot(0.0, -15.2)], 0.0),
        't' => (vec![Line(3.0, -15.0, 3.0, -3.4), Arc(6.4, -3.4, 3.4, 270.0, 120.0), Line(0.0, -10.0, 9.0, -10.0)], 9.5),
        'v' => (vec![Line(0.0, -10.0, 5.0, 0.0), Line(5.0, 0.0, 10.0, -10.0)], 10.0),
        'r' => (vec![Line(0.0, -10.0, 0.0, 0.0), Arc(5.0, -5.0, 5.0, 270.0, 410.0)], 8.8),
        'D' => (vec![Line(0.0, -15.2, 0.0, 0.0), Line(0.0, -15.2, 3.0, -15.2), Arc(3.0, -7.6, 7.6, 0.0, 180.0), Line(3.0, 0.0, 0.0, 0.0)], 10.6),
        'e' => (vec![Line(0.0, -5.0, 10.0, -5.0), Arc(5.0, -5.0, 5.0, 90.0, -230.0)], 10.0),
        'm' => (vec![Line(0.0, -10.0, 0.0, 0.0), Arc(4.0, -6.0, 4.0, 270.0, 450.0), Line(8.0, -6.0, 8.0, 0.0), Arc(12.0, -6.0, 4.0, 270.0, 450.0), Line(16.0, -6.0, 16.0, 0.0)], 16.0),
        'd' => (vec![Arc(5.0, -5.0, 5.0, 0.0, 360.0), Line(10.0, -16.0, 10.0, 0.0)], 10.0),
        's' => {
            let mut v = vec![];
            let bowl = |v: &mut Vec<S>, cy: f32, from: f32, to: f32| {
                let n = 20;
                let pt = |i: i32| {
                    let t = (from + (to - from) * i as f32 / n as f32).to_radians();
                    (4.0 + 2.6 * t.cos(), cy + 2.6 * t.sin())
                };
                for i in 0..n {
                    let (a, b) = (pt(i), pt(i + 1));
                    v.push(Line(a.0, a.1, b.0, b.1));
                }
            };
            bowl(&mut v, -7.4, -30.0, -270.0);
            bowl(&mut v, -2.6, -90.0, 150.0);
            (v, 8.0)
        }
        'O' => (vec![Arc(7.6, -7.6, 7.6, 0.0, 360.0)], 15.2),
        'S' => {
            // two bowls joined at the waist, drawn as short strokes (screen angles, y grows down)
            let mut v = vec![];
            let bowl = |v: &mut Vec<S>, cy: f32, from: f32, to: f32| {
                let n = 24;
                let pt = |i: i32| {
                    let t = (from + (to - from) * i as f32 / n as f32).to_radians();
                    (5.0 + 4.0 * t.cos(), cy + 4.0 * t.sin())
                };
                for i in 0..n {
                    let (a, b) = (pt(i), pt(i + 1));
                    v.push(Line(a.0, a.1, b.0, b.1));
                }
            };
            bowl(&mut v, -11.2, -20.0, -270.0);
            bowl(&mut v, -4.0, -90.0, 160.0);
            (v, 10.0)
        }
        _ => return None,
    })
}

/// Space before `ch` when it follows `prev` (the round O tucks in after r).
fn gap(prev: Option<char>, ch: char) -> f32 {
    match (prev, ch) {
        (None, _) => 0.0,
        _ => GAP,
    }
}

fn text_units(s: &str) -> f32 {
    let (mut w, mut prev) = (0.0, None);
    for ch in s.chars() {
        w += letter(ch).map_or(0.0, |(_, lw)| lw) + gap(prev, ch);
        prev = Some(ch);
    }
    w + STROKE
}

/// Draw `s` with its baseline-left origin at pixel (x, y); `k` = pixels per letter unit.
fn draw_text(c: &mut Canvas, x: f32, y: f32, k: f32, s: &str, colour: &dyn Fn(usize) -> C) {
    let (mut pen, mut prev) = (x, None);
    for (i, ch) in s.chars().enumerate() {
        let Some((strokes, w)) = letter(ch) else { continue };
        pen += gap(prev, ch) * k;
        prev = Some(ch);
        let col = colour(i);
        let t = STROKE * k;
        for st in strokes {
            match st {
                S::Line(a, b, cc, d) => stroke_line(c, pen + a * k, y + b * k, pen + cc * k, y + d * k, t, &|_| col),
                S::Arc(cx, cy, r, a0, a1) => stroke_arc(c, pen + cx * k, y + cy * k, r * k, a0, a1, t, &|_| col),
                S::Dot(dx, dy) => disc(c, pen + dx * k, y + dy * k, t * 0.62, col),
            }
        }
        pen += w * k;
    }
}

const NAME: &str = "DiomedesOS";

/// The D and the "OS" take the accent colour.
fn name_colour(ink: C, accent: C) -> impl Fn(usize) -> C {
    move |i| if i == 0 || i >= 8 { accent } else { ink }
}

/// The "DiomedesOS" wordmark, `height` px tall including ascender room (transparent background).
pub fn wordmark(height: u32, ink: C, accent: C) -> Canvas {
    let k0 = height as f32 / BOX_H;
    let w = (text_units(NAME) * k0).ceil() as u32 + 1;
    render_wh(w, height, |c, ss| {
        let k = k0 * ss;
        draw_text(c, STROKE / 2.0 * k, -BOX_TOP * k, k, NAME, &name_colour(ink, accent));
    })
}

// ---- lockups -----------------------------------------------------------------------------

/// Mark on the left, wordmark on the right, with a little padding all round.
pub fn lockup_horizontal(mark_px: u32, s: Scheme, ink: C, accent: C) -> Canvas {
    let pad = (mark_px as f32 * 0.12).round() as u32;
    let gap = (mark_px as f32 * 0.16).round() as i32;
    let wm = wordmark((mark_px as f32 * 0.46).round() as u32, ink, accent);
    let (w, h) = (pad * 2 + mark_px + gap as u32 + wm.w, pad * 2 + mark_px);
    let mut c = Canvas::new(w, h);
    c.blit(&mark(mark_px, s), pad as i32, pad as i32);
    c.blit(&wm, (pad + mark_px) as i32 + gap, (h - wm.h) as i32 / 2);
    c
}

/// Mark above, wordmark below, centred.
pub fn lockup_stacked(mark_px: u32, s: Scheme, ink: C, accent: C) -> Canvas {
    let pad = (mark_px as f32 * 0.12).round() as u32;
    let gap = (mark_px as f32 * 0.10).round() as i32;
    let wm = wordmark((mark_px as f32 * 0.30).round() as u32, ink, accent);
    let w = wm.w.max(mark_px) + pad * 2;
    let h = pad * 2 + mark_px + gap as u32 + wm.h;
    let mut c = Canvas::new(w, h);
    c.blit(&mark(mark_px, s), (w - mark_px) as i32 / 2, pad as i32);
    c.blit(&wm, (w - wm.w) as i32 / 2, (pad + mark_px) as i32 + gap);
    c
}

/// Stacked lockup for dark backgrounds (the boot logo): transparent, light text.
pub fn boot_logo(mark_px: u32) -> Canvas {
    lockup_stacked(mark_px, Scheme::OnDark, PAPER, GREEN_LIGHT)
}

// ---- boot screen, favicons, social card, sheets -------------------------------------------

fn bg_dark(c: &mut Canvas) {
    c.gradient_v(C::rgb(6, 14, 9), C::rgb(14, 34, 20));
}

/// Boot splash: stacked logo and a progress bar (`progress` clamped to 0..=1).
pub fn boot_frame(w: u32, h: u32, progress: f32) -> Canvas {
    let mut c = Canvas::new(w, h);
    bg_dark(&mut c);
    let m = (h as f32 * 0.30) as u32;
    let logo = boot_logo(m);
    c.blit(&logo, (w as i32 - logo.w as i32) / 2, (h as f32 * 0.17) as i32);
    let scale = (h / 216).max(2) as i32;
    let (bw, bh) = ((w as f32 * 0.16) as i32, (scale * 2).max(4));
    let (bx, by) = ((w as i32 - bw) / 2, (h as f32 * 0.75) as i32);
    c.rrect(Rect::new(bx, by, bw, bh), bh / 2, C::rgba(255, 255, 255, 38));
    let fw = (bw as f32 * progress.clamp(0.0, 1.0)) as i32;
    if fw > 0 {
        c.rrect(Rect::new(bx, by, fw.max(bh), bh), bh / 2, C::rgb(102, 187, 106));
    }
    c
}

/// A favicon of `size` px: the colour mark on transparency for small sizes, the tile for large ones.
pub fn favicon(size: u32) -> Canvas {
    if size >= 128 { tile(size) } else { mark(size, Scheme::Colour) }
}

/// Wrap PNG files into one `.ico` (PNG-compressed entries, supported everywhere).
pub fn ico(pngs: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0, 0, 1, 0];
    out.extend((pngs.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * pngs.len() as u32;
    for (size, png) in pngs {
        let dim = if *size >= 256 { 0 } else { *size as u8 };
        out.extend([dim, dim, 0, 0, 1, 0, 32, 0]);
        out.extend((png.len() as u32).to_le_bytes());
        out.extend(offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in pngs {
        out.extend(png);
    }
    out
}

/// 1280x640 card for link previews: lockup, a tagline, and a huge faint mark.
pub fn social_preview() -> Canvas {
    let (w, h) = (1280u32, 640u32);
    let mut c = Canvas::new(w, h);
    bg_dark(&mut c);
    c.blit_alpha(&mark(820, Scheme::OnDark), 780, -90, 26);
    let lock = lockup_horizontal(190, Scheme::OnDark, PAPER, GREEN_LIGHT);
    c.blit(&lock, 70, 150);
    c.text(104, 420, "A friendly, Debian-based desktop.", 5, PAPER);
    c.text(104, 480, "Open source. MIT licensed.", 4, C::rgb(129, 199, 132));
    c
}

/// Contact sheet of the whole set on light and dark panels.
pub fn logo_sheet() -> Canvas {
    let (w, h) = (1600u32, 1180u32);
    let mut s = Canvas::new(w, h);
    s.fill_rect(Rect::new(0, 0, 800, 1180), C::rgb(246, 249, 246));
    s.fill_rect(Rect::new(800, 0, 800, 1180), C::rgb(12, 26, 16));
    let label = |s: &mut Canvas, x: i32, y: i32, t: &str, dark: bool| {
        s.text(x, y, t, 2, if dark { C::rgb(150, 190, 155) } else { C::rgb(90, 110, 95) });
    };
    for (i, dark) in [false, true].into_iter().enumerate() {
        let x0 = i as i32 * 800;
        let (ink, accent, scheme) = if dark { (PAPER, GREEN_LIGHT, Scheme::OnDark) } else { (INK, GREEN_DEEP, Scheme::Colour) };
        let mono = if dark { C::rgb(255, 255, 255) } else { C::rgb(0, 0, 0) };
        s.blit(&mark(300, scheme), x0 + 50, 50);
        label(&mut s, x0 + 50, 360, "MARK", dark);
        s.blit(&mark(300, Scheme::Mono(mono)), x0 + 430, 50);
        label(&mut s, x0 + 430, 360, if dark { "MARK, WHITE" } else { "MARK, BLACK" }, dark);
        s.blit(&lockup_horizontal(140, scheme, ink, accent), x0 + 30, 410);
        label(&mut s, x0 + 50, 590, "HORIZONTAL", dark);
        s.blit(&lockup_stacked(150, scheme, ink, accent), x0 + 40, 630);
        label(&mut s, x0 + 50, 1000, "STACKED", dark);
        s.blit(&wordmark(60, ink, accent), x0 + 400, 690);
        label(&mut s, x0 + 410, 770, "WORDMARK", dark);
        s.blit(&wordmark(60, mono, mono), x0 + 400, 800);
        // the small sizes strip
        let mut x = x0 + 410;
        for size in [64u32, 48, 32, 24, 16] {
            s.blit(&mark(size, scheme), x, 900);
            x += size as i32 + 22;
        }
        label(&mut s, x0 + 410, 990, "AT 64, 48, 32, 24, 16 PX", dark);
        if dark {
            s.blit(&tile(96), x0 + 410, 1030);
            s.blit(&tile(48), x0 + 530, 1054);
        } else {
            s.blit(&tile(96), x0 + 410, 1030);
            s.blit(&tile(48), x0 + 530, 1054);
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mark_is_a_d_with_a_leaf_inside() {
        let m = mark(200, Scheme::Colour);
        assert_eq!(m.get(0, 0).unwrap().a, 0, "corner is transparent");
        assert_eq!(m.get(53, 100).unwrap().a, 255, "stem of the D");
        assert_eq!(m.get(80, 34).unwrap().a, 255, "top of the D");
        assert_eq!(m.get(80, 166).unwrap().a, 255, "bottom of the D");
        assert_eq!(m.get(147, 100).unwrap().a, 255, "bowl of the D");
        assert_eq!(m.get(100, 72).unwrap().a, 0, "hollow inside the D, above the leaf");
        assert_eq!(m.get(190, 100).unwrap().a, 0, "nothing right of the bowl");
        let top = m.get(80, 34).unwrap();
        let bottom = m.get(80, 166).unwrap();
        assert!(top.luma() > bottom.luma(), "lighter at the top: {:?} vs {:?}", top, bottom);
        let gold = m.pixels_where(|p| p.a == 255 && p.r > 230 && p.g > 150 && p.b < 120);
        assert!(gold > 300, "the leaf is golden: {} px", gold);
    }

    #[test]
    fn mono_marks_use_one_colour() {
        let m = mark(120, Scheme::Mono(C::rgb(0, 0, 0)));
        let other = m.pixels_where(|p| p.a == 255 && (p.r > 0 || p.g > 0 || p.b > 0));
        assert_eq!(other, 0);
        assert!(m.pixels_where(|p| p.a == 255) > 500);
    }

    #[test]
    fn every_letter_of_the_name_exists_and_the_wordmark_is_wider_than_tall() {
        for ch in NAME.chars() {
            assert!(letter(ch).is_some(), "missing letter {}", ch);
        }
        let w = wordmark(80, INK, GREEN_DEEP);
        assert_eq!(w.h, 80);
        assert!(w.w > 80 * 7 / 2, "wordmark is a long strip: {}x{}", w.w, w.h);
        assert!(w.pixels_where(|p| p.a == 255) > 800);
        // the D takes the accent colour, the rest the ink colour
        let accent = w.pixels_where(|p| p.a == 255 && p.g > p.r + 40 && p.g > 80);
        assert!(accent > 100, "accent px {}", accent);
    }

    #[test]
    fn lockups_are_the_expected_shape() {
        let h = lockup_horizontal(100, Scheme::Colour, INK, GREEN_DEEP);
        assert!(h.w > h.h * 2, "{}x{}", h.w, h.h);
        let s = lockup_stacked(100, Scheme::Colour, INK, GREEN_DEEP);
        assert!(s.h > 100 && s.w > 100);
        assert_eq!(s.get(0, 0).unwrap().a, 0);
    }

    #[test]
    fn tile_is_a_rounded_green_square_with_a_white_mark() {
        let t = tile(256);
        assert_eq!(t.get(0, 0).unwrap().a, 0);
        let edge = t.get(128, 3).unwrap();
        assert_eq!(edge.a, 255);
        assert!(edge.g > edge.r && edge.g > edge.b);
        assert!(t.pixels_where(|p| p.r > 245 && p.g > 245 && p.b > 245) > 1500, "white mark present");
    }

    #[test]
    fn ico_has_a_valid_directory() {
        let a = favicon(16).to_png_rgba();
        let b = favicon(32).to_png_rgba();
        let (la, lb) = (a.len(), b.len());
        let f = ico(&[(16, a), (32, b)]);
        assert_eq!(&f[..6], &[0, 0, 1, 0, 2, 0]);
        assert_eq!(f[6], 16);
        assert_eq!(f[22], 32);
        assert_eq!(f.len(), 6 + 32 + la + lb);
        assert_eq!(&f[38..42], &[0x89, b'P', b'N', b'G']);
    }

    #[test]
    fn svg_matches_the_geometry() {
        let svg = mark_svg();
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("stroke-linecap=\"round\""));
        assert!(svg.contains("A 33 33 0 0 1"));
        assert_eq!(svg.matches("<path").count(), 2);
    }

    #[test]
    fn boot_frame_progress_clamps_and_grows() {
        let a = boot_frame(640, 360, -1.0);
        let b = boot_frame(640, 360, 0.5);
        let c = boot_frame(640, 360, 9.0);
        assert_eq!((a.w, a.h), (640, 360));
        let bar = |cv: &Canvas| cv.px.chunks(4).skip((cv.w * (cv.h * 3 / 4)) as usize).filter(|q| q[0] == 102 && q[1] == 187 && q[2] == 106).count();
        assert_eq!(bar(&a), 0);
        assert!(bar(&b) > 0 && bar(&c) > bar(&b));
    }

    #[test]
    fn social_card_and_sheet_have_their_sizes() {
        let s = social_preview();
        assert_eq!((s.w, s.h), (1280, 640));
        let l = logo_sheet();
        assert_eq!((l.w, l.h), (1600, 1180));
    }
}
