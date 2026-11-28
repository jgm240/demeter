//! Desktop widgets: today's weather and the latest headlines, drawn at the right edge of the
//! desktop behind the windows. Off by default (they use the network); switch them on in
//! Quick Settings. Clicking a widget opens the Weather or News app.
use diomedes_apps::net::{self, Fetcher};
use diomedes_apps::newsdata::{self, ago, now_secs, Item};
use diomedes_apps::weather::{draw_icon, draw_temp};
use diomedes_apps::weatherdata::{self, Weather};
use seed::{settings, theme, Canvas, Color, Rect};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

pub const WIDTH: i32 = 340;
const WEATHER_H: i32 = 156;
const NEWS_HEAD: i32 = 36;
const NEWS_ROW: i32 = 76;
const GAP: i32 = 12;
const MARGIN: i32 = 16;
const WEATHER_EVERY: i64 = 20 * 60;
const NEWS_EVERY: i64 = 15 * 60;
/// After a download was started (or failed), wait this long before trying again.
const RETRY: i64 = 5 * 60;

type WeatherReply = Result<(Weather, String), String>;
type NewsReply = (Vec<Item>, Vec<String>);

pub struct Widgets {
    home: PathBuf,
    fetcher: Arc<dyn Fetcher>,
    pub weather: Option<Weather>,
    weather_at: i64,
    weather_try: i64,
    pub news: Vec<Item>,
    news_at: i64,
    news_try: i64,
    rx_weather: Option<Receiver<WeatherReply>>,
    rx_news: Option<Receiver<NewsReply>>,
    checked_ms: u64,
    /// Tests set this instead of the global setting, so parallel tests cannot affect each other.
    pub force: Option<bool>,
}

impl Widgets {
    pub fn new(home: PathBuf) -> Self {
        Self::with_fetcher(home, net::default_fetcher())
    }

    pub fn with_fetcher(home: PathBuf, fetcher: Arc<dyn Fetcher>) -> Self {
        let w = weatherdata::load_cache(&home);
        let (news, news_at) = newsdata::load_cache(&home);
        Widgets { home, fetcher, weather_at: w.as_ref().map_or(0, |c| c.1), weather: w.map(|c| c.0), news, news_at, weather_try: 0, news_try: 0, rx_weather: None, rx_news: None, checked_ms: 0, force: None }
    }

    pub fn enabled(&self) -> bool {
        self.force.unwrap_or_else(|| settings::get_bool("widgets", false))
    }

    /// Called regularly by the shell: collects finished downloads and starts new ones when the
    /// widgets are on and the data is old. Cheap when nothing is due.
    pub fn update(&mut self, now_ms: u64) {
        if self.checked_ms != 0 && now_ms.saturating_sub(self.checked_ms) < 1500 {
            return;
        }
        self.checked_ms = now_ms.max(1);
        self.poll();
        if !self.enabled() {
            return;
        }
        let now = now_secs();
        if self.rx_weather.is_none() && now - self.weather_at > WEATHER_EVERY && now - self.weather_try > RETRY {
            self.weather_try = now;
            let (tx, rx) = channel();
            let (f, loc) = (self.fetcher.clone(), weatherdata::location());
            std::thread::spawn(move || {
                let _ = tx.send(weatherdata::fetch(f.as_ref(), &loc));
            });
            self.rx_weather = Some(rx);
        }
        if self.rx_news.is_none() && now - self.news_at > NEWS_EVERY && now - self.news_try > RETRY {
            self.news_try = now;
            let (tx, rx) = channel();
            let (f, feeds) = (self.fetcher.clone(), newsdata::load_feeds(&self.home));
            std::thread::spawn(move || {
                let _ = tx.send(newsdata::refresh(f.as_ref(), &feeds, 20));
            });
            self.rx_news = Some(rx);
        }
    }

    /// True while a download is running (the shell then keeps redrawing).
    pub fn busy(&self) -> bool {
        self.rx_weather.is_some() || self.rx_news.is_some()
    }

