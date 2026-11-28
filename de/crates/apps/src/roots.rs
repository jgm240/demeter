//! Roots: a system monitor. Processes (via `ps`), memory, load and CPU, refreshed every second.
use crate::kit::{self, HEAD, ROW};
use seed::{theme, ui, App, Canvas, Event, Key, Rect};
use std::process::Command;

#[derive(Clone, Debug, PartialEq)]
pub struct Proc {
    pub pid: u32,
    pub cpu: f32,
    pub rss_kb: u64,
    pub name: String,
}

/// Parse `ps -Ao pid=,pcpu=,rss=,comm=` output.
pub fn parse_ps(text: &str) -> Vec<Proc> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let (pid, cpu, rss) = (it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next()?.parse().ok()?);
            let name = it.collect::<Vec<_>>().join(" ");
            let name = name.rsplit('/').next().unwrap_or("").to_string();
            Some(Proc { pid, cpu, rss_kb: rss, name })
        })
        .collect()
}

/// (total, available) in KB from /proc/meminfo text.
pub fn parse_meminfo(text: &str) -> Option<(u64, u64)> {
    let get = |k: &str| text.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u64>().ok());
    Some((get("MemTotal:")?, get("MemAvailable:")?))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort {
    Cpu,
    Memory,
    Name,
}

pub struct Roots {
    procs: Vec<Proc>,
    mem: Option<(u64, u64)>,
    load: String,
    sort: Sort,
    sel: Option<u32>,
    off: usize,
    last: u64,
    pub message: String,
}

impl Roots {
    pub fn new() -> Self {
        let mut r = Roots { procs: vec![], mem: None, load: String::new(), sort: Sort::Cpu, sel: None, off: 0, last: 0, message: String::new() };
        r.refresh();
        r
    }

    pub fn from_snapshot(ps: &str, meminfo: &str, load: &str) -> Self {
        let mut r = Roots { procs: parse_ps(ps), mem: parse_meminfo(meminfo), load: load.into(), sort: Sort::Cpu, sel: None, off: 0, last: 0, message: String::new() };
        r.resort();
        r
    }

    fn refresh(&mut self) {
        if let Some(t) = kit::run("ps", &["-Ao", "pid=,pcpu=,rss=,comm="]) {
            self.procs = parse_ps(&t);
        }
        self.mem = std::fs::read_to_string("/proc/meminfo").ok().and_then(|t| parse_meminfo(&t));
        self.load = std::fs::read_to_string("/proc/loadavg").map(|s| s.split_whitespace().take(3).collect::<Vec<_>>().join(" ")).unwrap_or_default();
        self.resort();
    }

    fn resort(&mut self) {
        match self.sort {
            Sort::Cpu => self.procs.sort_by(|a, b| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal).then(b.rss_kb.cmp(&a.rss_kb))),
            Sort::Memory => self.procs.sort_by(|a, b| b.rss_kb.cmp(&a.rss_kb)),
            Sort::Name => self.procs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        }
    }

    pub fn procs(&self) -> &[Proc] {
        &self.procs
    }

    fn visible(&self, h: i32) -> usize {
        ((h - HEAD - 96 - 44) / ROW).max(1) as usize
    }

    fn quit_selected(&mut self) {
        let Some(pid) = self.sel else { return };
        if pid == std::process::id() || pid <= 1 {
            self.message = "That process is needed; not stopping it".into();
            return;
        }
        let ok = Command::new("kill").arg("-TERM").arg(pid.to_string()).status().map(|s| s.success()).unwrap_or(false);
        self.message = if ok { format!("Asked process {} to quit", pid) } else { format!("Could not stop {} (not yours?)", pid) };
    }
}

impl Default for Roots {
    fn default() -> Self {
        Self::new()
    }
}

