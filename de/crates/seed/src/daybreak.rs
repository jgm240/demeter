//! "Daybreak": a landscape whose sky, sun, moon and stars follow the time of day. Drawn per pixel
//! at a reduced resolution and smoothed up; callers cache it per time bucket (see `bucket`).
use crate::canvas::{Canvas, Color};

/// (hour, sky top, sky horizon)
const KEYS: [(f32, [f32; 3], [f32; 3]); 10] = [
    (0.0, [6.0, 10.0, 30.0], [20.0, 28.0, 60.0]),
    (5.0, [24.0, 24.0, 64.0], [120.0, 80.0, 110.0]),
    (6.5, [90.0, 120.0, 200.0], [255.0, 170.0, 120.0]),
    (9.0, [70.0, 150.0, 230.0], [170.0, 215.0, 250.0]),
    (13.0, [50.0, 140.0, 235.0], [150.0, 210.0, 255.0]),
    (17.0, [70.0, 120.0, 210.0], [250.0, 200.0, 150.0]),
    (19.0, [60.0, 50.0, 120.0], [250.0, 120.0, 90.0]),
    (20.5, [20.0, 24.0, 60.0], [90.0, 60.0, 110.0]),
    (22.0, [8.0, 12.0, 34.0], [26.0, 34.0, 70.0]),
    (24.0, [6.0, 10.0, 30.0], [20.0, 28.0, 60.0]),
];

