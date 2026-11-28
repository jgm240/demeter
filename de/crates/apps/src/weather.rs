//! Weather: current conditions and a three day forecast from wttr.in, for a place you choose
//! (or one guessed from the network address). Keeps the last answer so it works offline.
use crate::kit::{self, HEAD};
use crate::net::{self, Fetcher};
use crate::newsdata::{ago, now_secs};
use crate::weatherdata::{self, Kind, Weather};
use seed::{settings, theme, ui, App, Canvas, Color, Event, Key, Rect};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

/// Cached readings older than this are refreshed when the app opens.
pub const STALE_SECS: i64 = 20 * 60;

const CTRL_Y: i32 = 424;

type Reply = Result<(Weather, String), String>;

pub struct WeatherApp {
    home: PathBuf,
    fetcher: Arc<dyn Fetcher>,
    pub weather: Option<Weather>,
    pub fetched: i64,
    pub input: String,
    pub msg: String,
    rx: Option<Receiver<Reply>>,
}

/// Draw a weather picture centred on (cx, cy) inside a box of `size` pixels.
pub fn draw_icon(c: &mut Canvas, cx: i32, cy: i32, size: i32, kind: Kind) {
    let s = size as f32;
    let u = |f: f32| (s * f).round() as i32;
    let sun = Color::rgb(255, 193, 7);
    let (cloud, cloud_dark) = if theme::dark() { (Color::rgb(205, 214, 228), Color::rgb(140, 152, 172)) } else { (Color::rgb(150, 168, 194), Color::rgb(96, 112, 136)) };
    let rain = Color::rgb(66, 165, 245);
    let cloud_at = |c: &mut Canvas, x: i32, y: i32, k: f32, col: Color| {
        let r = |f: f32| (s * f * k).round() as i32;
        c.circle(x - r(0.17), y + r(0.02), r(0.17), col);
        c.circle(x + r(0.04), y - r(0.09), r(0.22), col);
        c.circle(x + r(0.22), y + r(0.03), r(0.15), col);
        c.rrect(Rect::new(x - r(0.34), y + r(0.02), r(0.72), r(0.16)), r(0.08), col);
    };
    let sun_at = |c: &mut Canvas, x: i32, y: i32, rad: i32| {
        c.circle(x, y, rad, sun);
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            let (dx, dy) = (a.cos(), a.sin());
            c.line(x + (dx * rad as f32 * 1.4) as i32, y + (dy * rad as f32 * 1.4) as i32, x + (dx * rad as f32 * 1.9) as i32, y + (dy * rad as f32 * 1.9) as i32, (size / 22).max(2), sun);
        }
    };
    match kind {
        Kind::Sun => sun_at(c, cx, cy, u(0.2)),
        Kind::PartlyCloudy => {
            sun_at(c, cx - u(0.12), cy - u(0.12), u(0.14));
            cloud_at(c, cx + u(0.04), cy + u(0.08), 1.0, cloud);
        }
        Kind::Cloud => cloud_at(c, cx, cy, 1.15, cloud),
        Kind::Rain | Kind::Storm | Kind::Snow => {
            cloud_at(c, cx, cy - u(0.1), 1.0, if kind == Kind::Storm { cloud_dark } else { cloud });
            let t = (size / 24).max(2);
            for i in 0..3 {
                let x = cx - u(0.2) + i * u(0.2);
                let y = cy + u(0.14);
                match kind {
                    Kind::Rain => c.line(x + u(0.04), y, x - u(0.02), y + u(0.14), t, rain),
                    Kind::Snow => {
                        c.circle(x, y + u(0.06) + (i % 2) * u(0.06), (size / 24).max(2), Color::rgb(255, 255, 255));
                    }
                    _ => {
                        if i == 1 {
                            c.line(x + u(0.05), y - u(0.02), x - u(0.02), y + u(0.08), t + 1, sun);
                            c.line(x - u(0.02), y + u(0.08), x + u(0.04), y + u(0.08), t + 1, sun);
                            c.line(x + u(0.04), y + u(0.08), x - u(0.05), y + u(0.2), t + 1, sun);
                        }
                    }
                }
            }
        }
        Kind::Fog => {
            for i in 0..4 {
                let w = u(0.62) - (i % 2) * u(0.14);
                c.rrect(Rect::new(cx - w / 2, cy - u(0.2) + i * u(0.13), w, (size / 14).max(3)), 3, cloud_dark);
            }
        }
    }
}

