//! Disks: how full each mounted disk is (from `df`), refreshed every few seconds.
use crate::kit::{self, HEAD, ROW};
use seed::{theme, ui, App, Canvas, Event, Rect};

#[derive(Clone, Debug, PartialEq)]
pub struct Fs {
    pub device: String,
    pub mount: String,
    pub total: u64,
    pub used: u64,
}

/// Parse `df -Pk` output (POSIX format, 1K blocks). Pseudo file systems are skipped.
pub fn parse_df(text: &str) -> Vec<Fs> {
    text.lines()
        .skip(1)
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            if f.len() < 6 {
                return None;
            }
            let (total, used): (u64, u64) = (f[1].parse().ok()?, f[2].parse().ok()?);
            let dev = f[0];
            if total == 0 || ["tmpfs", "devtmpfs", "udev", "overlay", "map", "none"].contains(&dev) || f[5].starts_with("/System/Volumes/") && !f[5].ends_with("Data") {
                return None;
            }
            Some(Fs { device: dev.to_string(), mount: f[5..].join(" "), total: total * 1024, used: used * 1024 })
        })
        .collect()
}

pub struct Disks {
    fs: Vec<Fs>,
    last: u64,
}

impl Disks {
    pub fn new() -> Self {
        let mut d = Disks { fs: vec![], last: 0 };
        d.refresh();
        d
    }
    pub fn from_df(text: &str) -> Self {
        Disks { fs: parse_df(text), last: 0 }
    }
    fn refresh(&mut self) {
        if let Some(t) = kit::run("df", &["-Pk"]) {
            self.fs = parse_df(&t);
        }
    }
}

impl Default for Disks {
    fn default() -> Self {
        Self::new()
    }
}

impl App for Disks {
    fn title(&self) -> String {
        "Disks".into()
    }
    fn size(&self) -> (u32, u32) {
        (520, 400)
    }
    fn tick(&mut self, now: u64) -> bool {
        if now >= self.last + 5000 || self.last == 0 {
            self.last = now.max(1);
            self.refresh();
        }
        false
    }
    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        kit::header(c, "Disks", &format!("{} volumes", self.fs.len()));
        for (i, f) in self.fs.iter().take(((c.h as i32 - HEAD) / (ROW * 2 + 14)).max(1) as usize).enumerate() {
            let r = Rect::new(10, HEAD + 4 + i as i32 * (ROW * 2 + 14), c.w as i32 - 20, ROW * 2 + 6);
            ui::card(c, r);
            c.text(r.x + 16, r.y + 10, &kit::truncate(&f.mount, 22), 2, theme::text());
            let size = format!("{} of {}", kit::fmt_bytes(f.used), kit::fmt_bytes(f.total));
            c.text(r.x + r.w - Canvas::text_width(&size, 2) - 16, r.y + 10, &size, 2, theme::text_dim());
            let frac = f.used as f32 / f.total.max(1) as f32;
            kit::bar(c, Rect::new(r.x + 16, r.y + 38, r.w - 32, 12), frac, if frac > 0.9 { seed::Color::rgb(214, 69, 65) } else { theme::accent() });
        }
    }
    fn event(&mut self, _: &Event) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    const DF: &str = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/vda2 1000 400 600 40% /\ntmpfs 500 0 500 0% /dev/shm\n/dev/vda1 200 50 150 25% /boot/efi\nweird 0 0 0 0% /x\nshort line\n";
    #[test]
    fn parses_df_skipping_pseudo_filesystems() {
        let v = parse_df(DF);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0], Fs { device: "/dev/vda2".into(), mount: "/".into(), total: 1000 * 1024, used: 400 * 1024 });
        assert_eq!(v[1].mount, "/boot/efi");
    }
    #[test]
    fn draws() {
        let mut d = Disks::from_df(DF);
        let mut c = Canvas::new(520, 400);
        d.draw(&mut c);
        assert!(!d.tick(10));
    }
}