/// A cache key that changes every 15 minutes.
pub fn bucket(hour: f32) -> u32 {
    (hour.rem_euclid(24.0) * 4.0) as u32
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Sky colours (top, horizon) at `hour`.
pub fn sky(hour: f32) -> ([f32; 3], [f32; 3]) {
    let h = hour.rem_euclid(24.0);
    for w in KEYS.windows(2) {
        let ((h0, t0, b0), (h1, t1, b1)) = (w[0], w[1]);
        if h >= h0 && h <= h1 {
            let t = (h - h0) / (h1 - h0);
            let t = t * t * (3.0 - 2.0 * t);
            return (mix(t0, t1, t), mix(b0, b1, t));
        }
    }
    (KEYS[0].1, KEYS[0].2)
}

/// 0 at full night, 1 in full daylight.
pub fn daylight(hour: f32) -> f32 {
    let h = hour.rem_euclid(24.0);
    let ramp = |a: f32, b: f32, x: f32| ((x - a) / (b - a)).clamp(0.0, 1.0);
    ramp(5.0, 7.5, h).min(1.0 - ramp(18.5, 20.5, h))
}

fn hash(x: f32, y: f32) -> f32 {
    let n = (x * 127.1 + y * 311.7).sin() * 43758.545;
    n - n.floor()
}

fn ridge(x: f32, seed: f32) -> f32 {
    ((x * 2.2 + seed).sin() * 0.5 + (x * 5.1 + seed * 2.3).sin() * 0.25 + (x * 11.0 + seed * 4.1).sin() * 0.08) * 0.5 + 0.5
}

pub fn render(w: u32, h: u32, hour: f32, accent: Color) -> Canvas {
    let (rw, rh) = ((w / 3).max(1), (h / 3).max(1));
    let mut c = Canvas::new(rw, rh);
    let (top, hor) = sky(hour);
    let day = daylight(hour);
    let hr = hour.rem_euclid(24.0);
    // sun travels 6:00 -> 19:00, the moon 19:00 -> 6:00
    let sun_t = (hr - 6.0) / 13.0;
    let moon_t = ((hr + 5.0).rem_euclid(24.0)) / 11.0;
    let arc = |t: f32| (rw as f32 * (0.08 + 0.84 * t), rh as f32 * (0.62 - 0.5 * (t * std::f32::consts::PI).sin()));
    let sun = if (0.0..=1.0).contains(&sun_t) { Some(arc(sun_t)) } else { None };
    let moon = if moon_t <= 1.0 && hr >= 19.0 || hr < 6.0 { Some(arc((moon_t).clamp(0.0, 1.0))) } else { None };
    let acc = [accent.r as f32, accent.g as f32, accent.b as f32];
    let horizon_y = rh as f32 * 0.62;
    for y in 0..rh {
        for x in 0..rw {
            let (fx, fy) = (x as f32, y as f32);
            let vt = (fy / horizon_y).clamp(0.0, 1.0);
            let mut col = mix(top, hor, vt.powf(1.4));
            // stars
            if day < 0.6 {
                let r = hash(fx.floor(), fy.floor());
                if r > 0.9965 {
                    let tw = 0.6 + 0.4 * hash(fx, fy + 3.0);
                    let k = (1.0 - day / 0.6) * tw * (1.0 - vt);
                    col = mix(col, [255.0, 255.0, 240.0], k);
                }
            }
            // glow around the sun, and the sun disc
            if let Some((sx, sy)) = sun {
                let d = ((fx - sx).powi(2) + (fy - sy).powi(2)).sqrt();
                let glow = (1.0 - d / (rh as f32 * 0.55)).clamp(0.0, 1.0).powi(3) * 0.55;
                col = mix(col, [255.0, 226.0, 160.0], glow);
                if d < rh as f32 * 0.045 {
                    col = [255.0, 244.0, 205.0];
                }
            }
            if let Some((mx, my)) = moon {
                let d = ((fx - mx).powi(2) + (fy - my).powi(2)).sqrt();
                let r = rh as f32 * 0.038;
                if d < r {
                    let crescent = ((fx - mx - r * 0.45).powi(2) + (fy - my + r * 0.1).powi(2)).sqrt() < r * 0.95;
                    if !crescent {
                        col = [236.0, 238.0, 226.0];
                    }
                } else {
                    col = mix(col, [200.0, 210.0, 240.0], (1.0 - d / (r * 4.0)).clamp(0.0, 1.0).powi(3) * 0.18 * (1.0 - day));
                }
            }
            // three hill layers, tinted by the sky and the accent
            for (i, (base, amp, seed)) in [(0.62f32, 0.10f32, 1.3f32), (0.70, 0.12, 4.7), (0.80, 0.14, 8.9)].into_iter().enumerate() {
                let yy = rh as f32 * (base + amp * (ridge(fx / rw as f32 * 2.0, seed) - 0.5));
                if fy >= yy {
                    let depth = i as f32 / 2.0;
                    let lit = 0.25 + 0.75 * day;
                    let ground = mix([40.0, 70.0, 60.0], acc, 0.55 - 0.25 * depth);
                    let shade = [ground[0] * lit * (0.55 + 0.35 * (1.0 - depth)), ground[1] * lit * (0.55 + 0.35 * (1.0 - depth)), ground[2] * lit * (0.55 + 0.35 * (1.0 - depth))];
                    col = mix(shade, hor, (1.0 - depth) * 0.28 * (0.4 + 0.6 * day));
                }
            }
            let px = |v: f32| v.clamp(0.0, 255.0) as u8;
            c.put(x as i32, y as i32, Color::rgb(px(col[0]), px(col[1]), px(col[2])));
        }
    }
    if (rw, rh) == (w, h) { c } else { c.scaled(w, h) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn night_is_dark_and_noon_is_bright_and_blue() {
        let (nt, _) = sky(1.0);
        let (dt, _) = sky(13.0);
        assert!(nt[2] < 60.0 && dt[2] > 200.0);
        assert!(daylight(2.0) == 0.0 && daylight(13.0) == 1.0);
        assert!(daylight(6.0) > 0.0 && daylight(6.0) < 1.0, "sunrise is a gradual change");
        assert_eq!(sky(24.0).0, sky(0.0).0, "midnight joins up");
    }

    #[test]
    fn renders_differently_across_the_day() {
        let acc = Color::rgb(76, 175, 80);
        let night = render(160, 90, 1.0, acc);
        let noon = render(160, 90, 13.0, acc);
        assert_eq!((noon.w, noon.h), (160, 90));
        let l = |c: &Canvas| (0..c.w as i32).map(|x| c.get(x, 5).unwrap().luma()).sum::<f32>() / c.w as f32;
        assert!(l(&noon) > l(&night) + 0.3, "{} vs {}", l(&noon), l(&night));
    }

    #[test]
    fn bucket_changes_every_quarter_hour() {
        assert_eq!(bucket(13.0), bucket(13.2));
        assert_ne!(bucket(13.0), bucket(13.3));
        assert_eq!(bucket(25.0), bucket(1.0));
    }
}
