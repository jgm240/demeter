//! News: headlines from the feeds you follow (BBC, NPR, The Guardian, Deutsche Welle, ... or any
//! RSS/Atom address), a reading pane, and an offline copy of the last download.
use crate::kit::{self, HEAD};
use crate::net::{self, Fetcher};
use crate::newsdata::{self, ago, now_secs, Feed, Item};
use seed::{theme, ui, App, Canvas, Event, Key, Rect};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

/// A cached download older than this is refreshed when the app opens.
pub const STALE_SECS: i64 = 15 * 60;
const W: i32 = 960;
const H: i32 = 560;
const SIDE: Rect = Rect { x: 10, y: HEAD + 4, w: 216, h: H - HEAD - 14 };
const LIST: Rect = Rect { x: 236, y: HEAD + 4, w: 340, h: H - HEAD - 14 };
const READER: Rect = Rect { x: 586, y: HEAD + 4, w: W - 596, h: H - HEAD - 14 };
const ROW: i32 = 82;
const FEED_ROW: i32 = 30;

type Reply = (Vec<Item>, Vec<String>);

pub struct News {
    home: PathBuf,
    fetcher: Arc<dyn Fetcher>,
    pub feeds: Vec<Feed>,
    pub items: Vec<Item>,
    pub fetched: i64,
    /// Index into `feeds` of the feed shown, or all.
    pub filter: Option<usize>,
    /// Index into the shown list.
    pub sel: Option<usize>,
    off: usize,
    pub input: String,
    pub msg: String,
    rx: Option<Receiver<Reply>>,
}

impl News {
    pub fn new(home: PathBuf) -> Self {
        Self::with_fetcher(home, net::default_fetcher())
    }

    pub fn with_fetcher(home: PathBuf, fetcher: Arc<dyn Fetcher>) -> Self {
        let (items, fetched) = newsdata::load_cache(&home);
        let mut n = News { feeds: newsdata::load_feeds(&home), home, fetcher, items, fetched, filter: None, sel: None, off: 0, input: String::new(), msg: String::new(), rx: None };
        if n.items.is_empty() || now_secs() - n.fetched > STALE_SECS {
            n.refresh();
        }
        n
    }

    pub fn refresh(&mut self) {
        if self.rx.is_some() || self.feeds.is_empty() {
            return;
        }
        let (tx, rx) = channel();
        let (f, feeds) = (self.fetcher.clone(), self.feeds.clone());
        std::thread::spawn(move || {
            let _ = tx.send(newsdata::refresh(f.as_ref(), &feeds, 20));
        });
        self.rx = Some(rx);
        self.msg = "Updating...".into();
    }

