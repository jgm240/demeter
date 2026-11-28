//! Desktop wallpapers. "meadow" is a flat gradient; the others are small 3D scenes rendered
//! with a software ray-marcher (signed distance fields, soft shadows, ambient occlusion,
//! reflections). They follow the theme: accent colour and light/dark mode. Rendering is
//! parallel and happens once per (name, size, theme); callers cache the result.
use crate::canvas::{Canvas, Color};
use crate::theme;
use std::ops::{Add, Mul, Neg, Sub};

/// All wallpaper ids, in the order Settings shows them.
pub fn names() -> Vec<&'static str> {
    vec!["meadow", "daybreak", "orbs", "rings", "dunes", "blocks"]
}

pub fn label(name: &str) -> &'static str {
    match name {
        "meadow" => "Meadow",
        "daybreak" => "Daybreak",
        "orbs" => "Orbs",
        "rings" => "Rings",
        "dunes" => "Dunes",
        "blocks" => "Blocks",
        _ => "Wallpaper",
    }
}

/// Render wallpaper `name` at `w` x `h` using the current theme. Unknown names give "meadow".
pub fn render(name: &str, w: u32, h: u32) -> Canvas {
    let (w, h) = (w.max(1), h.max(1));
    if name == "daybreak" {
        return crate::daybreak::render(w, h, crate::localtime::hour_f(&crate::localtime::now()), theme::accent());
    }
    let pal = Pal::current();
    // Large wallpapers are rendered at reduced resolution and smoothed up: they are soft anyway.
    let k = (((w as f32 * h as f32) / 600_000.0).sqrt().ceil() as u32).max(1);
    let (rw, rh) = ((w / k).max(1), (h / k).max(1));
    let small = match name {
        "orbs" => scene(rw, rh, move |u, v| orbs(&pal, u, v)),
        "rings" => scene(rw, rh, move |u, v| rings(&pal, u, v)),
        "dunes" => scene(rw, rh, move |u, v| dunes(&pal, u, v)),
        "blocks" => scene(rw, rh, move |u, v| blocks(&pal, u, v)),
        _ => return meadow(w, h),
    };
    if (rw, rh) == (w, h) { small } else { small.scaled(w, h) }
}

