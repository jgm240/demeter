//! Timer: a stopwatch with laps, and a countdown that notifies when it ends.
use crate::kit::{self};
use seed::{theme, ui, App, Canvas, Event, Key, Rect, Request};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Stopwatch,
    Countdown,
}

pub struct Timer {
    pub mode: Mode,
    running: bool,
    now: u64,
    started: u64,
    elapsed: u64,       // stopwatch: ms accumulated before the current run
    pub laps: Vec<u64>,
    pub minutes: u32,   // countdown length
    done: bool,
    req: Option<Request>,
}

pub fn format_ms(ms: u64) -> String {
    let (s, cs) = (ms / 1000, (ms % 1000) / 10);
    format!("{:02}:{:02}.{:02}", s / 60, s % 60, cs)
}

impl Timer {
    pub fn new() -> Self {
        Timer { mode: Mode::Stopwatch, running: false, now: 0, started: 0, elapsed: 0, laps: vec![], minutes: 5, done: false, req: None }
    }

    /// Time shown: elapsed (stopwatch) or remaining (countdown), in ms.
    pub fn shown(&self) -> u64 {
        let run = if self.running { self.now.saturating_sub(self.started) } else { 0 };
        match self.mode {
            Mode::Stopwatch => self.elapsed + run,
            Mode::Countdown => (self.minutes as u64 * 60_000).saturating_sub(self.elapsed + run),
        }
    }

    pub fn toggle(&mut self) {
        if self.running {
            self.elapsed += self.now.saturating_sub(self.started);
            self.running = false;
        } else {
            if self.mode == Mode::Countdown && self.shown() == 0 {
                self.elapsed = 0;
                self.done = false;
            }
            self.started = self.now;
            self.running = true;
        }
    }

    pub fn reset(&mut self) {
        self.running = false;
        self.elapsed = 0;
        self.laps.clear();
        self.done = false;
    }

    pub fn is_running(&self) -> bool {
        self.running
    }
}

impl Default for Timer {
    fn default() -> Self {
        Self::new()
    }
}

impl App for Timer {
    fn title(&self) -> String {
        "Timer".into()
    }
    fn size(&self) -> (u32, u32) {
        (380, 440)
    }
    fn take_request(&mut self) -> Option<Request> {
        self.req.take()
    }
    fn tick(&mut self, now: u64) -> bool {
        self.now = now;
        if self.running && self.mode == Mode::Countdown && self.shown() == 0 {
            self.running = false;
            self.elapsed = self.minutes as u64 * 60_000;
            self.done = true;
            self.req = Some(Request::Notify("Timer".into(), format!("{} minutes are up", self.minutes)));
        }
        self.running
    }
    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        kit::header(c, "Timer", if self.running { "running" } else if self.done { "done" } else { "stopped" });
        ui::segmented(c, Rect::new(10, 54, c.w as i32 - 20, 30), &["Stopwatch", "Countdown"], self.mode as usize);
        let t = format_ms(self.shown());
        let tw = Canvas::text_width(&t, 6);
        c.text((c.w as i32 - tw) / 2, 120, &t, 6, if self.done { seed::Color::rgb(214, 69, 65) } else { theme::text() });
        if self.mode == Mode::Countdown {
            let r = Rect::new(c.w as i32 / 2 - 110, 182, 220, 28);
            c.text_center(r, &format!("-   {} min   +", self.minutes), 2, theme::text_dim());
        }
        ui::button(c, Rect::new(30, 230, 150, 40), if self.running { "Pause" } else { "Start" }, true);
        ui::button(c, Rect::new(200, 230, 150, 40), if self.mode == Mode::Stopwatch { "Lap" } else { "Reset" }, false);
        for (i, l) in self.laps.iter().rev().take(5).enumerate() {
            kit::list_row(c, Rect::new(30, 286 + i as i32 * 28, c.w as i32 - 60, 26), &format!("Lap {}", self.laps.len() - i), &format_ms(*l), false);
        }
    }
    fn event(&mut self, e: &Event) {
        match *e {
            Event::Down(x, y) => {
                if let Some(i) = ui::segment_at(Rect::new(10, 54, 360, 30), 2, x, y) {
                    let m = [Mode::Stopwatch, Mode::Countdown][i];
                    if m != self.mode {
                        self.mode = m;
                        self.reset();
                    }
                } else if Rect::new(30, 230, 150, 40).contains(x, y) {
                    self.toggle();
                } else if Rect::new(200, 230, 150, 40).contains(x, y) {
                    if self.mode == Mode::Stopwatch && self.running {
                        let t = self.shown();
                        self.laps.push(t);
                    } else {
                        self.reset();
                    }
                } else if self.mode == Mode::Countdown && !self.running {
                    let r = Rect::new(190 - 110, 182, 220, 28);
                    if r.contains(x, y) {
                        if x < r.x + 70 {
                            self.minutes = self.minutes.saturating_sub(1).max(1);
                        } else if x > r.x + 150 {
                            self.minutes = (self.minutes + 1).min(180);
                        }
                        self.elapsed = 0;
                        self.done = false;
                    }
                }
            }
            Event::Key(Key::Enter) => self.toggle(),
            Event::Char(' ') => self.toggle(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats_time() {
        assert_eq!(format_ms(0), "00:00.00");
        assert_eq!(format_ms(61_230), "01:01.23");
    }
    #[test]
    fn stopwatch_runs_pauses_and_laps() {
        let mut t = Timer::new();
        t.tick(1000);
        t.toggle();
        assert!(t.tick(3500));
        assert_eq!(t.shown(), 2500);
        t.event(&Event::Down(210, 240)); // Lap while running
        assert_eq!(t.laps, vec![2500]);
        t.toggle();
        t.tick(9000);
        assert_eq!(t.shown(), 2500, "paused");
        t.toggle();
        t.tick(10_000);
        assert_eq!(t.shown(), 3500, "resumes from where it stopped");
        t.event(&Event::Down(210, 240));
        t.reset();
        assert_eq!((t.shown(), t.laps.len()), (0, 0));
    }
    #[test]
    fn countdown_ends_with_a_notification() {
        let mut t = Timer::new();
        t.event(&Event::Down(300, 69)); // Countdown tab
        assert_eq!(t.mode, Mode::Countdown);
        t.event(&Event::Down(190 - 110 + 5, 190)); // minus
        assert_eq!(t.minutes, 4);
        t.minutes = 1;
        t.tick(0);
        t.toggle();
        assert!(t.tick(30_000));
        assert_eq!(t.shown(), 30_000);
        assert!(!t.tick(60_000), "stops by itself");
        assert_eq!(t.shown(), 0);
        assert!(matches!(t.take_request(), Some(Request::Notify(..))));
        let mut c = Canvas::new(380, 440);
        t.draw(&mut c);
    }
}