impl App for Roots {
    fn title(&self) -> String {
        "Roots".into()
    }
    fn size(&self) -> (u32, u32) {
        (560, 520)
    }
    fn tick(&mut self, now: u64) -> bool {
        if now >= self.last + 1000 || self.last == 0 {
            self.last = now.max(1);
            self.refresh();
        }
        true
    }
    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        kit::header(c, "Roots", &format!("{} processes", self.procs.len()));
        let card = Rect::new(10, HEAD + 4, c.w as i32 - 20, 84);
        ui::card(c, card);
        match self.mem {
            Some((t, a)) => {
                let used = t.saturating_sub(a);
                c.text(card.x + 16, card.y + 12, &format!("Memory {} of {}", kit::fmt_bytes(used * 1024), kit::fmt_bytes(t * 1024)), 2, theme::text());
                kit::bar(c, Rect::new(card.x + 16, card.y + 36, card.w - 32, 12), used as f32 / t.max(1) as f32, theme::accent());
            }
            None => {
                let total: u64 = self.procs.iter().map(|p| p.rss_kb).sum();
                c.text(card.x + 16, card.y + 12, &format!("Memory in use by apps: {}", kit::fmt_bytes(total * 1024)), 2, theme::text());
            }
        }
        let cpu: f32 = self.procs.iter().map(|p| p.cpu).sum();
        let load = if self.load.is_empty() { format!("CPU {:.0}%", cpu) } else { format!("Load {}   CPU {:.0}%", self.load, cpu) };
        c.text(card.x + 16, card.y + 58, &load, 2, theme::text_dim());
        // sort tabs
        let tabs = Rect::new(10, HEAD + 96, 252, 28);
        ui::segmented(c, tabs, &["CPU", "Memory", "Name"], self.sort as usize);
        let top = HEAD + 96 + 34;
        let n = self.visible(c.h as i32);
        for (i, p) in self.procs.iter().skip(self.off).take(n).enumerate() {
            let r = Rect::new(10, top + i as i32 * ROW, c.w as i32 - 20, ROW - 2);
            list_row_proc(c, r, p, self.sel == Some(p.pid));
        }
        let foot = Rect::new(10, c.h as i32 - 40, 150, 30);
        ui::button(c, foot, "Quit process", self.sel.is_some());
        c.text(foot.x + foot.w + 14, foot.y + 8, &kit::truncate(&self.message, 28), 2, theme::text_dim());
    }
    fn event(&mut self, e: &Event) {
        let h = self.size().1 as i32;
        match *e {
            Event::Down(x, y) => {
                let tabs = Rect::new(10, HEAD + 96, 252, 28);
                if let Some(i) = ui::segment_at(tabs, 3, x, y) {
                    self.sort = [Sort::Cpu, Sort::Memory, Sort::Name][i];
                    self.resort();
                    return;
                }
                let top = HEAD + 96 + 34;
                if y >= top && y < top + self.visible(h) as i32 * ROW {
                    let i = ((y - top) / ROW) as usize + self.off;
                    self.sel = self.procs.get(i).map(|p| p.pid);
                } else if Rect::new(10, h - 40, 150, 30).contains(x, y) {
                    self.quit_selected();
                }
            }
            Event::Scroll(_, _, d) => {
                let (total, vis) = (self.procs.len(), self.visible(h));
                kit::scroll(&mut self.off, d, total, vis);
            }
            Event::Key(Key::Down) | Event::Key(Key::Up) => {
                let i = self.sel.and_then(|s| self.procs.iter().position(|p| p.pid == s)).map_or(0, |i| if matches!(e, Event::Key(Key::Down)) { (i + 1).min(self.procs.len().saturating_sub(1)) } else { i.saturating_sub(1) });
                self.sel = self.procs.get(i).map(|p| p.pid);
            }
            _ => {}
        }
    }
}

fn list_row_proc(c: &mut Canvas, r: Rect, p: &Proc, selected: bool) {
    kit::list_row(c, r, &format!("{}  ({})", p.name, p.pid), &format!("{:>5.1}%  {}", p.cpu, kit::fmt_bytes(p.rss_kb * 1024)), selected);
}

#[cfg(test)]
mod tests {
    use super::*;

    const PS: &str = "    1  0.0  1200 /sbin/init\n  42 12.5 51200 /usr/bin/firefox\n  77  0.3  8000 bash\ngarbage line\n";

    #[test]
    fn parses_ps_and_meminfo() {
        let p = parse_ps(PS);
        assert_eq!(p.len(), 3);
        assert_eq!(p[1], Proc { pid: 42, cpu: 12.5, rss_kb: 51200, name: "firefox".into() });
        assert_eq!(parse_meminfo("MemTotal:  2000000 kB\nMemFree: 1 kB\nMemAvailable:  500000 kB\n"), Some((2000000, 500000)));
        assert_eq!(parse_meminfo("nothing"), None);
    }

    #[test]
    fn sorting_selection_and_drawing() {
        let mut r = Roots::from_snapshot(PS, "MemTotal: 1000 kB\nMemAvailable: 400 kB\n", "0.1 0.2 0.3");
        assert_eq!(r.procs()[0].name, "firefox", "highest CPU first");
        let tabs_y = HEAD + 96 + 10;
        r.event(&Event::Down(10 + 126 + 10, tabs_y)); // Memory tab? (second of three)
        r.event(&Event::Down(10 + 252 - 10, tabs_y)); // Name tab
        assert_eq!(r.procs()[0].name, "bash");
        let top = HEAD + 96 + 34;
        r.event(&Event::Down(50, top + 5));
        assert_eq!(r.sel, Some(r.procs()[0].pid));
        r.event(&Event::Key(Key::Down));
        assert_eq!(r.sel, Some(r.procs()[1].pid));
        r.sel = Some(1);
        r.quit_selected();
        assert!(r.message.contains("needed"), "never stops init");
        let mut c = Canvas::new(560, 520);
        r.draw(&mut c);
        assert!(r.tick(5000));
    }
}