    fn poll(&mut self) {
        if let Some(rx) = &self.rx_weather {
            match rx.try_recv() {
                Ok(Ok((w, body))) => {
                    self.weather_at = now_secs();
                    weatherdata::save_cache(&self.home, &body, self.weather_at);
                    self.weather = Some(w);
                    self.rx_weather = None;
                }
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => self.rx_weather = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.rx_news {
            match rx.try_recv() {
                Ok((items, _)) => {
                    if !items.is_empty() {
                        self.news_at = now_secs();
                        newsdata::save_cache(&self.home, &items, self.news_at);
                        self.news = items;
                    }
                    self.rx_news = None;
                }
                Err(TryRecvError::Disconnected) => self.rx_news = None,
                Err(TryRecvError::Empty) => {}
            }
        }
    }

    /// Headlines that fit under the weather card on a screen `sh` pixels tall (leaving the dock free).
    fn headlines(&self, sh: i32) -> usize {
        let room = sh - crate::shell::MENU_H - MARGIN - WEATHER_H - GAP - NEWS_HEAD - 110;
        ((room / NEWS_ROW).clamp(0, 4) as usize).min(self.news.len())
    }

    /// The weather card and, if there is room and news, the news card.
    pub fn layout(&self, sw: i32, sh: i32) -> (Rect, Option<Rect>) {
        let x = sw - WIDTH - MARGIN;
        let wy = crate::shell::MENU_H + MARGIN;
        let weather = Rect::new(x, wy, WIDTH, WEATHER_H);
        let n = self.headlines(sh);
        let news = (n > 0).then(|| Rect::new(x, wy + WEATHER_H + GAP, WIDTH, NEWS_HEAD + n as i32 * NEWS_ROW + 8));
        (weather, news)
    }

    /// Which app a click at (x, y) opens: "weather" or "news".
    pub fn hit(&self, sw: i32, sh: i32, x: i32, y: i32) -> Option<&'static str> {
        if !self.enabled() {
            return None;
        }
        let (w, n) = self.layout(sw, sh);
        if w.contains(x, y) {
            Some("weather")
        } else if n.map_or(false, |n| n.contains(x, y)) {
            Some("news")
        } else {
            None
        }
    }

    fn card(c: &mut Canvas, r: Rect) {
        let fill = if theme::dark() { Color::rgba(17, 22, 36, 205) } else { Color::rgba(255, 255, 255, 205) };
        c.shadow(r, 22);
        c.rrect(r, 22, fill);
        c.rrect_stroke(r, 22, theme::border());
    }

    pub fn draw(&self, c: &mut Canvas) {
        if !self.enabled() {
            return;
        }
        let (wr, nr) = self.layout(c.w as i32, c.h as i32);
        let f = weatherdata::fahrenheit();
        Self::card(c, wr);
        match &self.weather {
            None => c.text_center_fit(wr, if self.rx_weather.is_some() { "Fetching the weather..." } else { "No weather yet" }, 2, theme::text_dim(), 16),
            Some(w) => {
                draw_icon(c, wr.x + 52, wr.y + 52, 72, w.kind());
                draw_temp(c, wr.x + 104, wr.y + 14, 5, w.temp(f), f, theme::text());
                c.text_fit(wr.x + 104, wr.y + 60, &w.desc, 2, theme::accent_dark(), wr.w - 120);
                c.text_fit(wr.x + 104, wr.y + 82, &w.place, 1, theme::text_dim(), wr.w - 120);
                let dw = (wr.w - 24) / 3;
                for (i, d) in w.days.iter().take(3).enumerate() {
                    let x = wr.x + 12 + i as i32 * dw;
                    c.text_fit(x, wr.y + 104, &d.label, 1, theme::text_dim(), dw - 8);
                    let (hi, lo) = if f { (d.max_f, d.min_f) } else { (d.max_c, d.min_c) };
                    c.text_fit(x, wr.y + 118, &format!("{} / {}", hi, lo), 2, theme::text(), dw - 8);
                    c.text_fit(x, wr.y + 138, &format!("Rain {}%", d.rain), 1, theme::accent_dark(), dw - 8);
                }
            }
        }
        if let Some(nr) = nr {
            Self::card(c, nr);
            c.text(nr.x + 16, nr.y + 12, "NEWS", 2, theme::text_dim());
            let now = now_secs();
            for (i, it) in self.news.iter().take(self.headlines(c.h as i32)).enumerate() {
                let y = nr.y + NEWS_HEAD + i as i32 * NEWS_ROW;
                let lines = clamp(Canvas::wrap(&it.title, nr.w - 32, 2), 3);
                for (k, l) in lines.iter().enumerate() {
                    c.text(nr.x + 16, y + k as i32 * 18, l, 2, theme::text());
                }
                let meta = if it.ts > 0 { format!("{}  {}", it.source, ago(it.ts, now)) } else { it.source.clone() };
                c.text_fit(nr.x + 16, y + 58, &meta, 1, theme::text_dim(), nr.w - 32);
            }
        }
    }
}

fn clamp(mut lines: Vec<String>, n: usize) -> Vec<String> {
    if lines.len() > n {
        lines.truncate(n);
        let last = lines.last_mut().unwrap();
        let keep = last.chars().count().saturating_sub(2);
        *last = last.chars().take(keep).collect::<String>() + "..";
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Canned(Vec<(String, String)>);
    impl Fetcher for Canned {
        fn get(&self, url: &str) -> Result<String, String> {
            self.0.iter().find(|(u, _)| u == url).map(|(_, b)| b.clone()).ok_or_else(|| "no page".to_string())
        }
    }

    const RSS: &str = "<rss><channel><item><title>First headline that is long enough to need two lines on a card</title><link>https://x/1</link><pubDate>Sat, 28 Nov 2026 10:00:00 GMT</pubDate></item><item><title>Second</title><link>https://x/2</link></item></channel></rss>";
    const WX: &str = r#"{"current_condition":[{"temp_C":"9","temp_F":"48","FeelsLikeC":"7","FeelsLikeF":"45","humidity":"80","weatherDesc":[{"value":"Sunny"}]}],"nearest_area":[{"areaName":[{"value":"Oslo"}],"country":[{"value":"Norway"}]}],"weather":[{"date":"2026-11-28","maxtempC":"10","mintempC":"5","maxtempF":"50","mintempF":"41","hourly":[{"chanceofrain":"0","weatherDesc":[{"value":"Sunny"}]}]}]}"#;

    fn home(tag: &str) -> PathBuf {
        let h = std::env::temp_dir().join(format!("widgets-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        h
    }

    fn wait(w: &mut Widgets) {
        for _ in 0..500 {
            w.checked_ms = 0;
            w.poll();
            if !w.busy() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("download did not finish");
    }

    #[test]
    fn off_by_default_and_never_touches_the_network() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        let mut w = Widgets::with_fetcher(home("off"), Arc::new(Canned(vec![])));
        w.update(10_000);
        assert!(!w.busy());
        assert_eq!(w.hit(1280, 800, 1000, 100), None);
        let mut c = Canvas::new(1280, 800);
        c.fill(Color::rgb(1, 2, 3));
        w.draw(&mut c);
        assert_eq!(c.pixels_where(|p| p.r != 1), 0, "nothing is drawn while the widgets are off");
        settings::reset_for_tests();
    }

    #[test]
    fn fetches_when_on_caches_draws_and_opens_apps_on_click() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        let h = home("on");
        let feeds = newsdata::default_feeds();
        let mut pages: Vec<(String, String)> = feeds.iter().map(|f| (f.url.clone(), RSS.to_string())).collect();
        pages.push((weatherdata::url(""), WX.to_string()));
        let mut w = Widgets::with_fetcher(h.clone(), Arc::new(Canned(pages)));
        w.force = Some(true);
        w.update(5_000);
        assert!(w.busy());
        wait(&mut w);
        assert_eq!(w.weather.as_ref().unwrap().temp_c, 9);
        assert!(!w.news.is_empty());
        assert!(weatherdata::load_cache(&h).is_some() && !newsdata::load_cache(&h).0.is_empty(), "both are cached");
        let (wr, nr) = w.layout(1280, 800);
        let nr = nr.expect("room for headlines");
        assert_eq!(w.hit(1280, 800, wr.x + 20, wr.y + 20), Some("weather"));
        assert_eq!(w.hit(1280, 800, nr.x + 20, nr.y + 50), Some("news"));
        assert_eq!(w.hit(1280, 800, 100, 400), None);
        assert!(nr.y + nr.h < 800 - 100, "the dock stays free");
        let mut c = Canvas::new(1280, 800);
        c.fill(Color::rgb(1, 2, 3));
        w.draw(&mut c);
        assert!(c.pixels_where(|p| p.r != 1) > 5000);
        // a second update right away does nothing: the data is fresh
        w.update(60_000);
        assert!(!w.busy());
        // a small screen leaves out the news card rather than covering the dock
        assert!(w.layout(1024, 400).1.is_none());
        settings::reset_for_tests();
        let _ = std::fs::remove_dir_all(h);
    }

    #[test]
    fn failures_are_retried_only_after_a_while() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        let mut w = Widgets::with_fetcher(home("fail"), Arc::new(Canned(vec![])));
        w.force = Some(true);
        w.update(5_000);
        wait(&mut w);
        assert!(w.weather.is_none() && w.news.is_empty());
        w.checked_ms = 0;
        w.update(9_000);
        assert!(!w.busy(), "no hammering after a failure");
        let mut c = Canvas::new(1280, 800);
        w.draw(&mut c); // "No weather yet"
        settings::reset_for_tests();
    }
}
