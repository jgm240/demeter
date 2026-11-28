//! diomedes running as the guest's display + input server on Linux: renders the shell into
//! /dev/fb0 and feeds it events from /dev/input/event*. Everything here is plain std.
use crate::bundle;
use crate::fbdev::{self, FbInfo};
use crate::input::{self, Input, Raw};
use crate::shell::{Action, Shell};
use seed::{Canvas, Color, Rect};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub struct Config {
    pub apps_dir: PathBuf,
    pub home: PathBuf,
    pub fb_sysfs: PathBuf,
    pub fb_dev: PathBuf,
    pub input_dir: PathBuf,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            apps_dir: "/Applications".into(),
            home: "/home".into(),
            fb_sysfs: "/sys/class/graphics/fb0".into(),
            fb_dev: "/dev/fb0".into(),
            input_dir: "/dev/input".into(),
        }
    }
}

/// "HH:MM UTC" from the system clock (the guest has no timezone database).
pub fn clock_text(now: SystemTime) -> String {
    clock_text_for(now, true)
}

/// Like `clock_text`, as "1:05 PM UTC" when `h24` is false.
pub fn clock_text_for(now: SystemTime, h24: bool) -> String {
    let s = now.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (h, m) = ((s / 3600) % 24, (s / 60) % 60);
    if h24 {
        format!("{:02}:{:02} UTC", h, m)
    } else {
        format!("{}:{:02} {} UTC", if h % 12 == 0 { 12 } else { h % 12 }, m, if h < 12 { "AM" } else { "PM" })
    }
}

/// A small arrow pointer drawn over the finished frame.
pub fn draw_cursor(c: &mut Canvas, x: i32, y: i32) {
    for i in 0..18 {
        let w = (i / 2 + 2).min(11);
        c.fill_rect(Rect::new(x, y + i, w + 2, 1), Color::rgb(0, 0, 0));
    }
    for i in 0..16 {
        let w = (i / 2 + 1).min(10);
        c.fill_rect(Rect::new(x + 1, y + 1 + i, w, 1), Color::rgb(255, 255, 255));
    }
}

fn wait_for_fb(cfg: &Config, secs: u64) -> io::Result<FbInfo> {
    let deadline = Instant::now() + Duration::from_secs(secs);
    loop {
        match fbdev::read_info(&cfg.fb_sysfs) {
            Ok(i) if i.w > 0 && cfg.fb_dev.exists() => return Ok(i),
            Err(e) if Instant::now() > deadline => return Err(e),
            _ if Instant::now() > deadline => return Err(io::Error::new(io::ErrorKind::NotFound, "framebuffer never appeared")),
            _ => thread::sleep(Duration::from_millis(200)),
        }
    }
}

