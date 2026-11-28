//! Software canvas: RGBA pixels, alpha blending, shapes, text.
use crate::font;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Color { r, g, b, a: 255 }
    }
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Color { r, g, b, a }
    }
    /// Perceived brightness 0..=1 (ignores alpha).
    pub fn luma(self) -> f32 {
        (0.2126 * self.r as f32 + 0.7152 * self.g as f32 + 0.0722 * self.b as f32) / 255.0
    }
    pub fn with_alpha_scaled(self, k: f32) -> Color {
        Color { a: (self.a as f32 * k.clamp(0.0, 1.0)).round() as u8, ..self }
    }
    pub fn lerp(self, o: Color, t: f32) -> Color {
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Color { r: m(self.r, o.r), g: m(self.g, o.g), b: m(self.b, o.b), a: m(self.a, o.a) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && py >= self.y && px < self.x + self.w && py < self.y + self.h
    }
}

#[derive(Clone)]
pub struct Canvas {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>, // RGBA, row-major
}

impl Canvas {
    pub fn new(w: u32, h: u32) -> Self {
        Canvas { w, h, px: vec![0; (w * h * 4) as usize] }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<Color> {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return None;
        }
        let i = ((y as u32 * self.w + x as u32) * 4) as usize;
        Some(Color::rgba(self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]))
    }

    /// Blend `c` over the pixel at (x, y); out-of-bounds is ignored.
    pub fn put(&mut self, x: i32, y: i32, c: Color) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || c.a == 0 {
            return;
        }
        let i = ((y as u32 * self.w + x as u32) * 4) as usize;
        if c.a == 255 {
            self.px[i..i + 4].copy_from_slice(&[c.r, c.g, c.b, 255]);
            return;
        }
        let a = c.a as u32;
        let mix = |s: u8, d: u8| ((s as u32 * a + d as u32 * (255 - a)) / 255) as u8;
        self.px[i] = mix(c.r, self.px[i]);
        self.px[i + 1] = mix(c.g, self.px[i + 1]);
        self.px[i + 2] = mix(c.b, self.px[i + 2]);
        self.px[i + 3] = self.px[i + 3].max(c.a);
    }

    pub fn fill(&mut self, c: Color) {
        self.fill_rect(Rect::new(0, 0, self.w as i32, self.h as i32), c);
    }

    pub fn fill_rect(&mut self, r: Rect, c: Color) {
        let (x0, y0) = (r.x.max(0), r.y.max(0));
        let (x1, y1) = ((r.x + r.w).min(self.w as i32), (r.y + r.h).min(self.h as i32));
        for y in y0..y1 {
            for x in x0..x1 {
                self.put(x, y, c);
            }
        }
    }

    pub fn rect_outline(&mut self, r: Rect, c: Color) {
        self.fill_rect(Rect::new(r.x, r.y, r.w, 1), c);
        self.fill_rect(Rect::new(r.x, r.y + r.h - 1, r.w, 1), c);
        self.fill_rect(Rect::new(r.x, r.y, 1, r.h), c);
        self.fill_rect(Rect::new(r.x + r.w - 1, r.y, 1, r.h), c);
    }

    /// Rounded rectangle; `top_only` rounds just the top corners (window title bars).
    pub fn rrect_opts(&mut self, r: Rect, rad: i32, c: Color, top_only: bool) {
        let rad = rad.min(r.w / 2).min(r.h / 2).max(0);
        for y in r.y.max(0)..(r.y + r.h).min(self.h as i32) {
            for x in r.x.max(0)..(r.x + r.w).min(self.w as i32) {
                let cov = rrect_cov(x - r.x, y - r.y, r.w, r.h, rad, top_only);
                if cov >= 1.0 {
                    self.put(x, y, c);
                } else if cov > 0.0 {
                    self.put(x, y, c.with_alpha_scaled(cov));
                }
            }
        }
    }

    pub fn rrect(&mut self, r: Rect, rad: i32, c: Color) {
        self.rrect_opts(r, rad, c, false);
    }

    pub fn circle(&mut self, cx: i32, cy: i32, rad: i32, c: Color) {
        let r = (rad as f32).max(0.5);
        let reach = rad.max(0) + 1;
        for y in -reach..=reach {
            for x in -reach..=reach {
                let cov = (r + 0.5 - ((x * x + y * y) as f32).sqrt()).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.put(cx + x, cy + y, c.with_alpha_scaled(cov));
                }
            }
        }
    }

    /// Bresenham line stamped with a round brush of diameter `thick`.
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, thick: i32, c: Color) {
        let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
        let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
        let (mut x, mut y, mut err) = (x0, y0, dx + dy);
        loop {
            self.circle(x, y, (thick / 2).max(0), c);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    pub fn gradient_v(&mut self, top: Color, bottom: Color) {
        for y in 0..self.h as i32 {
            let c = top.lerp(bottom, y as f32 / (self.h.max(2) - 1) as f32);
            self.fill_rect(Rect::new(0, y, self.w as i32, 1), c);
        }
    }

    /// Soft drop shadow made of a few translucent rounded rects.
    pub fn shadow(&mut self, r: Rect, rad: i32) {
        for i in 0..8 {
            let g = 8 - i;
            self.rrect(Rect::new(r.x - g + 2, r.y - g + 8, r.w + 2 * g - 4, r.h + 2 * g - 2), rad + g, Color::rgba(0, 0, 0, 9));
        }
    }

    pub fn text_width(s: &str, scale: i32) -> i32 {
        s.chars().count() as i32 * 6 * scale
    }

    /// Draw `s` with its top-left at (x, y); returns the x after the last glyph.
    pub fn text(&mut self, x: i32, y: i32, s: &str, scale: i32, c: Color) -> i32 {
        let mut cx = x;
        for ch in s.chars() {
            let g = font::glyph(ch);
            for (col, bits) in g.iter().enumerate() {
                for row in 0..8 {
                    if bits >> row & 1 == 1 {
                        self.fill_rect(Rect::new(cx + col as i32 * scale, y + row * scale, scale, scale), c);
                    }
                }
            }
            cx += 6 * scale;
        }
        cx
    }

    /// Pixel width of `s` as drawn (without the trailing gap).
    pub fn ink_width(s: &str, scale: i32) -> i32 {
        (Self::text_width(s, scale) - scale).max(0)
    }

    /// The largest scale, from `scale` down to 1, at which `s` fits in `max_w` pixels.
    pub fn fit_scale(s: &str, max_w: i32, scale: i32) -> i32 {
        let mut k = scale.max(1);
        while k > 1 && Self::ink_width(s, k) > max_w {
            k -= 1;
        }
        k
    }

    /// `s` shortened with ".." so that it fits `max_w` pixels at `scale` (unchanged if it fits).
    pub fn ellipsize(s: &str, max_w: i32, scale: i32) -> String {
        if Self::ink_width(s, scale) <= max_w {
            return s.to_string();
        }
        let n = ((max_w + scale) / (6 * scale)).max(3) as usize;
        s.chars().take(n - 2).chain("..".chars()).collect()
    }

    /// Draw `s` so it is never cut off: smaller if it does not fit in `max_w` pixels, and only if
    /// it still does not fit at scale 1, shortened with "..". Smaller text stays vertically
    /// centred on where full-size text would have been. Returns the x after the last glyph.
    pub fn text_fit(&mut self, x: i32, y: i32, s: &str, scale: i32, c: Color, max_w: i32) -> i32 {
        let k = Self::fit_scale(s, max_w, scale);
        let shown = Self::ellipsize(s, max_w, k);
        self.text(x, y + (7 * scale - 7 * k) / 2, &shown, k, c)
    }

    /// Like `text_center`, but fitted into the rectangle (minus `pad` on each side).
    pub fn text_center_fit(&mut self, r: Rect, s: &str, scale: i32, c: Color, pad: i32) {
        let k = Self::fit_scale(s, r.w - 2 * pad, scale);
        let shown = Self::ellipsize(s, r.w - 2 * pad, k);
        self.text_center(r, &shown, k, c);
    }

    /// Break `s` into lines that each fit `max_w` pixels at `scale` (words stay whole unless
    /// a single word is too long, which is then cut).
    pub fn wrap(s: &str, max_w: i32, scale: i32) -> Vec<String> {
        let per = ((max_w + scale) / (6 * scale)).max(1) as usize;
        let mut lines: Vec<String> = vec![];
        let mut cur = String::new();
        for word in s.split_whitespace() {
            let mut word = word.to_string();
            while word.chars().count() > per {
                if !cur.is_empty() {
                    lines.push(std::mem::take(&mut cur));
                }
                lines.push(word.chars().take(per).collect());
                word = word.chars().skip(per).collect();
            }
            let need = cur.chars().count() + usize::from(!cur.is_empty()) + word.chars().count();
            if need > per && !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
            }
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(&word);
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        lines
    }

    /// Draw wrapped text; returns the y below the last line. `line_h` is the row spacing.
    pub fn text_wrapped(&mut self, x: i32, y: i32, s: &str, scale: i32, c: Color, max_w: i32, line_h: i32) -> i32 {
        let mut yy = y;
        for l in Self::wrap(s, max_w, scale) {
            self.text(x, yy, &l, scale, c);
            yy += line_h;
        }
        yy
    }

    pub fn text_center(&mut self, r: Rect, s: &str, scale: i32, c: Color) {
        let w = Self::text_width(s, scale) - scale; // trailing gap
        self.text(r.x + (r.w - w) / 2, r.y + (r.h - 7 * scale) / 2, s, scale, c);
    }

    /// Like `blit`, with the whole source faded by `alpha` (0 = invisible, 255 = unchanged).
    pub fn blit_alpha(&mut self, src: &Canvas, x: i32, y: i32, alpha: u8) {
        if alpha == 0 {
            return;
        }
        for sy in 0..src.h as i32 {
            if y + sy < 0 || y + sy >= self.h as i32 {
                continue;
            }
            for sx in 0..src.w as i32 {
                if let Some(mut c) = src.get(sx, sy) {
                    c.a = ((c.a as u32 * alpha as u32) / 255) as u8;
                    self.put(x + sx, y + sy, c);
                }
            }
        }
    }

    /// Bilinear resample to `nw` x `nh` (alpha-aware, so soft edges stay clean).
    pub fn scaled(&self, nw: u32, nh: u32) -> Canvas {
        let mut out = Canvas::new(nw, nh);
        if self.w == 0 || self.h == 0 || nw == 0 || nh == 0 {
            return out;
        }
        let (kx, ky) = (self.w as f32 / nw as f32, self.h as f32 / nh as f32);
        let at = |x: u32, y: u32| -> [f32; 4] {
            let i = ((y * self.w + x) * 4) as usize;
            let a = self.px[i + 3] as f32;
            [self.px[i] as f32 * a, self.px[i + 1] as f32 * a, self.px[i + 2] as f32 * a, a]
        };
        for y in 0..nh {
            let fy = ((y as f32 + 0.5) * ky - 0.5).clamp(0.0, (self.h - 1) as f32);
            let (y0, ty) = (fy.floor() as u32, fy - fy.floor());
            let y1 = (y0 + 1).min(self.h - 1);
            for x in 0..nw {
                let fx = ((x as f32 + 0.5) * kx - 0.5).clamp(0.0, (self.w - 1) as f32);
                let (x0, tx) = (fx.floor() as u32, fx - fx.floor());
                let x1 = (x0 + 1).min(self.w - 1);
                let (p00, p10, p01, p11) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
                let mut v = [0f32; 4];
                for k in 0..4 {
                    let top = p00[k] + (p10[k] - p00[k]) * tx;
                    let bot = p01[k] + (p11[k] - p01[k]) * tx;
                    v[k] = top + (bot - top) * ty;
                }
                if v[3] > 0.0 {
                    let o = ((y * nw + x) * 4) as usize;
                    out.px[o] = (v[0] / v[3]).round().min(255.0) as u8;
                    out.px[o + 1] = (v[1] / v[3]).round().min(255.0) as u8;
                    out.px[o + 2] = (v[2] / v[3]).round().min(255.0) as u8;
                    out.px[o + 3] = v[3].round().min(255.0) as u8;
                }
            }
        }
        out
    }

    pub fn blit(&mut self, src: &Canvas, x: i32, y: i32) {
        for sy in 0..src.h as i32 {
            for sx in 0..src.w as i32 {
                if let Some(c) = src.get(sx, sy) {
                    self.put(x + sx, y + sy, c);
                }
            }
        }
    }

    /// Filled ellipse with radii (rx, ry), rotated by `angle` radians.
    pub fn ellipse(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, angle: f32, c: Color) {
        let (rx, ry) = (rx.max(1) as f32, ry.max(1) as f32);
        let r = rx.max(ry).ceil() as i32;
        let (s, co) = (angle.sin(), angle.cos());
        for y in -r..=r {
            for x in -r..=r {
                let (fx, fy) = (x as f32, y as f32);
                let (u, v) = (fx * co + fy * s, -fx * s + fy * co);
                if (u / rx).powi(2) + (v / ry).powi(2) <= 1.0 {
                    self.put(cx + x, cy + y, c);
                }
            }
        }
    }

    /// Make a disc fully transparent (cut-outs).
    pub fn erase_circle(&mut self, cx: i32, cy: i32, rad: i32) {
        for y in -rad..=rad {
            for x in -rad..=rad {
                let (px, py) = (cx + x, cy + y);
                if x * x + y * y <= rad * rad && px >= 0 && py >= 0 && px < self.w as i32 && py < self.h as i32 {
                    let i = ((py as u32 * self.w + px as u32) * 4) as usize;
                    self.px[i..i + 4].copy_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
    }

    /// Fade out everything outside a rounded rectangle covering the canvas (anti-aliased).
    pub fn erase_outside_rrect(&mut self, rad: i32) {
        let (w, h) = (self.w as i32, self.h as i32);
        for y in 0..h {
            for x in 0..w {
                let cov = rrect_cov(x, y, w, h, rad, false);
                if cov < 1.0 {
                    let i = ((y as u32 * self.w + x as u32) * 4) as usize;
                    if cov <= 0.0 {
                        self.px[i..i + 4].copy_from_slice(&[0, 0, 0, 0]);
                    } else {
                        self.px[i + 3] = (self.px[i + 3] as f32 * cov) as u8;
                    }
                }
            }
        }
    }

    /// One-pixel anti-aliased outline of a rounded rectangle.
    pub fn rrect_stroke(&mut self, r: Rect, rad: i32, c: Color) {
        for y in r.y.max(0)..(r.y + r.h).min(self.h as i32) {
            for x in r.x.max(0)..(r.x + r.w).min(self.w as i32) {
                let (lx, ly) = (x - r.x, y - r.y);
                let (dx, dy) = (lx.min(r.w - 1 - lx), ly.min(r.h - 1 - ly));
                if dx >= 2 && dy >= 2 && !(dx < rad + 2 && dy < rad + 2) {
                    continue; // interior, far from any edge
                }
                let outer = rrect_cov(lx, ly, r.w, r.h, rad, false);
                let inner = rrect_cov(lx - 1, ly - 1, r.w - 2, r.h - 2, rad - 1, false);
                let a = (outer - inner).clamp(0.0, 1.0);
                if a > 0.0 {
                    self.put(x, y, c.with_alpha_scaled(a));
                }
            }
        }
    }

    /// Box-filter downscale by an integer factor (alpha-weighted), used for anti-aliasing.
    pub fn downscale(&self, f: u32) -> Canvas {
        let (nw, nh) = (self.w / f, self.h / f);
        let mut out = Canvas::new(nw, nh);
        for y in 0..nh {
            for x in 0..nw {
                let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
                for dy in 0..f {
                    for dx in 0..f {
                        let i = (((y * f + dy) * self.w + x * f + dx) * 4) as usize;
                        let al = self.px[i + 3] as u32;
                        r += self.px[i] as u32 * al;
                        g += self.px[i + 1] as u32 * al;
                        b += self.px[i + 2] as u32 * al;
                        a += al;
                    }
                }
                if a > 0 {
                    let o = ((y * nw + x) * 4) as usize;
                    out.px[o] = (r / a) as u8;
                    out.px[o + 1] = (g / a) as u8;
                    out.px[o + 2] = (b / a) as u8;
                    out.px[o + 3] = (a / (f * f)) as u8;
                }
            }
        }
        out
    }

    /// Count pixels (with any opacity) matching `f`; handy in tests.
    pub fn pixels_where(&self, f: impl Fn(Color) -> bool) -> usize {
        self.px.chunks(4).filter(|p| p[3] > 0 && f(Color::rgba(p[0], p[1], p[2], p[3]))).count()
    }

    /// Nearest-neighbour resample to a `size` x `size` square.
    pub fn resized_nearest(&self, size: u32) -> Canvas {
        let mut out = Canvas::new(size, size);
        if self.w == 0 || self.h == 0 {
            return out;
        }
        for y in 0..size {
            for x in 0..size {
                let (sx, sy) = ((x * self.w / size).min(self.w - 1), (y * self.h / size).min(self.h - 1));
                let (i, o) = (((sy * self.w + sx) * 4) as usize, ((y * size + x) * 4) as usize);
                out.px[o..o + 4].copy_from_slice(&self.px[i..i + 4]);
            }
        }
        out
    }

    /// Separable box blur of radius `r` on the colour channels (alpha is kept). Edges clamp.
    pub fn blurred(&self, r: i32) -> Canvas {
        let pass = |src: &Canvas, horizontal: bool| -> Canvas {
            let mut out = src.clone();
            let (len, lines) = if horizontal { (src.w as usize, src.h as usize) } else { (src.h as usize, src.w as usize) };
            let idx = |line: usize, i: usize| -> usize {
                (if horizontal { line * src.w as usize + i } else { i * src.w as usize + line }) * 4
            };
            let mut prefix = vec![[0u32; 3]; len + 1];
            for line in 0..lines {
                for i in 0..len {
                    let o = idx(line, i);
                    for c in 0..3 {
                        prefix[i + 1][c] = prefix[i][c] + src.px[o + c] as u32;
                    }
                }
                for i in 0..len {
                    let (a, b) = ((i as i32 - r).max(0) as usize, ((i as i32 + r) as usize).min(len - 1));
                    let n = (b - a + 1) as u32;
                    let o = idx(line, i);
                    for c in 0..3 {
                        out.px[o + c] = ((prefix[b + 1][c] - prefix[a][c]) / n) as u8;
                    }
                }
            }
            out
        };
        if self.w == 0 || self.h == 0 || r <= 0 {
            return self.clone();
        }
        pass(&pass(self, true), false)
    }

    pub fn to_png(&self) -> Vec<u8> {
        crate::png::encode(self.w, self.h, &self.px)
    }

    /// PNG that keeps the alpha channel (for icons and logos).
    pub fn to_png_rgba(&self) -> Vec<u8> {
        crate::png::encode_rgba(self.w, self.h, &self.px)
    }
}

/// Coverage (0..=1) of pixel (lx, ly) by a `w` x `h` rounded rectangle with corner radius `rad`.
/// Only the corner arcs are soft; straight edges are fully covered.
fn rrect_cov(lx: i32, ly: i32, w: i32, h: i32, rad: i32, top_only: bool) -> f32 {
    if lx < 0 || ly < 0 || lx >= w || ly >= h {
        return 0.0;
    }
    let rad = rad.max(0).min(w / 2).min(h / 2);
    let cx = if lx < rad {
        rad
    } else if lx >= w - rad {
        w - rad - 1
    } else {
        return 1.0;
    };
    let cy = if ly < rad {
        rad
    } else if !top_only && ly >= h - rad {
        h - rad - 1
    } else {
        return 1.0;
    };
    let d = (((lx - cx).pow(2) + (ly - cy).pow(2)) as f32).sqrt();
    (rad as f32 + 0.5 - d).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn text_is_fitted_or_wrapped_never_cut_off() {
        assert_eq!(Canvas::fit_scale("Hello", 100, 2), 2); // 5*12-2 = 58 fits
        assert_eq!(Canvas::fit_scale("Accent from wallpaper", 150, 2), 1); // 21*6-1 = 125 fits at 1
        assert_eq!(Canvas::fit_scale("a very very very long label indeed", 40, 3), 1);
        assert_eq!(Canvas::ellipsize("short", 100, 2), "short");
        let e = Canvas::ellipsize("a very very very long label indeed", 60, 1);
        assert!(e.ends_with("..") && Canvas::ink_width(&e, 1) <= 60, "{}", e);
        let lines = Canvas::wrap("Ctrl+Shift+Left/Right to snap, Up to maximize, Down to restore", 300, 2);
        assert!(lines.len() >= 2);
        assert!(lines.iter().all(|l| Canvas::ink_width(l, 2) <= 300), "{:?}", lines);
        assert_eq!(lines.join(" "), "Ctrl+Shift+Left/Right to snap, Up to maximize, Down to restore");
        let long = Canvas::wrap("supercalifragilisticexpialidocious", 100, 2);
        assert!(long.len() > 1 && long.iter().all(|l| Canvas::ink_width(l, 2) <= 100));
        // drawing fitted text stays inside the given width
        let mut c = Canvas::new(200, 40);
        c.fill(Color::rgb(255, 255, 255));
        let end = c.text_fit(10, 10, "Do not disturb right now please", 2, Color::rgb(0, 0, 0), 120);
        assert!(end <= 10 + 120 + 6, "end {}", end);
        for y in 0..40 {
            for x in 131..200 {
                assert_eq!(c.get(x, y).unwrap().r, 255, "ink outside the box at {},{}", x, y);
            }
        }
    }

    use super::*;
    #[test]
    fn blend_and_clip() {
        let mut c = Canvas::new(4, 4);
        c.fill(Color::rgb(0, 0, 0));
        c.put(1, 1, Color::rgba(255, 255, 255, 128));
        assert_eq!(c.get(1, 1).unwrap().r, 128);
        c.put(-5, 99, Color::rgb(1, 2, 3)); // must not panic
        assert!(c.get(9, 9).is_none());
    }
    #[test]
    fn downscale_averages_and_keeps_alpha() {
        let mut c = Canvas::new(2, 2);
        c.put(0, 0, Color::rgb(255, 255, 255));
        c.put(1, 0, Color::rgb(0, 0, 0));
        let d = c.downscale(2);
        assert_eq!((d.w, d.h), (1, 1));
        assert_eq!(d.get(0, 0), Some(Color::rgba(127, 127, 127, 127))); // half transparent: 2 of 4 px set
    }
    #[test]
    fn blur_spreads_and_preserves_flat_areas() {
        let mut c = Canvas::new(9, 9);
        c.fill(Color::rgb(0, 0, 0));
        c.put(4, 4, Color::rgb(255, 255, 255));
        let b = c.blurred(1);
        assert_eq!(b.get(4, 4).unwrap().r, 255 / 9); // 3x3 box of one white pixel
        assert_eq!(b.get(3, 4).unwrap().r, 255 / 9);
        assert_eq!(b.get(0, 0).unwrap().r, 0);
        let mut flat = Canvas::new(5, 3);
        flat.fill(Color::rgb(7, 8, 9));
        assert_eq!(flat.blurred(4).px, flat.px); // edge clamping keeps flat colour flat
        assert_eq!(Canvas::new(0, 0).blurred(3).w, 0);
    }
    #[test]
    fn rounded_corners_and_circles_are_anti_aliased() {
        let mut c = Canvas::new(40, 40);
        c.rrect(Rect::new(0, 0, 40, 40), 16, Color::rgb(255, 255, 255));
        assert_eq!(c.get(20, 20).unwrap().a, 255);
        assert_eq!(c.get(0, 0).unwrap().a, 0, "far corner is empty");
        let edge: Vec<u8> = (0..16).map(|i| c.get(i, 15 - i).unwrap().a).collect();
        assert!(edge.iter().any(|&a| a > 0 && a < 255), "soft edge pixels exist: {:?}", edge);
        let mut d = Canvas::new(21, 21);
        d.circle(10, 10, 6, Color::rgb(255, 0, 0));
        assert_eq!(d.get(10, 10).unwrap().a, 255);
        assert!(d.get(16, 10).unwrap().a > 0 && d.get(18, 10).unwrap().a == 0);
        let mut one = Canvas::new(3, 3);
        one.circle(1, 1, 0, Color::rgb(0, 0, 255)); // radius 0 still draws one solid pixel
        assert_eq!(one.get(1, 1).unwrap().a, 255);
        assert_eq!(one.get(0, 1).unwrap().a, 0);
    }

    #[test]
    fn straight_edges_are_fully_opaque_and_only_corners_are_soft() {
        let mut c = Canvas::new(40, 30);
        c.rrect(Rect::new(0, 0, 40, 30), 10, Color::rgb(9, 9, 9));
        for (x, y) in [(20, 0), (0, 15), (39, 15), (20, 29), (10, 0), (29, 29)] {
            assert_eq!(c.get(x, y).unwrap().a, 255, "edge pixel ({}, {})", x, y);
        }
        let mut t = Canvas::new(40, 30);
        t.rrect_opts(Rect::new(0, 0, 40, 30), 10, Color::rgb(9, 9, 9), true);
        assert_eq!(t.get(0, 29).unwrap().a, 255, "bottom corners stay square when top_only");
        assert_eq!(t.get(39, 29).unwrap().a, 255);
        assert_eq!(t.get(0, 0).unwrap().a, 0, "top corner is rounded");
        let mut m = Canvas::new(40, 30);
        m.fill(Color::rgb(1, 2, 3));
        m.erase_outside_rrect(10);
        assert_eq!(m.get(20, 0).unwrap().a, 255, "mask keeps straight edges");
        assert_eq!(m.get(0, 0).unwrap().a, 0);
    }

    #[test]
    fn stroke_is_a_thin_ring() {
        let mut c = Canvas::new(30, 20);
        c.rrect_stroke(Rect::new(0, 0, 30, 20), 8, Color::rgb(255, 0, 0));
        assert!(c.get(15, 0).unwrap().a > 200, "top edge");
        assert!(c.get(0, 10).unwrap().a > 200, "left edge");
        assert_eq!(c.get(15, 10).unwrap().a, 0, "interior is untouched");
        assert_eq!(c.get(15, 2).unwrap().a, 0, "only one pixel thick");
        assert_eq!(c.get(0, 0).unwrap().a, 0, "outside the rounded corner");
        let on = (0..8).filter(|&i| c.get(i, 7 - i).unwrap().a > 0).count();
        assert!(on >= 2, "the corner arc is drawn");
    }

    #[test]
    fn scaling_and_fading() {
        let mut c = Canvas::new(2, 2);
        c.fill(Color::rgb(200, 100, 50));
        let big = c.scaled(8, 6);
        assert_eq!((big.w, big.h), (8, 6));
        assert!(big.px.chunks(4).all(|p| p == [200, 100, 50, 255]), "flat colour stays flat");
        let mut g = Canvas::new(2, 1);
        g.put(0, 0, Color::rgb(0, 0, 0));
        g.put(1, 0, Color::rgb(255, 255, 255));
        let wide = g.scaled(8, 1);
        let r: Vec<u8> = (0..8).map(|x| wide.get(x, 0).unwrap().r).collect();
        assert!(r.windows(2).all(|w| w[0] <= w[1]) && r[0] < 40 && r[7] > 215, "smooth ramp: {:?}", r);
        let mut t = Canvas::new(4, 4);
        t.fill(Color::rgb(0, 0, 0));
        let mut dst = Canvas::new(4, 4);
        dst.fill(Color::rgb(255, 255, 255));
        dst.blit_alpha(&t, 0, 0, 128);
        assert!((dst.get(1, 1).unwrap().r as i32 - 127).abs() <= 2);
        dst.blit_alpha(&t, 0, 0, 0);
        assert_eq!(Canvas::new(0, 0).scaled(4, 4).w, 4, "empty source gives an empty canvas, not a panic");
    }

    #[test]
    fn erase_and_ellipse() {
        let mut c = Canvas::new(21, 21);
        c.fill(Color::rgb(9, 9, 9));
        c.erase_circle(10, 10, 3);
        assert_eq!(c.get(10, 10).unwrap().a, 0);
        assert_eq!(c.get(0, 0).unwrap().a, 255);
        c.erase_outside_rrect(6);
        assert_eq!(c.get(0, 0).unwrap().a, 0); // corner cut
        assert_eq!(c.get(10, 2).unwrap().a, 255);
        let mut e = Canvas::new(30, 30);
        e.ellipse(15, 15, 10, 3, 0.0, Color::rgb(1, 1, 1));
        assert!(e.get(23, 15).unwrap().a == 255 && e.get(15, 23).unwrap().a == 0);
    }
    #[test]
    fn text_draws_pixels() {
        let mut c = Canvas::new(40, 16);
        let end = c.text(1, 1, "Hi", 1, Color::rgb(255, 255, 255));
        assert_eq!(end, 13);
        assert!(c.px.iter().any(|&p| p == 255));
    }
}