/// A temperature such as `9°C` with a drawn degree ring (the font has no degree sign).
pub fn draw_temp(c: &mut Canvas, x: i32, y: i32, scale: i32, t: i32, f: bool, col: Color) -> i32 {
    let end = c.text(x, y, &t.to_string(), scale, col);
    let r = (scale + 1) / 2 + 1;
    c.circle(end + r + 1, y + r + 1, r, col);
    c.circle(end + r + 1, y + r + 1, (r - scale / 3).max(1) - if r > 3 { 1 } else { 0 }, theme::surface());
    let ux = end + r * 2 + 4;
    c.text(ux, y, if f { "F" } else { "C" }, scale, col);
    ux + 6 * scale
}

impl WeatherApp {
    pub fn new(home: PathBuf) -> Self {
        Self::with_fetcher(home, net::default_fetcher())
    }

    pub fn with_fetcher(home: PathBuf, fetcher: Arc<dyn Fetcher>) -> Self {
        let cached = weatherdata::load_cache(&home);
        let mut w = WeatherApp {
            home,
            fetcher,
            fetched: cached.as_ref().map_or(0, |c| c.1),
            weather: cached.map(|c| c.0),
            input: weatherdata::location(),
            msg: String::new(),
            rx: None,
        };
        if w.weather.is_none() || now_secs() - w.fetched > STALE_SECS {
            w.refresh();
        }
        w
    }