/// A colour that represents the picture: the most common vivid hue, kept readable as an accent.
pub fn dominant_accent(img: &Canvas) -> Color {
    const B: usize = 24;
    let (mut wt, mut r, mut g, mut b) = ([0f32; B], [0f32; B], [0f32; B], [0f32; B]);
    let step = ((img.w * img.h) / 6000).max(1) as usize;
    for p in img.px.chunks(4).step_by(step) {
        let (pr, pg, pb) = (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
        let (mx, mn) = (pr.max(pg).max(pb), pr.min(pg).min(pb));
        let sat = if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
        let wgt = sat * sat * mx;
        if wgt < 0.02 {
            continue;
        }
        let d = mx - mn;
        let hue = if d == 0.0 { 0.0 } else if mx == pr { ((pg - pb) / d).rem_euclid(6.0) } else if mx == pg { (pb - pr) / d + 2.0 } else { (pr - pg) / d + 4.0 };
        let i = ((hue / 6.0 * B as f32) as usize).min(B - 1);
        wt[i] += wgt;
        r[i] += pr * wgt;
        g[i] += pg * wgt;
        b[i] += pb * wgt;
    }
    let best = (0..B).max_by(|&a, &c| wt[a].partial_cmp(&wt[c]).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(0);
    if wt[best] <= 0.0 {
        return Color::rgb(76, 175, 80); // a grey picture: keep the default green
    }
    let (cr, cg, cb) = (r[best] / wt[best], g[best] / wt[best], b[best] / wt[best]);
    // make it vivid but not blinding: lift the brightness into a readable range
    let mx = cr.max(cg).max(cb).max(0.001);
    let k = (0.78 / mx).clamp(0.6, 1.8);
    let f = |v: f32| ((v * k).clamp(0.0, 1.0) * 255.0) as u8;
    Color::rgb(f(cr), f(cg), f(cb))
}

/// The default: a soft accent-coloured gradient with two translucent discs.
fn meadow(w: u32, h: u32) -> Canvas {
    let mut c = Canvas::new(w, h);
    let a = theme::accent();
    let (black, white) = (Color::rgb(0, 0, 0), Color::rgb(255, 255, 255));
    let (top, bot) = if theme::dark() { (a.lerp(black, 0.84), a.lerp(black, 0.58)) } else { (a.lerp(black, 0.55), a.lerp(white, 0.45)) };
    c.gradient_v(top, bot);
    c.circle(w as i32 * 3 / 4, h as i32 / 3, (h as i32 * 220 / 800).max(8), Color::rgba(255, 255, 255, 14));
    c.circle(w as i32 / 4, h as i32 * 2 / 3, (h as i32 * 300 / 800).max(8), Color::rgba(255, 255, 255, 10));
    c
}

// ---- tiny vector maths --------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct V {
    x: f32,
    y: f32,
    z: f32,
}
const fn v(x: f32, y: f32, z: f32) -> V {
    V { x, y, z }
}
impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        v(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        v(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f32> for V {
    type Output = V;
    fn mul(self, k: f32) -> V {
        v(self.x * k, self.y * k, self.z * k)
    }
}
impl Mul<V> for V {
    type Output = V;
    fn mul(self, o: V) -> V {
        v(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}
impl Neg for V {
    type Output = V;
    fn neg(self) -> V {
        v(-self.x, -self.y, -self.z)
    }
}
impl V {
    fn dot(self, o: V) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    fn norm(self) -> V {
        self * (1.0 / self.len().max(1e-9))
    }
    fn cross(self, o: V) -> V {
        v(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    fn mix(self, o: V, t: f32) -> V {
        self + (o - self) * t
    }
}
fn reflect(i: V, n: V) -> V {
    i - n * (2.0 * n.dot(i))
}
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn hash(x: f32, y: f32) -> f32 {
    let h = (x * 127.1 + y * 311.7).sin() * 43758.547;
    h - h.floor()
}
fn vnoise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (a, b, c, d) = (hash(ix, iy), hash(ix + 1.0, iy), hash(ix, iy + 1.0), hash(ix + 1.0, iy + 1.0));
    let top = a + (b - a) * ux;
    let bot = c + (d - c) * ux;
    top + (bot - top) * uy
}
fn fbm(mut x: f32, mut y: f32, octaves: u32) -> f32 {
    let (mut sum, mut amp) = (0.0, 0.5);
    for _ in 0..octaves {
        sum += amp * vnoise(x, y);
        x = x * 2.03 + 11.7;
        y = y * 2.03 + 3.1;
        amp *= 0.5;
    }
    sum
}
fn rot_x(p: V, a: f32) -> V {
    let (s, c) = a.sin_cos();
    v(p.x, c * p.y - s * p.z, s * p.y + c * p.z)
}
fn rot_y(p: V, a: f32) -> V {
    let (s, c) = a.sin_cos();
    v(c * p.x + s * p.z, p.y, -s * p.x + c * p.z)
}
fn rot_z(p: V, a: f32) -> V {
    let (s, c) = a.sin_cos();
    v(c * p.x - s * p.y, s * p.x + c * p.y, p.z)
}

// ---- palette -----------------------------------------------------------------------------

fn color_v(c: Color) -> V {
    v(c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0)
}

fn shift_hue(c: V, deg: f32) -> V {
    let (mx, mn) = (c.x.max(c.y).max(c.z), c.x.min(c.y).min(c.z));
    let d = mx - mn;
    let mut h = if d == 0.0 {
        0.0
    } else if mx == c.x {
        60.0 * (((c.y - c.z) / d).rem_euclid(6.0))
    } else if mx == c.y {
        60.0 * ((c.z - c.x) / d + 2.0)
    } else {
        60.0 * ((c.x - c.y) / d + 4.0)
    };
    h = (h + deg).rem_euclid(360.0);
    let (s, val) = (if mx == 0.0 { 0.0 } else { d / mx }, mx);
    let (cc, x) = (val * s, val * s * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs()));
    let m = val - cc;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (cc, x, 0.0),
        1 => (x, cc, 0.0),
        2 => (0.0, cc, x),
        3 => (0.0, x, cc),
        4 => (x, 0.0, cc),
        _ => (cc, 0.0, x),
    };
    v(r + m, g + m, b + m)
}

#[derive(Clone, Copy)]
struct Pal {
    dark: bool,
    acc: V,
    acc2: V,
    acc3: V,
    top: V,
    bot: V,
}

impl Pal {
    fn current() -> Pal {
        let acc = color_v(theme::accent());
        let dark = theme::dark();
        let (top, bot) = if dark {
            (v(0.025, 0.035, 0.08) + acc * 0.07, v(0.06, 0.08, 0.16) + acc * 0.16)
        } else {
            (v(0.80, 0.86, 0.95).mix(acc, 0.30), v(0.97, 0.97, 0.96).mix(acc, 0.12))
        };
        Pal { dark, acc, acc2: shift_hue(acc, 38.0), acc3: shift_hue(acc, -38.0), top, bot }
    }
    fn sky(&self, rd: V) -> V {
        let t = (rd.y * 0.5 + 0.5).clamp(0.0, 1.0);
        self.bot.mix(self.top, t.powf(0.7))
    }
}

// ---- the renderer --------------------------------------------------------------------------

fn tone(c: V) -> [f32; 3] {
    // palette values are display-referred already, so no gamma: just a soft shoulder and a little contrast
    let f = |x: f32| {
        let x = x.clamp(0.0, 1.4);
        let x = if x > 0.8 { 0.8 + (1.0 - 0.8) * (1.0 - (-(x - 0.8) / 0.2 * 1.0).exp()) } else { x };
        let s = x * x * (3.0 - 2.0 * x);
        x + (s - x) * 0.35
    };
    [f(c.x), f(c.y), f(c.z)]
}

/// Render `shade(u, v)` for every pixel, with u in [-aspect, aspect] and v in [-1, 1] (up).
fn scene(w: u32, h: u32, shade: impl Fn(f32, f32) -> V + Sync) -> Canvas {
    let mut c = Canvas::new(w, h);
    let aspect = w as f32 / h as f32;
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).clamp(1, 8).min(h as usize);
    let rows_per = (h as usize + threads - 1) / threads;
    std::thread::scope(|s| {
        for (ti, chunk) in c.px.chunks_mut(rows_per * w as usize * 4).enumerate() {
            let shade = &shade;
            s.spawn(move || {
                for (ri, row) in chunk.chunks_mut(w as usize * 4).enumerate() {
                    let y = ti * rows_per + ri;
                    for x in 0..w as usize {
                        let u = ((x as f32 + 0.5) / w as f32 * 2.0 - 1.0) * aspect;
                        let vv = -((y as f32 + 0.5) / h as f32 * 2.0 - 1.0);
                        let [r, g, b] = tone(shade(u, vv));
                        let dither = (hash(x as f32, y as f32) - 0.5) / 255.0; // hides banding in smooth gradients
                        let q = |t: f32| ((t + dither).clamp(0.0, 1.0) * 255.0).round() as u8;
                        row[x * 4..x * 4 + 4].copy_from_slice(&[q(r), q(g), q(b), 255]);
                    }
                }
            });
        }
    });
    c
}

fn camera(ro: V, target: V, fov: f32, u: f32, vv: f32) -> V {
    let f = (target - ro).norm();
    let r = f.cross(v(0.0, 1.0, 0.0)).norm();
    let up = r.cross(f);
    (f + r * (u * fov) + up * (vv * fov)).norm()
}

type Map<'a> = &'a dyn Fn(V) -> (f32, u8);

fn march(ro: V, rd: V, map: Map, tmax: f32, steps: u32) -> Option<(f32, u8)> {
    let mut t = 0.02;
    for _ in 0..steps {
        let (d, id) = map(ro + rd * t);
        if d < 0.0007 * t {
            return Some((t, id));
        }
        t += d;
        if t > tmax {
            break;
        }
    }
    None
}

fn normal(p: V, map: Map) -> V {
    let e = 0.0012;
    let d = |dx: f32, dy: f32, dz: f32| map(p + v(dx, dy, dz)).0;
    v(d(e, 0.0, 0.0) - d(-e, 0.0, 0.0), d(0.0, e, 0.0) - d(0.0, -e, 0.0), d(0.0, 0.0, e) - d(0.0, 0.0, -e)).norm()
}

fn soft_shadow(ro: V, rd: V, map: Map, k: f32) -> f32 {
    let (mut res, mut t) = (1.0f32, 0.03);
    for _ in 0..20 {
        let d = map(ro + rd * t).0;
        res = res.min(k * d / t);
        t += d.clamp(0.03, 0.6);
        if res < 0.01 || t > 12.0 {
            break;
        }
    }
    res.clamp(0.0, 1.0)
}

fn ambient_occlusion(p: V, n: V, map: Map) -> f32 {
    let (mut occ, mut sca) = (0.0, 1.0);
    for i in 1..=3 {
        let h = 0.06 + 0.14 * i as f32;
        occ += (h - map(p + n * h).0).max(0.0) * sca;
        sca *= 0.65;
    }
    (1.0 - 1.8 * occ).clamp(0.0, 1.0)
}

// ---- scene: orbs -----------------------------------------------------------------------------

fn orbs(pal: &Pal, u: f32, vv: f32) -> V {
    let pearl = if pal.dark { v(0.85, 0.88, 0.95) } else { v(0.97, 0.97, 0.98) };
    let onyx = v(0.04, 0.045, 0.06);
    let spheres: [(V, f32, V); 6] = [
        (v(0.0, 1.0, 0.0), 1.0, pal.acc),
        (v(-2.1, 0.6, -0.9), 0.6, pal.acc2),
        (v(1.95, 0.45, -0.3), 0.45, pearl),
        (v(-1.7, 0.3, 1.4), 0.3, pal.acc3),
        (v(2.2, 0.25, 1.2), 0.25, onyx),
        (v(3.2, 0.7, -2.3), 0.7, pal.acc.mix(pearl, 0.45)),
    ];
    let map = |p: V| -> (f32, u8) {
        let (mut d, mut id) = (p.y, 255u8);
        for (i, (c, r, _)) in spheres.iter().enumerate() {
            let s = (p - *c).len() - r;
            if s < d {
                d = s;
                id = i as u8;
            }
        }
        (d, id)
    };
    let floor = if pal.dark { v(0.045, 0.06, 0.11) } else { v(0.90, 0.92, 0.91) };
    let light = v(-0.6, 0.9, 0.55).norm();
    let ro = v(0.2, 1.7, 5.0);
    let rd = camera(ro, v(0.1, 0.6, 0.0), 0.62, u, vv);
    match march(ro, rd, &map, 45.0, 90) {
        None => pal.sky(rd),
        Some((t, id)) => {
            let p = ro + rd * t;
            let n = normal(p, &map);
            let base = if id == 255 { floor + pal.acc * (0.16 * (-(p.x * p.x + p.z * p.z).sqrt() * 0.32).exp()) } else { spheres[id as usize].2 };
            let sh = soft_shadow(p + n * 0.01, light, &map, 14.0);
            let dif = n.dot(light).max(0.0) * sh;
            let occ = ambient_occlusion(p, n, &map);
            let refl = reflect(rd, n);
            let fres = (1.0 - (-rd).dot(n)).max(0.0).powi(3);
            let amount = if id == 255 { 0.26 } else { 0.28 + 0.55 * fres };
            let env = match march(p + n * 0.01, refl, &map, 30.0, 48) {
                None => pal.sky(refl),
                Some((_, id2)) => if id2 == 255 { floor * 0.8 } else { spheres[id2 as usize].2 * 0.75 },
            };
            let mut col = base * ((0.28 + 0.22 * n.y) * occ + dif * 0.95);
            col = col.mix(env, amount);
            col = col + v(1.0, 1.0, 1.0) * (reflect(-light, n).dot(-rd).max(0.0).powf(40.0) * sh * 0.7);
            col.mix(pal.sky(rd), 1.0 - (-t * 0.02).exp())
        }
    }
}

// ---- scene: rings ------------------------------------------------------------------------------

fn torus(p: V, big: f32, small: f32) -> f32 {
    let (qx, qy) = (v(p.x, 0.0, p.z).len() - big, p.y);
    (qx * qx + qy * qy).sqrt() - small
}

fn rings(pal: &Pal, u: f32, vv: f32) -> V {
    let map = |p: V| -> (f32, u8) {
        let cands = [
            (torus(p, 2.35, 0.16), 0u8),
            (torus(rot_x(p, 1.05), 1.9, 0.13), 1),
            (torus(rot_z(rot_y(p, 0.4), -1.05), 1.45, 0.105), 2),
            ((p.len() - 0.6), 3),
        ];
        cands.into_iter().fold((f32::MAX, 0u8), |a, b| if b.0 < a.0 { b } else { a })
    };
    let metal = [pal.acc.mix(v(1.0, 1.0, 1.0), 0.25), v(0.92, 0.93, 0.96), pal.acc2.mix(v(1.0, 1.0, 1.0), 0.2), pal.acc];
    let light = v(-0.5, 0.8, 0.6).norm();
    let ro = v(0.0, 1.3, 5.6);
    let rd = camera(ro, v(0.0, 0.0, 0.0), 0.56, u, vv);
    // a soft glow behind the rings
    let glow = (-(u * u + vv * vv) * 0.9).exp();
    let backdrop = pal.sky(rd) + pal.acc * (glow * if pal.dark { 0.22 } else { 0.16 });
    let env = |d: V| -> V {
        let band = smoothstep(0.35, 0.0, d.y.abs()); // bright horizon band: reads as studio lighting
        pal.sky(d) * 1.25 + v(1.0, 1.0, 1.0) * (band * 0.9) + pal.acc * (smoothstep(-0.2, -1.0, d.y) * 0.25)
    };
    match march(ro, rd, &map, 25.0, 96) {
        None => backdrop,
        Some((_, id)) => {
            let t = march(ro, rd, &map, 25.0, 96).map_or(0.0, |h| h.0);
            let p = ro + rd * t;
            let n = normal(p, &map);
            let base = metal[id as usize];
            let sh = soft_shadow(p + n * 0.01, light, &map, 10.0);
            let dif = n.dot(light).max(0.0) * sh;
            let occ = ambient_occlusion(p, n, &map);
            let refl = reflect(rd, n);
            let fres = (1.0 - (-rd).dot(n)).max(0.0).powi(4);
            let mut col = base * (0.10 + 0.35 * dif) * occ;
            col = col + env(refl) * base * (0.55 + 0.35 * fres) * occ;
            col + v(1.0, 1.0, 1.0) * (reflect(-light, n).dot(-rd).max(0.0).powf(60.0) * sh)
        }
    }
}

// ---- scene: dunes ------------------------------------------------------------------------------

fn dune_height(x: f32, z: f32) -> f32 {
    let ridge = 1.0 - (vnoise(x * 0.2, z * 0.16) * 2.0 - 1.0).abs();
    2.1 * ridge * ridge + 0.8 * fbm(x * 0.55, z * 0.55, 3) - 0.4
}

fn dunes(pal: &Pal, u: f32, vv: f32) -> V {
    let sun = v(-0.6, 0.22, 0.75).norm();
    let ro = v(0.0, 2.9, 0.0);
    let rd = camera(ro, v(0.0, 0.7, 12.0), 0.68, u, vv);
    let sky = |d: V| -> V {
        let mut c = pal.sky(d);
        let glow = d.dot(sun).max(0.0);
        c = c + (if pal.dark { v(0.55, 0.6, 0.8) } else { v(1.0, 0.85, 0.6) }) * (glow.powf(18.0) * 0.5 + glow.powf(500.0) * 3.0);
        if pal.dark && d.y > 0.0 {
            let (sx, sy) = ((d.x / (d.y + 0.35) * 160.0).floor(), (d.z / (d.y + 0.35) * 160.0).floor());
            if hash(sx, sy) > 0.9975 {
                c = c + v(0.9, 0.9, 1.0) * ((hash(sy, sx) * 0.7 + 0.3) * smoothstep(0.0, 0.3, d.y));
            }
        }
        c
    };
    let mut t = 0.4f32;
    let mut hit = false;
    for _ in 0..120 {
        let p = ro + rd * t;
        let h = p.y - dune_height(p.x, p.z);
        if h < 0.004 * t {
            hit = true;
            break;
        }
        t += (0.45 * h).max(0.012 * t);
        if t > 70.0 {
            break;
        }
    }
    if !hit {
        return sky(rd);
    }
    let p = ro + rd * t;
    let e = 0.02;
    let n = v(dune_height(p.x - e, p.z) - dune_height(p.x + e, p.z), 2.0 * e, dune_height(p.x, p.z - e) - dune_height(p.x, p.z + e)).norm();
    let sand = if pal.dark { v(0.17, 0.23, 0.40).mix(pal.acc, 0.18) } else { v(0.99, 0.89, 0.70).mix(pal.acc, 0.22) };
    let shade_col = if pal.dark { v(0.03, 0.045, 0.10) } else { v(0.74, 0.55, 0.50) };
    let dif = n.dot(sun).max(0.0);
    let mut col = shade_col.mix(sand, (dif * 1.25).clamp(0.0, 1.0)) * (0.42 + 0.7 * dif);
    // sparkle on the lit crests
    col = col + sand * (smoothstep(0.55, 0.0, (n.y - 0.82).abs()) * 0.08);
    col.mix(sky(v(rd.x, rd.y.max(0.02), rd.z)), 1.0 - (-t * 0.017).exp())
}

// ---- scene: blocks -----------------------------------------------------------------------------

fn block_height(cx: f32, cz: f32) -> f32 {
    let h = hash(cx, cz);
    0.2 + 1.9 * h * h * h + 0.35 * h
}

fn blocks(pal: &Pal, u: f32, vv: f32) -> V {
    let cs = 1.25;
    let map = |p: V| -> (f32, u8) {
        let (cx, cz) = (((p.x / cs) + 0.5).floor(), ((p.z / cs) + 0.5).floor());
        let h = block_height(cx, cz);
        let q = v(p.x - cx * cs, p.y - h, p.z - cz * cs);
        let b = v(0.43 - 0.06, h - 0.06, 0.43 - 0.06);
        let d = v(q.x.abs() - b.x, q.y.abs() - b.y, q.z.abs() - b.z);
        let outside = v(d.x.max(0.0), d.y.max(0.0), d.z.max(0.0)).len();
        let boxd = outside + d.x.max(d.y).max(d.z).min(0.0) - 0.06;
        if boxd < p.y { (boxd * 0.8, 1) } else { (p.y, 0) }
    };
    let light = v(-0.5, 0.85, 0.35).norm();
    let ro = v(9.0, 9.0, 9.0);
    let rd = camera(ro, v(0.0, 0.3, 0.0), 0.5, u, vv);
    let fog = pal.sky(v(0.0, 0.1, 0.0));
    match march(ro, rd, &map, 60.0, 140) {
        None => fog,
        Some((t, id)) => {
            let p = ro + rd * t;
            let n = normal(p, &map);
            let (cx, cz) = (((p.x / cs) + 0.5).floor(), ((p.z / cs) + 0.5).floor());
            let tint = hash(cz * 3.1, cx * 1.7);
            let ground = if pal.dark { v(0.04, 0.055, 0.11) } else { v(0.88, 0.90, 0.92) };
            let body = if pal.dark { v(0.13, 0.17, 0.30) } else { v(0.74, 0.79, 0.87) };
            let base = if id == 0 { ground } else if tint > 0.86 { pal.acc } else if tint > 0.74 { pal.acc.mix(body, 0.7) } else { body.mix(v(1.0, 1.0, 1.0), tint * 0.15) };
            let sh = soft_shadow(p + n * 0.02, light, &map, 8.0);
            let dif = n.dot(light).max(0.0) * sh;
            let occ = ambient_occlusion(p, n, &map);
            let top_glow = if id == 1 && tint > 0.86 && n.y > 0.5 { pal.acc * 0.35 } else { v(0.0, 0.0, 0.0) };
            let col = base * ((0.35 + 0.15 * n.y) * occ + dif * 0.85) + top_glow;
            col.mix(fog, 1.0 - (-t * 0.02).exp())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings;

    fn spread(c: &Canvas) -> f32 {
        let lum: Vec<f32> = c.px.chunks(4).map(|p| (p[0] as f32 + p[1] as f32 + p[2] as f32) / 765.0).collect();
        let mean = lum.iter().sum::<f32>() / lum.len() as f32;
        (lum.iter().map(|l| (l - mean).powi(2)).sum::<f32>() / lum.len() as f32).sqrt()
    }

    #[test]
    fn every_listed_wallpaper_renders_at_any_size_in_both_modes() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        for dark in [false, true] {
            settings::set_dark(dark);
            for n in names() {
                for (w, h) in [(96u32, 60u32), (48, 80), (1, 1), (3, 2)] {
                    let c = render(n, w, h);
                    assert_eq!((c.w, c.h), (w, h), "{} {}x{}", n, w, h);
                    assert!(c.px.chunks(4).all(|p| p[3] == 255), "{} must be fully opaque", n);
                }
                assert!(!label(n).is_empty());
            }
        }
        assert_eq!(render("no-such-wallpaper", 40, 30).w, 40, "unknown names fall back");
        settings::reset_for_tests();
    }

    #[test]
    fn scenes_have_real_structure_not_a_flat_fill() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        for dark in [false, true] {
            settings::set_dark(dark);
            for n in ["orbs", "rings", "dunes", "blocks"] {
                let c = render(n, 120, 75);
                assert!(spread(&c) > 0.05, "{} (dark={}) looks flat: spread {}", n, dark, spread(&c));
                let finite = c.px.chunks(4).all(|p| p[3] == 255);
                assert!(finite);
            }
        }
        settings::reset_for_tests();
    }

    #[test]
    fn rendering_is_deterministic_and_follows_theme() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        for n in ["orbs", "rings", "dunes", "blocks", "meadow"] {
            let a = render(n, 64, 40);
            assert_eq!(a.px, render(n, 64, 40).px, "{} must not depend on thread timing", n);
            settings::set_accent(Color::rgb(10, 132, 255));
            let blue = render(n, 64, 40);
            assert_ne!(a.px, blue.px, "{} follows the accent", n);
            settings::set_dark(true);
            assert_ne!(blue.px, render(n, 64, 40).px, "{} follows the mode", n);
            settings::reset_for_tests();
        }
    }

    #[test]
    fn big_sizes_are_rendered_small_and_scaled_up() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        let c = render("blocks", 1280, 800);
        assert_eq!((c.w, c.h), (1280, 800));
        assert!(c.px.chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn hue_shift_roundtrips() {
        let c = v(0.2, 0.6, 0.3);
        let back = shift_hue(shift_hue(c, 70.0), -70.0);
        assert!((back.x - c.x).abs() < 0.01 && (back.y - c.y).abs() < 0.01 && (back.z - c.z).abs() < 0.01);
        let grey = shift_hue(v(0.5, 0.5, 0.5), 90.0);
        assert!((grey.x - 0.5).abs() < 1e-5, "greys stay grey");
    }
}

#[cfg(test)]
mod accent_tests {
    use super::*;

    #[test]
    fn dominant_accent_picks_the_vivid_hue() {
        let mut c = Canvas::new(100, 100);
        c.fill(Color::rgb(120, 120, 120)); // grey background carries no weight
        c.fill_rect(crate::canvas::Rect::new(0, 0, 60, 100), Color::rgb(30, 90, 220)); // mostly blue
        c.fill_rect(crate::canvas::Rect::new(60, 0, 40, 100), Color::rgb(220, 60, 30)); // some red
        let a = dominant_accent(&c);
        assert!(a.b > a.r && a.b > a.g, "blue wins: {:?}", a);
        assert!(a.luma() > 0.2, "and it is bright enough to read: {:?}", a);
        let grey = Canvas::new(10, 10);
        assert_eq!(dominant_accent(&grey), Color::rgb(76, 175, 80));
    }

    #[test]
    fn daybreak_is_listed_and_renders() {
        assert!(names().contains(&"daybreak"));
        assert_eq!(label("daybreak"), "Daybreak");
        let img = render("daybreak", 120, 70);
        assert_eq!((img.w, img.h), (120, 70));
    }
}
