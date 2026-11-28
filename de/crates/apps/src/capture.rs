//! Capture: take screenshots now or after a delay, and open the ones you took.
use crate::kit::{self, HEAD, ROW};
use seed::{theme, ui, App, Canvas, Event, Key, Rect, Request};
use std::fs;
use std::path::{Path, PathBuf};

const DELAYS: [u64; 4] = [0, 3, 5, 10];

pub struct Capture {
    dir: PathBuf,
    shots: Vec<PathBuf>,
    delay: usize,
    deadline: Option<u64>,
    now: u64,
    sel: usize,
    last_scan: u64,
    req: Option<Request>,
}

fn scan(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.file_name().map_or(false, |n| n.to_string_lossy().starts_with("Screenshot")) && p.extension().map_or(false, |e| e == "png")).collect())
        .unwrap_or_default();
    v.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    v
}

impl Capture {
    pub fn new(home: PathBuf) -> Self {
        let shots = scan(&home);
        Capture { dir: home, shots, delay: 1, deadline: None, now: 0, sel: 0, last_scan: 0, req: None }
    }
    pub fn count(&self) -> usize {
        self.shots.len()
    }
    pub fn counting_down(&self) -> bool {
        self.deadline.is_some()
    }
    fn begin(&mut self) {
        let secs = DELAYS[self.delay];
        if secs == 0 {
            self.req = Some(Request::Screenshot);
        } else {
            self.deadline = Some(self.now + secs * 1000);
        }
    }
}

impl App for Capture {
    fn title(&self) -> String {
        "Capture".into()
    }
    fn size(&self) -> (u32, u32) {
        (460, 440)
    }
    fn take_request(&mut self) -> Option<Request> {
        self.req.take()
    }
    fn tick(&mut self, now: u64) -> bool {
        self.now = now;
        if let Some(d) = self.deadline {
            if now >= d {
                self.deadline = None;
                self.req = Some(Request::Screenshot);
                self.last_scan = 0; // look for the new file soon
            }
        }
        if now >= self.last_scan + 2000 {
            self.last_scan = now.max(1);
            self.shots = scan(&self.dir);
        }
        self.deadline.is_some()
    }
    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        kit::header(c, "Capture", &format!("{} saved", self.shots.len()));
        c.text(14, HEAD + 6, "Delay", 2, theme::text_dim());
        ui::segmented(c, Rect::new(84, HEAD + 2, 240, 28), &["Now", "3 s", "5 s", "10 s"], self.delay);
        let label = match self.deadline {
            Some(d) => format!("{}", (d.saturating_sub(self.now) / 1000) + 1),
            None => "Capture".into(),
        };
        ui::button(c, Rect::new(336, HEAD + 2, c.w as i32 - 346, 28), &label, true);
        for (i, p) in self.shots.iter().take(((c.h as i32 - HEAD - 50) / ROW).max(1) as usize).enumerate() {
            let r = Rect::new(10, HEAD + 44 + i as i32 * ROW, c.w as i32 - 20, ROW - 2);
            kit::list_row(c, r, &p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), "open", i == self.sel);
        }
        if self.shots.is_empty() {
            c.text(20, HEAD + 54, "Ctrl+Shift+S also takes a screenshot", 2, theme::text_dim());
        }
    }
    fn event(&mut self, e: &Event) {
        match *e {
            Event::Down(x, y) => {
                if let Some(i) = ui::segment_at(Rect::new(84, HEAD + 2, 240, 28), 4, x, y) {
                    self.delay = i;
                } else if Rect::new(336, HEAD + 2, 100, 28).contains(x, y) && self.deadline.is_none() {
                    self.begin();
                } else if y >= HEAD + 44 {
                    let i = ((y - HEAD - 44) / ROW) as usize;
                    if let Some(p) = self.shots.get(i) {
                        self.sel = i;
                        self.req = Some(Request::OpenFile(p.clone()));
                    }
                }
            }
            Event::Key(Key::Enter) => self.begin(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captures_now_or_after_a_countdown_and_opens_past_shots() {
        let d = std::env::temp_dir().join(format!("capture-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("Screenshot-001.png"), "x").unwrap();
        fs::write(d.join("Screenshot-002.png"), "x").unwrap();
        fs::write(d.join("other.png"), "x").unwrap();
        let mut c = Capture::new(d.clone());
        assert_eq!(c.count(), 2);
        c.event(&Event::Down(100, HEAD + 10)); // "Now"
        c.event(&Event::Down(350, HEAD + 10));
        assert_eq!(c.take_request(), Some(Request::Screenshot));
        c.event(&Event::Down(180, HEAD + 10)); // 5 s
        c.tick(1000);
        c.event(&Event::Down(350, HEAD + 10));
        assert!(c.counting_down() && c.take_request().is_none());
        assert!(c.tick(3000));
        assert!(!c.tick(6000));
        assert_eq!(c.take_request(), Some(Request::Screenshot));
        c.event(&Event::Down(50, HEAD + 50));
        assert_eq!(c.take_request(), Some(Request::OpenFile(d.join("Screenshot-002.png"))), "newest first");
        let mut cv = Canvas::new(460, 440);
        c.draw(&mut cv);
        let _ = fs::remove_dir_all(d);
    }
}