    pub fn refresh(&mut self) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let (f, loc) = (self.fetcher.clone(), weatherdata::location());
        std::thread::spawn(move || {
            let _ = tx.send(weatherdata::fetch(f.as_ref(), &loc));
        });
        self.rx = Some(rx);
        self.msg = "Updating...".into();
    }

    /// Wait for a refresh in progress (tests and scripts).
    pub fn finish(&mut self) {
        while self.rx.is_some() {
            self.poll();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        match rx.try_recv() {
            Ok(Ok((w, body))) => {
                self.fetched = now_secs();
                weatherdata::save_cache(&self.home, &body, self.fetched);
                self.weather = Some(w);
                self.msg = "Updated".into();
                self.rx = None;
            }
            Ok(Err(e)) => {
                self.msg = if self.weather.is_some() { format!("{} (showing the last reading)", e) } else { e };
                self.rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(_) => self.rx = None,
        }
    }

    fn apply_place(&mut self) {
        settings::set("weather_location", self.input.trim());
        self.weather = None;
        self.refresh();
    }

    fn units_rect() -> Rect {
        Rect::new(10, CTRL_Y, 292, 34)
    }
    fn input_rect(w: i32) -> Rect {
        Rect::new(310, CTRL_Y, w - 310 - 10 - 100 - 8 - 80 - 8, 34)
    }
    fn set_rect(w: i32) -> Rect {
        Rect::new(w - 10 - 100 - 8 - 80, CTRL_Y, 80, 34)
    }
    fn refresh_rect(w: i32) -> Rect {
        Rect::new(w - 10 - 100, CTRL_Y, 100, 34)
    }
}

impl App for WeatherApp {
    fn title(&self) -> String {
        "Weather".into()
    }
    fn size(&self) -> (u32, u32) {
        (640, 470)
    }
    fn tick(&mut self, _now: u64) -> bool {
        self.poll();
        self.rx.is_some()
    }

    fn draw(&mut self, c: &mut Canvas) {
        self.poll();
        let w = c.w as i32;
        c.fill(theme::bg());
        let f = weatherdata::fahrenheit();
        let chip = match &self.weather {
            Some(wx) if !wx.place.is_empty() => kit::truncate(&wx.place, 30),
            Some(_) => "Weather".into(),
            None => "no data".into(),
        };
        kit::header(c, "Weather", &chip);
        match &self.weather {
            None => {
                let r = Rect::new(10, HEAD + 6, w - 20, 120);
                ui::card(c, r);
                c.text_center_fit(r, if self.rx.is_some() { "Fetching the weather..." } else { "No weather yet" }, 2, theme::text_dim(), 16);
            }
            Some(wx) => {
                let top = Rect::new(10, HEAD + 6, w - 20, 134);
                ui::card(c, top);
                draw_icon(c, top.x + 80, top.y + 66, 110, wx.kind());
                let x = top.x + 170;
                draw_temp(c, x, top.y + 16, 7, wx.temp(f), f, theme::text());
                c.text_fit(x, top.y + 76, &wx.desc, 2, theme::accent_dark(), top.w - 180);
                let feels = format!("Feels like {}", wx.feels(f));
                let end = c.text_fit(x, top.y + 100, &feels, 2, theme::text_dim(), top.w - 200);
                let r = 3;
                c.circle(end + r + 2, top.y + 103, r, theme::text_dim());
                c.circle(end + r + 2, top.y + 103, r - 2, theme::surface());
                // statistics
                let stats = [
                    ("Humidity", format!("{}%", wx.humidity)),
                    ("Wind", wx.wind(f)),
                    ("Pressure", format!("{} hPa", wx.pressure)),
                    ("UV index", wx.uv.to_string()),
                    ("Visibility", format!("{} km", wx.visibility_km)),
                    ("Rain now", format!("{} mm", wx.precip_mm)),
                ];
                let cw = (w - 20 - 16) / 3;
                for (i, (k, v)) in stats.iter().enumerate() {
                    let r = Rect::new(10 + (i as i32 % 3) * (cw + 8), HEAD + 148 + (i as i32 / 3) * 52, cw, 46);
                    ui::card(c, r);
                    c.text_fit(r.x + 12, r.y + 6, k, 1, theme::text_dim(), r.w - 24);
                    c.text_fit(r.x + 12, r.y + 22, v, 2, theme::text(), r.w - 24);
                }
                // forecast
                let dw = (w - 20 - 16) / 3;
                for (i, d) in wx.days.iter().take(3).enumerate() {
                    let r = Rect::new(10 + i as i32 * (dw + 8), HEAD + 256, dw, 96);
                    ui::card(c, r);
                    c.text_fit(r.x + 12, r.y + 8, &d.label, 2, theme::text(), dw - 24);
                    draw_icon(c, r.x + r.w - 34, r.y + 34, 44, kind_for(&d.desc));
                    let (hi, lo) = if f { (d.max_f, d.min_f) } else { (d.max_c, d.min_c) };
                    c.text_fit(r.x + 12, r.y + 34, &format!("{} / {}", hi, lo), 2, theme::text(), dw - 70);
                    c.text_fit(r.x + 12, r.y + 56, &d.desc, 1, theme::text_dim(), dw - 24);
                    c.text_fit(r.x + 12, r.y + 72, &format!("Rain {}%", d.rain), 1, theme::accent_dark(), dw - 24);
                }
            }
        }
        // status line and controls
        let status = if self.rx.is_some() {
            "Updating...".to_string()
        } else if self.fetched > 0 {
            format!("Updated {}. {}", ago(self.fetched, now_secs()), if self.msg == "Updated" { "" } else { &self.msg })
        } else if self.msg.is_empty() {
            "Leave the place empty to use your network location".to_string()
        } else {
            self.msg.clone()
        };
        c.text_fit(14, HEAD + 358, status.trim(), 1, theme::text_dim(), w - 28);
        ui::segmented(c, Self::units_rect(), &["Celsius", "Fahrenheit"], f as usize);
        let ir = Self::input_rect(w);
        ui::pill(c, ir, theme::surface());
        c.rrect_stroke(ir, 17, if self.input.is_empty() { theme::border() } else { theme::accent() });
        if self.input.is_empty() {
            c.text_fit(ir.x + 14, ir.y + 10, "City or place", 2, theme::text_dim(), ir.w - 28);
        } else {
            let end = c.text_fit(ir.x + 14, ir.y + 10, &self.input, 2, theme::text(), ir.w - 28);
            c.fill_rect(Rect::new(end + 1, ir.y + 9, 2, 16), theme::accent());
        }
        ui::button(c, Self::set_rect(w), "Set", true);
        ui::button(c, Self::refresh_rect(w), "Refresh", false);
    }

    fn event(&mut self, e: &Event) {
        let w = self.size().0 as i32;
        match *e {
            Event::Char(ch) if !ch.is_control() && self.input.chars().count() < 60 => self.input.push(ch),
            Event::Key(Key::Backspace) => {
                self.input.pop();
            }
            Event::Key(Key::Enter) => self.apply_place(),
            Event::Shortcut(seed::Shortcut::Paste) => {
                let clip = seed::clipboard::get();
                self.input.extend(clip.lines().next().unwrap_or("").chars().filter(|c| !c.is_control()).take(60));
            }
            Event::Down(x, y) => {
                if let Some(i) = ui::segment_at(Self::units_rect(), 2, x, y) {
                    settings::set_bool("weather_f", i == 1);
                } else if Self::set_rect(w).contains(x, y) {
                    self.apply_place();
                } else if Self::refresh_rect(w).contains(x, y) {
                    self.refresh();
                }
            }
            _ => {}
        }
    }
}

fn kind_for(desc: &str) -> Kind {
    weatherdata::kind_of(desc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Fake;

    fn home(tag: &str) -> PathBuf {
        let h = std::env::temp_dir().join(format!("wxapp-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        h
    }

    fn fake(loc: &str) -> Arc<dyn Fetcher> {
        Arc::new(Fake(vec![(weatherdata::url(loc), Ok(weatherdata::SAMPLE.to_string()))]))
    }

    #[test]
    fn opens_fetches_caches_and_draws() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        let h = home("a");
        let mut a = WeatherApp::with_fetcher(h.clone(), fake(""));
        a.finish();
        assert_eq!(a.weather.as_ref().unwrap().temp_c, 9);
        assert_eq!(a.msg, "Updated");
        let mut c = Canvas::new(640, 470);
        a.draw(&mut c);
        assert!(weatherdata::load_cache(&h).is_some(), "the answer is kept for offline use");
        // a fresh cache is shown without asking the network again
        let b = WeatherApp::with_fetcher(h.clone(), Arc::new(Fake(vec![])));
        assert!(b.rx.is_none() && b.weather.is_some());
        let _ = std::fs::remove_dir_all(h);
        settings::reset_for_tests();
    }

    #[test]
    fn choosing_a_place_and_units() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        let h = home("b");
        let mut a = WeatherApp::with_fetcher(h.clone(), fake("London"));
        a.finish();
        assert!(a.weather.is_none() && a.msg.contains("no page"), "the automatic place is not served by the fake");
        for ch in "London".chars() {
            a.event(&Event::Char(ch));
        }
        a.event(&Event::Key(Key::Enter));
        a.finish();
        assert_eq!(settings::get_or("weather_location", ""), "London");
        assert_eq!(a.weather.as_ref().unwrap().place, "London, United Kingdom");
        a.event(&Event::Down(200, 430)); // Fahrenheit
        assert!(weatherdata::fahrenheit());
        let mut c = Canvas::new(640, 470);
        a.draw(&mut c);
        a.event(&Event::Down(20, 430)); // Celsius
        assert!(!weatherdata::fahrenheit());
        let _ = std::fs::remove_dir_all(h);
        settings::reset_for_tests();
    }

    #[test]
    fn a_failed_refresh_keeps_the_last_reading() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        let h = home("c");
        weatherdata::save_cache(&h, weatherdata::SAMPLE, 1);
        let mut a = WeatherApp::with_fetcher(h.clone(), Arc::new(Fake(vec![(weatherdata::url(""), Err("offline".into()))])));
        a.finish();
        assert!(a.weather.is_some());
        assert!(a.msg.starts_with("offline"), "{}", a.msg);
        let mut c = Canvas::new(640, 470);
        a.draw(&mut c);
        let _ = std::fs::remove_dir_all(h);
    }

    #[test]
    fn every_picture_draws() {
        for k in [Kind::Sun, Kind::PartlyCloudy, Kind::Cloud, Kind::Rain, Kind::Storm, Kind::Snow, Kind::Fog] {
            let mut c = Canvas::new(120, 120);
            c.fill(Color::rgb(30, 30, 30));
            draw_icon(&mut c, 60, 60, 100, k);
            assert!(c.pixels_where(|p| p.r != 30) > 200, "{:?} drew nothing", k);
        }
    }
}
