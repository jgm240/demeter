//! Installer: a step-by-step front end for the DiomedesOS installer (`installer/` in the repo).
//! It picks a disk and account details, asks you to confirm by typing the disk name, then runs
//! the installer and shows its output. It only changes a disk when it is running from the live
//! system (`/run/live/medium` exists); anywhere else it shows what it would do.
use crate::kit::{self, HEAD, ROW};
use seed::{theme, ui, App, Canvas, Color, Event, Key, Rect, Request, Shortcut};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct DiskInfo {
    pub path: String,
    pub size: u64,
    pub model: String,
    pub in_use: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Config {
    pub disk: String,
    pub username: String,
    pub hostname: String,
    pub password: String,
    pub execute: bool,
}

pub enum Msg {
    Line(String),
    Done(Result<(), String>),
}

pub trait Backend: Send + Sync {
    fn disks(&self) -> Vec<DiskInfo>;
    fn live(&self) -> bool;
    fn start(&self, cfg: &Config) -> Receiver<Msg>;
}

/// Parse `lsblk -P -b -o NAME,PATH,SIZE,TYPE,MODEL,PKNAME,MOUNTPOINT` (KEY="value" pairs).
pub fn parse_lsblk(text: &str) -> Vec<DiskInfo> {
    let rows: Vec<Vec<(String, String)>> = text
        .lines()
        .map(|l| {
            let (mut out, mut rest) = (vec![], l.trim());
            while let Some(eq) = rest.find("=\"") {
                let key = rest[..eq].trim().to_string();
                let after = &rest[eq + 2..];
                let end = after.find('"').unwrap_or(after.len());
                out.push((key, after[..end].to_string()));
                rest = after[(end + 1).min(after.len())..].trim_start();
            }
            out
        })
        .collect();
    let get = |r: &Vec<(String, String)>, k: &str| r.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
    let mut disks = vec![];
    for r in rows.iter().filter(|r| get(r, "TYPE") == "disk") {
        let (name, path) = (get(r, "NAME"), get(r, "PATH"));
        if path.starts_with("/dev/loop") || path.starts_with("/dev/zram") || path.starts_with("/dev/ram") {
            continue;
        }
        let in_use = rows.iter().any(|x| (get(x, "NAME") == name || get(x, "PKNAME") == name) && !get(x, "MOUNTPOINT").is_empty());
        disks.push(DiskInfo { path, size: get(r, "SIZE").parse().unwrap_or(0), model: { let m = get(r, "MODEL"); if m.trim().is_empty() { "Disk".into() } else { m.trim().to_string() } }, in_use });
    }
    disks
}

/// Where the installer package lives (the live image puts it on the medium).
pub fn installer_dir() -> Option<std::path::PathBuf> {
    ["/run/live/medium/diomedes/installer", "/usr/share/diomedes/installer", "./installer"].iter().map(std::path::PathBuf::from).find(|p| p.join("diomedes_installer").is_dir())
}

pub struct System;

impl Backend for System {
    fn disks(&self) -> Vec<DiskInfo> {
        kit::run("lsblk", &["-P", "-b", "-o", "NAME,PATH,SIZE,TYPE,MODEL,PKNAME,MOUNTPOINT"]).map(|t| parse_lsblk(&t)).unwrap_or_default()
    }
    fn live(&self) -> bool {
        std::path::Path::new("/run/live/medium").exists()
    }
    fn start(&self, cfg: &Config) -> Receiver<Msg> {
        let (tx, rx) = channel();
        let cfg = cfg.clone();
        std::thread::spawn(move || {
            let Some(dir) = installer_dir() else {
                let _ = tx.send(Msg::Done(Err("installer files not found".into())));
                return;
            };
            let mut args: Vec<String> = vec!["python3".into(), dir.join("diomedes_installer").to_string_lossy().into_owned(), "--yes".into(), "--disk".into(), cfg.disk.clone(), "--username".into(), cfg.username.clone(), "--hostname".into(), cfg.hostname.clone(), "--password-stdin".into()];
            if cfg.execute {
                args.extend(["--execute".into(), "--confirm-erase".into(), cfg.disk.clone()]);
            }
            let mut cmd = if cfg.execute { let mut c = Command::new("sudo"); c.arg("-n"); c.args(&args); c } else { let mut c = Command::new(&args[0]); c.args(&args[1..]); c };
            cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
            match cmd.spawn() {
                Err(e) => {
                    let _ = tx.send(Msg::Done(Err(e.to_string())));
                }
                Ok(mut child) => {
                    if let Some(mut si) = child.stdin.take() {
                        let _ = writeln!(si, "{}", cfg.password);
                    }
                    if let Some(so) = child.stdout.take() {
                        for l in BufReader::new(so).lines().flatten() {
                            let _ = tx.send(Msg::Line(l));
                        }
                    }
                    let ok = child.wait().map(|s| s.success()).unwrap_or(false);
                    let _ = tx.send(Msg::Done(if ok { Ok(()) } else { Err("the installer reported a problem".into()) }));
                }
            }
        });
        rx
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Intro,
    Disk,
    Account,
    Confirm,
    Running,
    Finished,
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    User,
    Host,
    Pass,
    Pass2,
}

pub struct Installer {
    be: Arc<dyn Backend>,
    pub step: Step,
    disks: Vec<DiskInfo>,
    sel: Option<usize>,
    pub user: String,
    pub host: String,
    pass: String,
    pass2: String,
    field: Field,
    pub confirm: String,
    pub log: Vec<String>,
    rx: Option<Receiver<Msg>>,
    pub error: Option<String>,
    pub note: String,
    live: bool,
    progress: f32,
    req: Option<Request>,
}

fn valid_user(u: &str) -> bool {
    let b = u.as_bytes();
    !b.is_empty() && b.len() <= 32 && (b[0].is_ascii_lowercase() || b[0] == b'_') && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'-') && !["root", "daemon", "bin", "sys", "nobody", "diomedes"].contains(&u)
}
fn valid_host(h: &str) -> bool {
    !h.is_empty() && h.len() <= 63 && !h.starts_with('-') && !h.ends_with('-') && h.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

impl Installer {
    pub fn new() -> Self {
        Installer::with_backend(Arc::new(System))
    }

    pub fn with_backend(be: Arc<dyn Backend>) -> Self {
        let live = be.live();
        Installer { be, step: Step::Intro, disks: vec![], sel: None, user: String::new(), host: "diomedes".into(), pass: String::new(), pass2: String::new(), field: Field::User, confirm: String::new(), log: vec![], rx: None, error: None, note: String::new(), live, progress: 0.0, req: None }
    }

    pub fn selected(&self) -> Option<&DiskInfo> {
        self.sel.and_then(|i| self.disks.get(i))
    }

    fn account_problem(&self) -> Option<&'static str> {
        if !valid_user(&self.user) {
            Some("User name: lowercase letters, digits, - or _")
        } else if !valid_host(&self.host) {
            Some("Computer name: letters, digits and dashes")
        } else if self.pass.chars().count() < 8 {
            Some("Password needs at least 8 characters")
        } else if self.pass != self.pass2 {
            Some("The two passwords differ")
        } else {
            None
        }
    }

    fn next(&mut self) {
        self.note.clear();
        match self.step {
            Step::Intro => {
                self.disks = self.be.disks();
                self.sel = self.disks.iter().position(|d| !d.in_use && d.size >= 8 << 30);
                self.step = Step::Disk;
            }
            Step::Disk => match self.selected() {
                Some(d) if d.in_use => self.note = "That disk is in use".into(),
                Some(d) if d.size < 8 << 30 => self.note = "Needs at least 8 GB".into(),
                Some(_) => self.step = Step::Account,
                None => self.note = "Choose a disk".into(),
            },
            Step::Account => match self.account_problem() {
                Some(p) => self.note = p.into(),
                None => self.step = Step::Confirm,
            },
            Step::Confirm => {
                let want = format!("ERASE {}", self.selected().map(|d| d.path.clone()).unwrap_or_default());
                if self.confirm == want {
                    self.begin();
                } else {
                    self.note = format!("Type exactly: {}", want);
                }
            }
            Step::Running | Step::Finished => {}
        }
    }

    fn begin(&mut self) {
        let Some(d) = self.selected().cloned() else { return };
        let cfg = Config { disk: d.path, username: self.user.clone(), hostname: self.host.clone(), password: self.pass.clone(), execute: self.live };
        self.pass.clear();
        self.pass2.clear();
        self.log.clear();
        self.rx = Some(self.be.start(&cfg));
        self.step = Step::Running;
    }

    pub fn is_live(&self) -> bool {
        self.live
    }

    fn back(&mut self) {
        self.note.clear();
        self.step = match self.step {
            Step::Disk => Step::Intro,
            Step::Account => Step::Disk,
            Step::Confirm => Step::Account,
            s => s,
        };
    }

    fn poll(&mut self) {
        let mut msgs = vec![];
        if let Some(rx) = &self.rx {
            while let Ok(m) = rx.try_recv() {
                msgs.push(m);
            }
        }
        for m in msgs {
            match m {
                Msg::Line(l) => {
                    if l.contains("[RUN]") || l.contains("[DRY]") {
                        self.progress = (self.progress + 1.0 / 46.0).min(0.97);
                    }
                    self.log.push(l);
                }
                Msg::Done(r) => {
                    self.rx = None;
                    self.progress = 1.0;
                    self.step = Step::Finished;
                    match r {
                        Ok(()) => self.req = Some(Request::Notify("Installer".into(), if self.live { "DiomedesOS is installed. Restart to use it".into() } else { "Practice run finished".into() })),
                        Err(e) => self.error = Some(e),
                    }
                }
            }
        }
    }

    fn field_mut(&mut self) -> &mut String {
        match self.field {
            Field::User => &mut self.user,
            Field::Host => &mut self.host,
            Field::Pass => &mut self.pass,
            Field::Pass2 => &mut self.pass2,
        }
    }
}

impl Default for Installer {
    fn default() -> Self {
        Self::new()
    }
}

const FIELDS: [(Field, &str, bool); 4] = [(Field::User, "User name", false), (Field::Host, "Computer name", false), (Field::Pass, "Password", true), (Field::Pass2, "Repeat password", true)];

impl App for Installer {
    fn title(&self) -> String {
        "Install DiomedesOS".into()
    }
    fn size(&self) -> (u32, u32) {
        (620, 500)
    }
    fn take_request(&mut self) -> Option<Request> {
        self.req.take()
    }
    fn tick(&mut self, _now: u64) -> bool {
        self.poll();
        self.rx.is_some()
    }
    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        let steps = ["Welcome", "Disk", "Account", "Confirm", "Install", "Done"];
        kit::header(c, "Install DiomedesOS", steps[self.step as usize]);
        let body = Rect::new(10, HEAD + 4, c.w as i32 - 20, c.h as i32 - HEAD - 70);
        ui::card(c, body);
        let (x, mut y) = (body.x + 20, body.y + 18);
        match self.step {
            Step::Intro => {
                c.blit(&seed::icons::logo(72), x, y);
                c.text(x + 92, y + 10, "Welcome to DiomedesOS", 3, theme::text());
                c.text(x + 92, y + 44, "A friendly desktop, based on Debian", 2, theme::text_dim());
                y += 100;
                for l in ["This installer will:", "  1. erase the disk you choose", "  2. install Debian and DiomedesOS on it", "  3. create your user account"] {
                    c.text(x, y, l, 2, theme::text());
                    y += 24;
                }
                y += 10;
                let (txt, col) = if self.live { ("Live session: it will really install.", theme::accent_dark()) } else { ("Practice mode: nothing will be changed.", Color::rgb(214, 120, 20)) };
                c.text(x, y, txt, 2, col);
            }
            Step::Disk => {
                c.text(x, y, "Where should DiomedesOS go? (the disk is erased)", 2, theme::text());
                for (i, d) in self.disks.iter().take(8).enumerate() {
                    let r = Rect::new(x - 6, y + 30 + i as i32 * ROW, body.w - 28, ROW - 2);
                    let label = format!("{}  {}", d.path, kit::truncate(&d.model, 18));
                    let tag = if d.in_use { "in use".to_string() } else { kit::fmt_bytes(d.size) };
                    kit::list_row(c, r, &label, &tag, self.sel == Some(i));
                }
                if self.disks.is_empty() {
                    c.text(x, y + 34, "No disks found", 2, theme::text_dim());
                }
            }
            Step::Account => {
                for (i, (f, label, secret)) in FIELDS.iter().enumerate() {
                    let r = Rect::new(x + 150, y + i as i32 * 52, 300, 34);
                    c.text(x, y + i as i32 * 52 + 10, label, 2, theme::text());
                    ui::pill(c, r, theme::bg());
                    c.rrect_stroke(r, 17, if self.field == *f { theme::accent() } else { theme::border() });
                    let v = match f { Field::User => &self.user, Field::Host => &self.host, Field::Pass => &self.pass, Field::Pass2 => &self.pass2 };
                    let shown = if *secret { "*".repeat(v.chars().count().min(24)) } else { v.clone() };
                    c.text(r.x + 16, r.y + 10, &shown, 2, theme::text());
                }
            }
            Step::Confirm => {
                let d = self.selected().map(|d| d.path.clone()).unwrap_or_default();
                c.text(x, y, &format!("Everything on {} will be erased.", d), 2, Color::rgb(214, 69, 65));
                c.text(x, y + 28, &format!("Type  ERASE {}  to continue:", d), 2, theme::text());
                let r = Rect::new(x, y + 64, 360, 34);
                ui::pill(c, r, theme::bg());
                c.rrect_stroke(r, 17, theme::accent());
                let end = c.text(r.x + 16, r.y + 10, &self.confirm, 2, theme::text());
                c.fill_rect(Rect::new(end, r.y + 8, 2, 18), theme::accent());
                c.text(x, y + 118, &format!("Account: {}   Computer: {}", self.user, self.host), 2, theme::text_dim());
            }
            Step::Running | Step::Finished => {
                kit::bar(c, Rect::new(x, y, body.w - 40, 12), self.progress, theme::accent());
                let rows = ((body.h - 60) / 18).max(1) as usize;
                let start = self.log.len().saturating_sub(rows);
                for (i, l) in self.log[start..].iter().enumerate() {
                    c.text(x, y + 26 + i as i32 * 18, &kit::truncate(l.trim(), ((body.w - 40) / 12) as usize), 2, theme::text_dim());
                }
                if let Some(e) = &self.error {
                    c.text(x, body.y + body.h - 28, &kit::truncate(&format!("Problem: {}", e), ((body.w - 40) / 12) as usize), 2, Color::rgb(214, 69, 65));
                } else if self.step == Step::Finished {
                    c.text(x, body.y + body.h - 28, if self.live { "Finished. Remove the medium and restart." } else { "Practice run finished." }, 2, theme::accent_dark());
                }
            }
        }
        if !self.note.is_empty() {
            c.text(20, c.h as i32 - 62, &kit::truncate(&self.note, ((c.w as i32 - 40) / 12) as usize), 2, Color::rgb(214, 69, 65));
        }
        let fy = c.h as i32 - 48;
        if matches!(self.step, Step::Disk | Step::Account | Step::Confirm) {
            ui::button(c, Rect::new(10, fy, 100, 34), "Back", false);
        }
        let label = match self.step {
            Step::Intro => "Start",
            Step::Confirm => "Install",
            Step::Running => "Working...",
            Step::Finished => "",
            _ => "Next",
        };
        if !label.is_empty() {
            ui::button(c, Rect::new(c.w as i32 - 130, fy, 120, 34), label, self.step != Step::Running);
        }
    }
    fn event(&mut self, e: &Event) {
        let (w, h) = self.size();
        match *e {
            Event::Down(x, y) => {
                let fy = h as i32 - 48;
                if Rect::new(w as i32 - 130, fy, 120, 34).contains(x, y) && !matches!(self.step, Step::Running | Step::Finished) {
                    self.next();
                } else if Rect::new(10, fy, 100, 34).contains(x, y) {
                    self.back();
                } else if self.step == Step::Disk {
                    let top = HEAD + 4 + 18 + 30;
                    let i = (y - top) / ROW;
                    if y >= top && (i as usize) < self.disks.len().min(8) {
                        self.sel = Some(i as usize);
                        self.note.clear();
                    }
                } else if self.step == Step::Account {
                    for (i, (f, _, _)) in FIELDS.iter().enumerate() {
                        if Rect::new(10 + 20 + 150, HEAD + 4 + 18 + i as i32 * 52, 300, 34).contains(x, y) {
                            self.field = *f;
                        }
                    }
                }
            }
            Event::Char(ch) if !ch.is_control() => match self.step {
                Step::Account => {
                    let f = self.field_mut();
                    if f.chars().count() < 64 {
                        f.push(ch);
                    }
                }
                Step::Confirm if self.confirm.chars().count() < 40 => self.confirm.push(ch),
                _ => {}
            },
            Event::Key(Key::Backspace) => match self.step {
                Step::Account => drop(self.field_mut().pop()),
                Step::Confirm => drop(self.confirm.pop()),
                _ => {}
            },
            Event::Key(Key::Tab) if self.step == Step::Account => {
                self.field = match self.field { Field::User => Field::Host, Field::Host => Field::Pass, Field::Pass => Field::Pass2, Field::Pass2 => Field::User };
            }
            Event::Key(Key::Enter) => self.next(),
            Event::Key(Key::Up) if self.step == Step::Disk => self.sel = Some(self.sel.unwrap_or(1).saturating_sub(1)),
            Event::Key(Key::Down) if self.step == Step::Disk => self.sel = Some((self.sel.map_or(0, |s| s + 1)).min(self.disks.len().saturating_sub(1))),
            Event::Shortcut(Shortcut::Paste) if self.step == Step::Confirm => {}
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Fake {
        live: bool,
        started: Mutex<Vec<Config>>,
        fail: bool,
    }
    impl Backend for Fake {
        fn disks(&self) -> Vec<DiskInfo> {
            vec![
                DiskInfo { path: "/dev/nvme0n1".into(), size: 500 << 30, model: "System".into(), in_use: true },
                DiskInfo { path: "/dev/vda".into(), size: 64 << 30, model: "Virtual".into(), in_use: false },
                DiskInfo { path: "/dev/vdb".into(), size: 2 << 30, model: "Tiny".into(), in_use: false },
            ]
        }
        fn live(&self) -> bool {
            self.live
        }
        fn start(&self, cfg: &Config) -> Receiver<Msg> {
            self.started.lock().unwrap().push(cfg.clone());
            let (tx, rx) = channel();
            for i in 0..5 {
                let _ = tx.send(Msg::Line(format!("  [DRY] step {}", i)));
            }
            let _ = tx.send(Msg::Done(if self.fail { Err("boom".into()) } else { Ok(()) }));
            rx
        }
    }

    fn type_str(a: &mut Installer, s: &str) {
        for c in s.chars() {
            a.event(&Event::Char(c));
        }
    }
    fn click_next(a: &mut Installer) {
        a.event(&Event::Down(620 - 130 + 10, 500 - 48 + 10));
    }

    fn walk(a: &mut Installer) {
        click_next(a); // intro -> disk
        click_next(a); // disk -> account (the first usable disk is preselected)
        type_str(a, "ada");
        a.event(&Event::Key(Key::Tab));
        a.event(&Event::Key(Key::Tab));
        type_str(a, "correct horse");
        a.event(&Event::Key(Key::Tab));
        type_str(a, "correct horse");
        click_next(a);
    }

    #[test]
    fn a_full_walkthrough_passes_the_right_settings_and_runs_for_real_only_when_live() {
        for live in [false, true] {
            let fake = Arc::new(Fake { live, started: Mutex::new(vec![]), fail: false });
            let mut a = Installer::with_backend(fake.clone());
            walk(&mut a);
            assert_eq!(a.step, Step::Confirm);
            type_str(&mut a, "ERASE /dev/vda");
            click_next(&mut a);
            assert_eq!(a.step, Step::Running);
            for _ in 0..10 {
                a.tick(0);
            }
            assert_eq!(a.step, Step::Finished);
            let cfg = fake.started.lock().unwrap()[0].clone();
            assert_eq!((cfg.disk.as_str(), cfg.username.as_str(), cfg.hostname.as_str(), cfg.execute), ("/dev/vda", "ada", "diomedes", live));
            assert_eq!(cfg.password, "correct horse");
            assert!(matches!(a.take_request(), Some(Request::Notify(..))));
            assert!(a.pass.is_empty() && a.pass2.is_empty(), "the password is wiped from the app once started");
            let mut c = Canvas::new(620, 500);
            a.draw(&mut c);
        }
    }

    #[test]
    fn mistakes_are_caught_before_anything_runs() {
        let fake = Arc::new(Fake { live: true, started: Mutex::new(vec![]), fail: false });
        let mut a = Installer::with_backend(fake.clone());
        click_next(&mut a);
        a.event(&Event::Key(Key::Down)); // move to the tiny disk
        a.event(&Event::Key(Key::Down));
        click_next(&mut a);
        assert!(a.note.contains("8 GB") && a.step == Step::Disk);
        a.event(&Event::Key(Key::Up));
        a.event(&Event::Key(Key::Up)); // the disk that is in use
        click_next(&mut a);
        assert!(a.note.contains("in use") && a.step == Step::Disk);
        a.event(&Event::Key(Key::Down));
        click_next(&mut a);
        assert_eq!(a.step, Step::Account);
        click_next(&mut a);
        assert!(a.note.contains("User name"));
        type_str(&mut a, "root");
        click_next(&mut a);
        assert!(a.note.contains("User name"), "reserved names are refused");
        for _ in 0..4 {
            a.event(&Event::Key(Key::Backspace));
        }
        type_str(&mut a, "bo");
        a.event(&Event::Key(Key::Tab));
        a.event(&Event::Key(Key::Tab));
        type_str(&mut a, "short");
        click_next(&mut a);
        assert!(a.note.contains("8 characters"));
        for _ in 0..5 {
            a.event(&Event::Key(Key::Backspace));
        }
        type_str(&mut a, "longenough1");
        a.event(&Event::Key(Key::Tab));
        type_str(&mut a, "different");
        click_next(&mut a);
        assert!(a.note.contains("differ"));
        a.event(&Event::Key(Key::Backspace));
        for _ in 0..8 {
            a.event(&Event::Key(Key::Backspace));
        }
        type_str(&mut a, "longenough1");
        click_next(&mut a);
        assert_eq!(a.step, Step::Confirm);
        type_str(&mut a, "ERASE /dev/vdb");
        click_next(&mut a);
        assert!(a.note.contains("Type exactly") && a.step == Step::Confirm, "the wrong disk name does not confirm");
        assert!(fake.started.lock().unwrap().is_empty(), "nothing started yet");
        a.event(&Event::Down(20, 500 - 48 + 10));
        assert_eq!(a.step, Step::Account, "Back works");
    }

    #[test]
    fn failures_are_shown() {
        let fake = Arc::new(Fake { live: false, started: Mutex::new(vec![]), fail: true });
        let mut a = Installer::with_backend(fake);
        walk(&mut a);
        type_str(&mut a, "ERASE /dev/vda");
        a.event(&Event::Key(Key::Enter));
        for _ in 0..10 {
            a.tick(0);
        }
        assert_eq!(a.error.as_deref(), Some("boom"));
        assert!(a.take_request().is_none());
        let mut c = Canvas::new(620, 500);
        a.draw(&mut c);
    }

    #[test]
    fn lsblk_pairs_are_parsed_and_busy_disks_flagged() {
        let t = "NAME=\"sda\" PATH=\"/dev/sda\" SIZE=\"34359738368\" TYPE=\"disk\" MODEL=\"QEMU HARDDISK \" PKNAME=\"\" MOUNTPOINT=\"\"\n\
                 NAME=\"sda1\" PATH=\"/dev/sda1\" SIZE=\"1\" TYPE=\"part\" MODEL=\"\" PKNAME=\"sda\" MOUNTPOINT=\"/\"\n\
                 NAME=\"vdb\" PATH=\"/dev/vdb\" SIZE=\"68719476736\" TYPE=\"disk\" MODEL=\"\" PKNAME=\"\" MOUNTPOINT=\"\"\n\
                 NAME=\"loop0\" PATH=\"/dev/loop0\" SIZE=\"5\" TYPE=\"disk\" MODEL=\"\" PKNAME=\"\" MOUNTPOINT=\"\"\n\
                 NAME=\"sr0\" PATH=\"/dev/sr0\" SIZE=\"5\" TYPE=\"rom\" MODEL=\"\" PKNAME=\"\" MOUNTPOINT=\"\"\n";
        let d = parse_lsblk(t);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0], DiskInfo { path: "/dev/sda".into(), size: 34359738368, model: "QEMU HARDDISK".into(), in_use: true });
        assert_eq!((d[1].model.as_str(), d[1].in_use), ("Disk", false));
        assert!(valid_user("ada") && !valid_user("Ada") && !valid_user("") && !valid_user("root"));
        assert!(valid_host("my-box") && !valid_host("-x") && !valid_host("a b"));
    }
}