/// Watch /dev/input for event devices and forward their records; new devices are picked up
/// every second (virtio input devices can appear after the modules load).
fn spawn_input_watcher(dir: PathBuf, tx: mpsc::Sender<Raw>) {
    thread::spawn(move || {
        let mut open: HashSet<String> = HashSet::new();
        loop {
            if let Ok(rd) = fs::read_dir(&dir) {
                for e in rd.filter_map(|e| e.ok()) {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if name.starts_with("event") && !open.contains(&name) {
                        if let Ok(mut f) = File::open(e.path()) {
                            open.insert(name.clone());
                            eprintln!("diomedes: input device {}", name);
                            let tx = tx.clone();
                            thread::spawn(move || {
                                let mut buf = [0u8; 24 * 64];
                                while let Ok(n) = f.read(&mut buf) {
                                    if n == 0 {
                                        break;
                                    }
                                    for r in input::parse(&buf[..n]) {
                                        if tx.send(r).is_err() {
                                            return;
                                        }
                                    }
                                }
                            });
                        }
                    }
                }
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
}

/// Render one frame (shell + pointer) in the framebuffer's byte layout.
pub fn frame(shell: &mut Shell, input: &Input, info: &FbInfo) -> Vec<u8> {
    shell.clock_text = seed::localtime::clock_text(&seed::localtime::now(), seed::settings::clock24());
    let mut c = shell.render();
    draw_cursor(&mut c, input.x, input.y);
    fbdev::encode(&c, info)
}

/// Why `run` returned.
#[derive(Debug, PartialEq)]
pub enum Exit {
    Quit,
    Shutdown,
    Restart,
    Logout,
}

pub fn run(cfg: &Config) -> io::Result<Exit> {
    let info = wait_for_fb(cfg, 15)?;
    eprintln!("diomedes: framebuffer {}x{} {}bpp stride {}", info.w, info.h, info.bpp, info.stride);
    let mut fb = OpenOptions::new().write(true).open(&cfg.fb_dev)?;
    // Boot splash (the display driver only appears after the kernel modules load, so this covers
    // the last part of start-up, not the very beginning).
    let mut splash = |p: f32| -> io::Result<()> {
        let bytes = fbdev::encode(&seed::icons::boot_frame(info.w, info.h, p), &info);
        fb.seek(SeekFrom::Start(0))?;
        fb.write_all(&bytes)
    };
    splash(0.3)?;
    let bundles = bundle::discover(&cfg.apps_dir).into_iter().filter(|b| b.builtin.is_some()).collect::<Vec<_>>();
    eprintln!("diomedes: {} apps", bundles.len());
    splash(0.7)?;
    let mut shell = Shell::new(info.w, info.h, bundles, cfg.home.clone(), "");
    let mut input = Input::new(info.w, info.h);
    splash(1.0)?;
    thread::sleep(Duration::from_millis(600));
    let mut shots = 0u32;

    let (tx, rx) = mpsc::channel::<Raw>();
    spawn_input_watcher(cfg.input_dir.clone(), tx);

    let mut dirty = true;
    let mut last = Instant::now() - Duration::from_secs(10);
    loop {
        match rx.recv_timeout(Duration::from_millis(30)) {
            Ok(first) => {
                for r in std::iter::once(first).chain(rx.try_iter().take(512)) {
                    for e in input.handle(&r) {
                        match shell.event(&e) {
                            Action::LaunchExternal(i) => eprintln!("diomedes: bundle {} must be launched externally (not in this guest)", i),
                            Action::Power(p) => {
                                return Ok(match p {
                                    crate::search::Power::Shutdown => Exit::Shutdown,
                                    crate::search::Power::Restart => Exit::Restart,
                                    crate::search::Power::Logout => Exit::Logout,
                                })
                            }
                            Action::None => {}
                        }
                    }
                }
                dirty = true;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(Exit::Quit),
        }
        if let Some(png) = shell.take_screenshot() {
            shots += 1;
            let path = cfg.home.join(format!("Screenshot-{:03}.png", shots));
            match fs::write(&path, png) {
                Ok(()) => eprintln!("diomedes: saved {}", path.display()),
                Err(e) => eprintln!("diomedes: could not save screenshot: {}", e),
            }
        }
        if dirty || shell.animating() || last.elapsed() > Duration::from_secs(1) {
            let bytes = frame(&mut shell, &input, &info);
            fb.seek(SeekFrom::Start(0))?;
            fb.write_all(&bytes)?;
            dirty = false;
            last = Instant::now();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle::Bundle;
    use seed::Event;

    #[test]
    fn clock_formats_utc() {
        assert_eq!(clock_text(UNIX_EPOCH), "00:00 UTC");
        assert_eq!(clock_text(UNIX_EPOCH + Duration::from_secs(13 * 3600 + 5 * 60 + 59)), "13:05 UTC");
        assert_eq!(clock_text(UNIX_EPOCH + Duration::from_secs(25 * 3600)), "01:00 UTC");
    }

    #[test]
    fn clock_can_use_twelve_hours() {
        assert_eq!(clock_text_for(UNIX_EPOCH, false), "12:00 AM UTC");
        assert_eq!(clock_text_for(UNIX_EPOCH + Duration::from_secs(13 * 3600 + 5 * 60), false), "1:05 PM UTC");
        assert_eq!(clock_text_for(UNIX_EPOCH + Duration::from_secs(12 * 3600), false), "12:00 PM UTC");
        assert_eq!(clock_text_for(UNIX_EPOCH + Duration::from_secs(23 * 3600 + 59 * 60), false), "11:59 PM UTC");
    }

    #[test]
    fn cursor_draws_white_over_black_and_clips() {
        let mut c = Canvas::new(40, 40);
        draw_cursor(&mut c, 5, 5);
        assert_eq!(c.get(6, 6).unwrap(), Color::rgb(255, 255, 255));
        assert_eq!(c.get(5, 5).unwrap(), Color::rgb(0, 0, 0));
        draw_cursor(&mut c, 39, 39); // partly off-screen: must not panic
        draw_cursor(&mut c, -20, -20);
    }

    #[test]
    fn frame_has_framebuffer_size_and_reacts_to_input() {
        let info = FbInfo { w: 640, h: 400, bpp: 32, stride: 640 * 4 };
        let b = Bundle {
            path: "Calc.app".into(), name: "Calc".into(), id: "x".into(), version: "1".into(), exe: None, builtin: Some("calc".into()),
        };
        let mut shell = Shell::new(640, 400, vec![b], std::env::temp_dir(), "");
        let mut input = Input::new(640, 400);
        let before = frame(&mut shell, &input, &info);
        assert_eq!(before.len(), (640 * 400 * 4) as usize);
        // click the dock icon through the same path the evdev loop uses
        let icon = shell.dock_icon(0);
        shell.event(&Event::Down(icon.x + icon.w / 2, icon.y + icon.h / 2));
        input.x = 10;
        let after = frame(&mut shell, &input, &info);
        assert_ne!(before, after);
        assert_eq!(shell.window_count(), 1);
    }
}