    pub fn finish(&mut self) {
        while self.rx.is_some() {
            self.poll();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        match rx.try_recv() {
            Ok((items, errors)) => {
                self.rx = None;
                if items.is_empty() {
                    self.msg = errors.first().cloned().unwrap_or_else(|| "No stories".into());
                    return;
                }
                self.items = items;
                self.fetched = now_secs();
                newsdata::save_cache(&self.home, &self.items, self.fetched);
                self.sel = None;
                self.off = 0;
                self.msg = match errors.len() {
                    0 => "Updated".into(),
                    1 => format!("1 feed failed: {}", errors[0]),
                    n => format!("{} feeds failed: {}", n, errors[0]),
                };
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(_) => self.rx = None,
        }
    }

    /// Indexes into `items` of the stories being shown.
    pub fn shown(&self) -> Vec<usize> {
        let name = self.filter.and_then(|f| self.feeds.get(f)).map(|f| f.name.as_str());
        (0..self.items.len()).filter(|&i| name.map_or(true, |n| self.items[i].source == n)).collect()
    }

    fn visible() -> usize {
        (LIST.h / ROW) as usize
    }

    fn selected_item(&self) -> Option<&Item> {
        let s = self.shown();
        self.sel.and_then(|i| s.get(i)).map(|&i| &self.items[i])
    }

    fn side_row(i: usize) -> Rect {
        Rect::new(SIDE.x + 6, SIDE.y + 6 + i as i32 * FEED_ROW, SIDE.w - 12, FEED_ROW - 2)
    }
    fn input_rect() -> Rect {
        Rect::new(SIDE.x + 6, SIDE.y + SIDE.h - 84, SIDE.w - 12, 32)
    }
    fn refresh_rect() -> Rect {
        Rect::new(SIDE.x + 6, SIDE.y + SIDE.h - 44, SIDE.w - 12, 34)
    }
    fn open_rect() -> Rect {
        Rect::new(READER.x + 12, READER.y + READER.h - 46, 132, 34)
    }
    fn copy_rect() -> Rect {
        Rect::new(READER.x + 152, READER.y + READER.h - 46, 132, 34)
    }

    fn add_feed(&mut self) {
        match newsdata::add_feed(&mut self.feeds, &self.input) {
            Ok(name) => {
                self.msg = format!("Added {}", name);
                self.input.clear();
                newsdata::save_feeds(&self.home, &self.feeds);
                self.refresh();
            }
            Err(e) => self.msg = e,
        }
    }

    fn remove_feed(&mut self, i: usize) {
        if i >= self.feeds.len() {
            return;
        }
        let gone = self.feeds.remove(i);
        newsdata::save_feeds(&self.home, &self.feeds);
        self.items.retain(|it| it.source != gone.name);
        newsdata::save_cache(&self.home, &self.items, self.fetched);
        self.filter = None;
        self.sel = None;
        self.msg = format!("Removed {}", gone.name);
    }

    fn move_sel(&mut self, d: i32) {
        let n = self.shown().len() as i32;
        if n == 0 {
            return;
        }
        let cur = self.sel.map_or(if d > 0 { -1 } else { n }, |s| s as i32);
        let next = (cur + d).clamp(0, n - 1) as usize;
        self.sel = Some(next);
        let vis = Self::visible();
        if next < self.off {
            self.off = next;
        } else if next >= self.off + vis {
            self.off = next + 1 - vis;
        }
    }
}

impl App for News {
    fn title(&self) -> String {
        "News".into()
    }
    fn size(&self) -> (u32, u32) {
        (W as u32, H as u32)
    }
    fn tick(&mut self, _now: u64) -> bool {
        self.poll();
        self.rx.is_some()
    }

    fn draw(&mut self, c: &mut Canvas) {
        self.poll();
        c.fill(theme::bg());
        let now = now_secs();
        let shown = self.shown();
        let chip = if self.rx.is_some() { "updating...".to_string() } else if self.fetched > 0 { format!("{} stories, {}", self.items.len(), ago(self.fetched, now)) } else { "no stories yet".into() };
        kit::header(c, "News", &chip);

        // sidebar: feeds
        ui::card(c, SIDE);
        for i in 0..=self.feeds.len() {
            let r = Self::side_row(i);
            let on = self.filter == if i == 0 { None } else { Some(i - 1) };
            if on {
                c.rrect(r, 10, theme::accent_soft());
            }
            let label = if i == 0 { "All stories" } else { &self.feeds[i - 1].name };
            c.text_fit(r.x + 10, r.y + 7, label, 2, if on { theme::accent_dark() } else { theme::text() }, r.w - if i == 0 { 20 } else { 36 });
            if i > 0 {
                c.text(r.x + r.w - 20, r.y + 7, "x", 2, theme::text_dim());
            }
        }
        let ir = Self::input_rect();
        ui::pill(c, ir, theme::surface());
        c.rrect_stroke(ir, 16, if self.input.is_empty() { theme::border() } else { theme::accent() });
        if self.input.is_empty() {
            c.text_fit(ir.x + 12, ir.y + 9, "Add a feed...", 2, theme::text_dim(), ir.w - 24);
        } else {
            let end = c.text_fit(ir.x + 12, ir.y + 9, &self.input, 2, theme::text(), ir.w - 24);
            c.fill_rect(Rect::new(end + 1, ir.y + 8, 2, 16), theme::accent());
        }
        ui::button(c, Self::refresh_rect(), "Refresh", false);

        // story list
        ui::card(c, LIST);
        if shown.is_empty() {
            let msg = if self.rx.is_some() { "Fetching headlines..." } else if self.feeds.is_empty() { "Add a feed on the left" } else { "No stories to show" };
            c.text_center_fit(Rect::new(LIST.x, LIST.y, LIST.w, 80), msg, 2, theme::text_dim(), 12);
        }
        for (slot, &idx) in shown.iter().skip(self.off).take(Self::visible()).enumerate() {
            let it = &self.items[idx];
            let r = Rect::new(LIST.x + 6, LIST.y + 6 + slot as i32 * ROW, LIST.w - 12, ROW - 4);
            if self.sel == Some(self.off + slot) {
                c.rrect(r, 12, theme::accent_soft());
            }
            let lines = kit::clamp_lines(Canvas::wrap(&it.title, r.w - 20, 2), 3);
            for (k, l) in lines.iter().enumerate() {
                c.text(r.x + 10, r.y + 6 + k as i32 * 18, l, 2, theme::text());
            }
            let meta = if it.ts > 0 { format!("{}  {}", it.source, ago(it.ts, now)) } else { it.source.clone() };
            c.text_fit(r.x + 10, r.y + 64, &meta, 1, theme::text_dim(), r.w - 20);
        }

        // reading pane
        ui::card(c, READER);
        match self.selected_item().cloned() {
            None => c.text_center_fit(READER, "Choose a story to read", 2, theme::text_dim(), 16),
            Some(it) => {
                let mw = READER.w - 28;
                let title = kit::clamp_lines(Canvas::wrap(&it.title, mw, 2), 5);
                let mut y = READER.y + 14;
                for l in &title {
                    c.text(READER.x + 14, y, l, 2, theme::text());
                    y += 20;
                }
                let meta = if it.ts > 0 { format!("{}  {}", it.source, ago(it.ts, now)) } else { it.source.clone() };
                c.text_fit(READER.x + 14, y + 4, &meta, 1, theme::accent_dark(), mw);
                y += 24;
                let room = ((Self::open_rect().y - 10 - y) / 18).max(0) as usize;
                let text = if it.summary.is_empty() { "(This feed sends only headlines.)".to_string() } else { it.summary.clone() };
                for l in kit::clamp_lines(Canvas::wrap(&text, mw, 2), room) {
                    c.text(READER.x + 14, y, &l, 2, theme::text_dim());
                    y += 18;
                }
                ui::button(c, Self::open_rect(), "Open link", true);
                ui::button(c, Self::copy_rect(), "Copy link", false);
            }
        }
        if !self.msg.is_empty() && self.rx.is_none() {
            c.text_fit(LIST.x + 4, H - 10, &self.msg, 1, theme::text_dim(), W - LIST.x - 10);
        }
    }

    fn event(&mut self, e: &Event) {
        match *e {
            Event::Char(ch) if !ch.is_control() && self.input.chars().count() < 200 => self.input.push(ch),
            Event::Key(Key::Backspace) => {
                self.input.pop();
            }
            Event::Key(Key::Enter) => {
                if !self.input.trim().is_empty() {
                    self.add_feed();
                }
            }
            Event::Key(Key::Down) => self.move_sel(1),
            Event::Key(Key::Up) => self.move_sel(-1),
            Event::Shortcut(seed::Shortcut::Paste) => {
                let clip = seed::clipboard::get();
                self.input.extend(clip.lines().next().unwrap_or("").trim().chars().filter(|c| !c.is_control()).take(200));
            }
            Event::Scroll(x, y, d) if LIST.contains(x, y) => {
                let total = self.shown().len();
                kit::scroll(&mut self.off, d, total, Self::visible());
            }
            Event::Down(x, y) => {
                if Self::refresh_rect().contains(x, y) {
                    self.refresh();
                } else if SIDE.contains(x, y) {
                    for i in 0..=self.feeds.len() {
                        let r = Self::side_row(i);
                        if r.contains(x, y) {
                            if i > 0 && x >= r.x + r.w - 28 {
                                self.remove_feed(i - 1);
                            } else {
                                self.filter = if i == 0 { None } else { Some(i - 1) };
                                self.sel = None;
                                self.off = 0;
                            }
                            break;
                        }
                    }
                } else if LIST.contains(x, y) && y >= LIST.y + 6 {
                    let slot = ((y - LIST.y - 6) / ROW) as usize;
                    let i = self.off + slot;
                    if slot < Self::visible() && i < self.shown().len() {
                        self.sel = Some(i);
                    }
                } else if let Some(it) = self.selected_item().cloned() {
                    if Self::open_rect().contains(x, y) {
                        self.msg = if kit::open_url(&it.link) { "Opened in your browser".into() } else { "Could not open a browser; use Copy link".into() };
                    } else if Self::copy_rect().contains(x, y) {
                        seed::clipboard::set(&it.link);
                        self.msg = "Link copied".into();
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Fake;

    const A: &str = "<rss><channel><item><title>Alpha story about a very long headline that wraps over lines</title><description>Alpha body text.</description><link>https://a/1</link><pubDate>Sat, 28 Nov 2026 10:00:00 GMT</pubDate></item><item><title>Alpha two</title><link>https://a/2</link><pubDate>Sat, 28 Nov 2026 09:00:00 GMT</pubDate></item></channel></rss>";
    const B: &str = "<rss><channel><item><title>Beta one</title><description>Beta body.</description><link>https://b/1</link><pubDate>Sat, 28 Nov 2026 11:00:00 GMT</pubDate></item></channel></rss>";

    fn feeds() -> Vec<Feed> {
        vec![Feed { name: "Alpha".into(), url: "https://a/rss".into() }, Feed { name: "Beta".into(), url: "https://b/rss".into() }]
    }
    fn fetcher() -> Arc<dyn Fetcher> {
        Arc::new(Fake(vec![("https://a/rss".into(), Ok(A.into())), ("https://b/rss".into(), Ok(B.into())), ("https://c/rss".into(), Err("HTTP 404".into()))]))
    }
    fn app(tag: &str) -> (News, PathBuf) {
        let h = std::env::temp_dir().join(format!("newsapp-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        newsdata::save_feeds(&h, &feeds());
        let mut n = News::with_fetcher(h.clone(), fetcher());
        n.finish();
        (n, h)
    }
    fn click(n: &mut News, r: Rect) {
        n.event(&Event::Down(r.x + 4, r.y + 4));
    }

    #[test]
    fn loads_merges_sorts_and_caches() {
        let (mut n, h) = app("a");
        assert_eq!(n.items.len(), 3);
        assert_eq!(n.items[0].title, "Beta one", "newest first");
        assert_eq!(n.msg, "Updated");
        assert_eq!(newsdata::load_cache(&h).0.len(), 3);
        let mut c = Canvas::new(960, 560);
        n.draw(&mut c);
        // a fresh cache needs no download
        let m = News::with_fetcher(h.clone(), Arc::new(Fake(vec![])));
        assert!(m.rx.is_none() && m.items.len() == 3);
        let _ = std::fs::remove_dir_all(h);
    }

    #[test]
    fn choosing_a_feed_and_reading_a_story() {
        let (mut n, h) = app("b");
        click(&mut n, News::side_row(1)); // Alpha
        assert_eq!(n.shown().len(), 2);
        n.event(&Event::Down(LIST.x + 20, LIST.y + 20));
        assert_eq!(n.selected_item().unwrap().link, "https://a/1");
        let mut c = Canvas::new(960, 560);
        n.draw(&mut c);
        n.event(&Event::Key(Key::Down));
        assert_eq!(n.selected_item().unwrap().title, "Alpha two");
        click(&mut n, News::copy_rect());
        assert_eq!(n.msg, "Link copied");
        click(&mut n, News::side_row(0));
        assert_eq!(n.shown().len(), 3);
        n.draw(&mut c);
        let _ = std::fs::remove_dir_all(h);
    }

    #[test]
    fn adding_and_removing_feeds_and_reporting_failures() {
        let (mut n, h) = app("c");
        for ch in "https://c/rss".chars() {
            n.event(&Event::Char(ch));
        }
        n.event(&Event::Key(Key::Enter));
        n.finish();
        assert_eq!(n.feeds.len(), 3);
        assert!(n.msg.starts_with("1 feed failed"), "{}", n.msg);
        assert_eq!(newsdata::load_feeds(&h).len(), 3, "the list is saved");
        for ch in "nonsense".chars() {
            n.event(&Event::Char(ch));
        }
        n.event(&Event::Key(Key::Enter));
        assert!(n.msg.starts_with("Type a web address"));
        n.input.clear();
        let r = News::side_row(2); // Beta's x
        n.event(&Event::Down(r.x + r.w - 10, r.y + 5));
        assert_eq!(n.feeds.len(), 2);
        assert!(n.items.iter().all(|i| i.source != "Beta"));
        let _ = std::fs::remove_dir_all(h);
    }

    #[test]
    fn scrolling_and_failed_refresh_keep_what_we_have() {
        let (mut n, h) = app("d");
        n.fetcher = Arc::new(Fake(vec![]));
        n.refresh();
        n.finish();
        assert_eq!(n.items.len(), 3, "a failed refresh keeps the old stories");
        assert!(n.msg.contains("no page"), "{}", n.msg);
        n.event(&Event::Scroll(LIST.x + 5, LIST.y + 5, 3));
        n.event(&Event::Key(Key::Up));
        let mut c = Canvas::new(960, 560);
        n.draw(&mut c);
        let _ = std::fs::remove_dir_all(h);
    }
}
