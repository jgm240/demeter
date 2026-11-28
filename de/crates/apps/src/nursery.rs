//! Nursery: a front end for Debian's package manager (apt). Search, install, remove and update
//! software. Package changes run in the background through `sudo -n apt-get`, so they need
//! administrator rights; the app says so instead of hanging when they are missing.
use crate::kit::{self, HEAD, ROW};
use seed::{theme, ui, App, Canvas, Event, Key, Rect, Request, Shortcut};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct Pkg {
    pub name: String,
    pub info: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Install,
    Remove,
    Upgrade,
    Refresh,
}

pub trait Backend: Send + Sync {
    fn search(&self, q: &str) -> Vec<Pkg>;
    fn installed(&self) -> Vec<Pkg>;
    fn upgradable(&self) -> Vec<Pkg>;
    fn run(&self, action: Action, pkgs: &[String]) -> Result<String, String>;
    /// False when the package manager is missing from this system (for example on macOS).
    fn available(&self) -> bool {
        true
    }
}

/// A package name safe to hand to apt: no leading dash, no odd characters.
pub fn valid_name(n: &str) -> bool {
    let b = n.as_bytes();
    !b.is_empty() && b.len() < 100 && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit()) && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"+-.".contains(c))
}

pub fn parse_search(text: &str) -> Vec<Pkg> {
    text.lines().filter_map(|l| l.split_once(" - ").map(|(n, d)| Pkg { name: n.trim().into(), info: d.trim().into() })).filter(|p| valid_name(&p.name)).collect()
}

pub fn parse_installed(text: &str) -> Vec<Pkg> {
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() >= 3 && f[2].trim().starts_with("ii")).then(|| Pkg { name: f[0].into(), info: f[1].into() })
        })
        .collect()
}

pub fn parse_upgradable(text: &str) -> Vec<Pkg> {
    text.lines()
        .filter_map(|l| {
            let (name, rest) = l.split_once('/')?;
            let ver = rest.split_whitespace().nth(1)?;
            valid_name(name).then(|| Pkg { name: name.into(), info: ver.into() })
        })
        .collect()
}

pub struct Apt;

impl Backend for Apt {
    fn available(&self) -> bool {
        std::process::Command::new("apt-cache").arg("--version").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map_or(false, |s| s.success())
    }
    fn search(&self, q: &str) -> Vec<Pkg> {
        if q.trim().is_empty() || q.starts_with('-') {
            return vec![];
        }
        kit::run("apt-cache", &["search", "--names-only", q.trim()]).map(|t| parse_search(&t)).unwrap_or_default().into_iter().take(200).collect()
    }
    fn installed(&self) -> Vec<Pkg> {
        kit::run("dpkg-query", &["-W", "-f=${Package}\t${Version}\t${db:Status-Abbrev}\n"]).map(|t| parse_installed(&t)).unwrap_or_default()
    }
    fn upgradable(&self) -> Vec<Pkg> {
        kit::run("apt", &["list", "--upgradable"]).map(|t| parse_upgradable(&t)).unwrap_or_default()
    }
    fn run(&self, action: Action, pkgs: &[String]) -> Result<String, String> {
        if let Some(bad) = pkgs.iter().find(|p| !valid_name(p)) {
            return Err(format!("refusing odd package name {:?}", bad));
        }
        let mut args: Vec<String> = vec!["-n".into(), "apt-get".into(), "-y".into()];
        match action {
            Action::Install => args.push("install".into()),
            Action::Remove => args.push("remove".into()),
            Action::Upgrade => args.push("upgrade".into()),
            Action::Refresh => args.push("update".into()),
        }
        if matches!(action, Action::Install | Action::Remove) {
            args.push("--".into());
            args.extend(pkgs.iter().cloned());
        }
        let o = std::process::Command::new("sudo").args(&args).output().map_err(|e| format!("cannot run sudo: {}", e))?;
        let text = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
        if o.status.success() {
            Ok(text)
        } else if text.contains("password is required") || text.contains("a terminal is required") {
            Err("needs administrator rights: run it in Stem with sudo".into())
        } else {
            Err(text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("failed").to_string())
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Search,
    Installed,
    Updates,
}

pub struct Nursery {
    be: Arc<dyn Backend>,
    pub available: bool,
    pub tab: Tab,
    pub query: String,
    pub list: Vec<Pkg>,
    installed: Vec<Pkg>,
    sel: usize,
    off: usize,
    pub status: String,
    busy: Option<Receiver<Result<String, String>>>,
    req: Option<Request>,
    spin: u64,
}

impl Nursery {
    pub fn new() -> Self {
        Nursery::with_backend(Arc::new(Apt))
    }

    pub fn with_backend(be: Arc<dyn Backend>) -> Self {
        let available = be.available();
        let installed = if available { be.installed() } else { vec![] };
        Nursery { be, available, tab: Tab::Search, query: String::new(), list: vec![], installed, sel: 0, off: 0, status: String::new(), busy: None, req: None, spin: 0 }
    }

    pub fn is_installed(&self, name: &str) -> bool {
        self.installed.iter().any(|p| p.name == name)
    }

    pub fn is_busy(&self) -> bool {
        self.busy.is_some()
    }

    fn load_tab(&mut self) {
        self.sel = 0;
        self.off = 0;
        self.list = match self.tab {
            Tab::Search => self.be.search(&self.query),
            Tab::Installed => self.installed.iter().filter(|p| self.query.is_empty() || p.name.contains(&self.query.to_lowercase())).cloned().collect(),
            Tab::Updates => self.be.upgradable(),
        };
    }

    fn start(&mut self, action: Action, pkgs: Vec<String>, what: String) {
        if self.busy.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let be = self.be.clone();
        std::thread::spawn(move || {
            let _ = tx.send(be.run(action, &pkgs));
        });
        self.busy = Some(rx);
        self.status = format!("{}...", what);
    }

    pub fn act_on_selection(&mut self) {
        let Some(p) = self.list.get(self.sel).cloned() else { return };
        if self.is_installed(&p.name) && self.tab != Tab::Updates {
            self.start(Action::Remove, vec![p.name.clone()], format!("Removing {}", p.name));
        } else if self.tab == Tab::Updates {
            self.start(Action::Install, vec![p.name.clone()], format!("Updating {}", p.name));
        } else {
            self.start(Action::Install, vec![p.name.clone()], format!("Installing {}", p.name));
        }
    }

    fn poll(&mut self) {
        let done = match &self.busy {
            Some(rx) => rx.try_recv().ok(),
            None => None,
        };
        if let Some(r) = done {
            self.busy = None;
            match r {
                Ok(_) => {
                    self.status = "Done".into();
                    self.installed = self.be.installed();
                    self.load_tab();
                    self.req = Some(Request::Notify("Nursery".into(), "Package changes finished".into()));
                }
                Err(e) => self.status = e,
            }
        }
    }

    fn visible(&self, h: i32) -> usize {
        ((h - HEAD - 84 - 56) / ROW).max(1) as usize
    }
}

impl Default for Nursery {
    fn default() -> Self {
        Self::new()
    }
}

impl App for Nursery {
    fn title(&self) -> String {
        "Nursery".into()
    }
    fn size(&self) -> (u32, u32) {
        (640, 520)
    }
    fn take_request(&mut self) -> Option<Request> {
        self.req.take()
    }
    fn tick(&mut self, now: u64) -> bool {
        self.spin = now;
        self.poll();
        self.busy.is_some()
    }
    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        if !self.available {
            kit::header(c, "Nursery", "unavailable");
            let r = Rect::new(10, HEAD + 6, c.w as i32 - 20, 230);
            ui::card(c, r);
            c.text(r.x + 18, r.y + 18, "Software management needs Debian", 2, theme::text());
            let body = "Nursery installs, removes and updates software with apt, Debian's package manager, and this system does not have it. On DiomedesOS, which is based on Debian, Nursery works as usual. On macOS or another system, use that system's own package manager instead.";
            c.text_wrapped(r.x + 18, r.y + 52, body, 2, theme::text_dim(), r.w - 36, 20);
            return;
        }
        kit::header(c, "Nursery", &format!("{} installed", self.installed.len()));
        ui::segmented(c, Rect::new(10, HEAD + 4, 300, 30), &["Search", "Installed", "Updates"], self.tab as usize);
        let input = Rect::new(10, HEAD + 42, c.w as i32 - 20, 30);
        ui::pill(c, input, theme::surface());
        c.rrect_stroke(input, 15, if self.query.is_empty() { theme::border() } else { theme::accent() });
        if self.query.is_empty() {
            c.text(input.x + 16, input.y + 8, if self.tab == Tab::Search { "Search for software, then press Enter" } else { "Filter..." }, 2, theme::text_dim());
        } else {
            let end = c.text(input.x + 16, input.y + 8, &self.query, 2, theme::text());
            c.fill_rect(Rect::new(end, input.y + 7, 2, 16), theme::accent());
        }
        let top = HEAD + 84;
        let n = self.visible(c.h as i32);
        if self.list.is_empty() {
            c.text(20, top + 10, if self.tab == Tab::Updates { "Everything is up to date (or press Check)" } else { "Nothing to show" }, 2, theme::text_dim());
        }
        for (i, p) in self.list.iter().skip(self.off).take(n).enumerate() {
            let r = Rect::new(10, top + i as i32 * ROW, c.w as i32 - 20, ROW - 2);
            let tag = if self.is_installed(&p.name) { "installed" } else { "" };
            kit::list_row(c, r, &format!("{}  {}", p.name, p.info), tag, self.off + i == self.sel);
        }
        let foot = c.h as i32 - 46;
        let label = match (self.tab, self.list.get(self.sel)) {
            (Tab::Updates, _) => "Update",
            (_, Some(p)) if self.is_installed(&p.name) => "Remove",
            _ => "Install",
        };
        ui::button(c, Rect::new(10, foot, 110, 34), label, !self.busy.is_some());
        if self.tab == Tab::Updates {
            ui::button(c, Rect::new(130, foot, 110, 34), "Update all", false);
            ui::button(c, Rect::new(250, foot, 90, 34), "Check", false);
        }
        let dots = if self.busy.is_some() { ".".repeat(((self.spin / 400) % 4) as usize) } else { String::new() };
        c.text_fit(360, foot + 10, &format!("{}{}", self.status, dots), 2, theme::text_dim(), 288);
    }
    fn event(&mut self, e: &Event) {
        if !self.available {
            return;
        }
        let h = self.size().1 as i32;
        match *e {
            Event::Down(x, y) => {
                if let Some(i) = ui::segment_at(Rect::new(10, HEAD + 4, 300, 30), 3, x, y) {
                    self.tab = [Tab::Search, Tab::Installed, Tab::Updates][i];
                    self.load_tab();
                    return;
                }
                let top = HEAD + 84;
                let foot = h - 46;
                if y >= top && y < top + self.visible(h) as i32 * ROW {
                    let i = ((y - top) / ROW) as usize + self.off;
                    if i < self.list.len() {
                        self.sel = i;
                    }
                } else if Rect::new(10, foot, 110, 34).contains(x, y) {
                    self.act_on_selection();
                } else if self.tab == Tab::Updates && Rect::new(130, foot, 110, 34).contains(x, y) {
                    self.start(Action::Upgrade, vec![], "Updating everything".into());
                } else if self.tab == Tab::Updates && Rect::new(250, foot, 90, 34).contains(x, y) {
                    self.start(Action::Refresh, vec![], "Checking for updates".into());
                }
            }
            Event::Char(ch) if !ch.is_control() => {
                self.query.push(ch);
                if self.tab == Tab::Installed {
                    self.load_tab();
                }
            }
            Event::Shortcut(Shortcut::Paste) => self.query.push_str(&seed::clipboard::get().replace('\n', " ")),
            Event::Key(Key::Backspace) => {
                self.query.pop();
                if self.tab == Tab::Installed {
                    self.load_tab();
                }
            }
            Event::Key(Key::Enter) => {
                if self.tab == Tab::Search {
                    self.load_tab();
                    self.status = format!("{} results", self.list.len());
                } else {
                    self.act_on_selection();
                }
            }
            Event::Key(Key::Down) => self.sel = (self.sel + 1).min(self.list.len().saturating_sub(1)),
            Event::Key(Key::Up) => self.sel = self.sel.saturating_sub(1),
            Event::Scroll(_, _, d) => {
                let (n, v) = (self.list.len(), self.visible(h));
                kit::scroll(&mut self.off, d, n, v);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Fake {
        installed: Mutex<Vec<String>>,
        ran: Mutex<Vec<(Action, Vec<String>)>>,
        fail: bool,
    }
    impl Backend for Fake {
        fn search(&self, q: &str) -> Vec<Pkg> {
            ["vim", "vim-tiny", "nano"].iter().filter(|n| n.contains(q)).map(|n| Pkg { name: n.to_string(), info: format!("the {} editor", n) }).collect()
        }
        fn installed(&self) -> Vec<Pkg> {
            self.installed.lock().unwrap().iter().map(|n| Pkg { name: n.clone(), info: "1.0".into() }).collect()
        }
        fn upgradable(&self) -> Vec<Pkg> {
            vec![Pkg { name: "openssl".into(), info: "3.0.2".into() }]
        }
        fn run(&self, a: Action, p: &[String]) -> Result<String, String> {
            self.ran.lock().unwrap().push((a, p.to_vec()));
            if self.fail {
                return Err("needs administrator rights".into());
            }
            if a == Action::Install {
                self.installed.lock().unwrap().extend(p.iter().cloned());
            }
            if a == Action::Remove {
                self.installed.lock().unwrap().retain(|n| !p.contains(n));
            }
            Ok("ok".into())
        }
    }

    fn wait(n: &mut Nursery) {
        for _ in 0..200 {
            if !n.tick(0) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("backend never finished");
    }

    fn type_str(n: &mut Nursery, s: &str) {
        for c in s.chars() {
            n.event(&Event::Char(c));
        }
    }

    #[test]
    fn parsers_understand_apt_output_and_names_are_checked() {
        assert_eq!(parse_search("vim - Vi IMproved\nbad line\n-evil - x\n")[0], Pkg { name: "vim".into(), info: "Vi IMproved".into() });
        assert_eq!(parse_search("-evil - x\n").len(), 0);
        let inst = parse_installed("vim\t2:9.0\tii \nold\t1\trc \n");
        assert_eq!(inst, vec![Pkg { name: "vim".into(), info: "2:9.0".into() }]);
        let up = parse_upgradable("Listing...\nopenssl/stable 3.0.2 amd64 [upgradable from: 3.0.1]\n");
        assert_eq!(up, vec![Pkg { name: "openssl".into(), info: "3.0.2".into() }]);
        for good in ["vim", "g++", "libc6", "python3.11"] {
            assert!(valid_name(good), "{}", good);
        }
        for bad in ["", "-y", "Vim", "a b", "a;b", "$(x)", "../x"] {
            assert!(!valid_name(bad), "{:?}", bad);
        }
    }

    #[test]
    fn search_install_remove_flow() {
        let fake = Arc::new(Fake { installed: Mutex::new(vec!["nano".into()]), ran: Mutex::new(vec![]), fail: false });
        let mut n = Nursery::with_backend(fake.clone());
        type_str(&mut n, "vim");
        n.event(&Event::Key(Key::Enter));
        assert_eq!(n.list.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["vim", "vim-tiny"]);
        n.event(&Event::Key(Key::Enter)); // still on the Search tab: searches again
        n.event(&Event::Down(100, HEAD + 84 + 5));
        n.act_on_selection();
        assert!(n.is_busy());
        wait(&mut n);
        assert!(n.is_installed("vim"));
        assert_eq!(fake.ran.lock().unwrap()[0], (Action::Install, vec!["vim".to_string()]));
        assert!(matches!(n.take_request(), Some(Request::Notify(..))));
        n.act_on_selection(); // vim is installed now, so the same row removes it
        wait(&mut n);
        assert!(!n.is_installed("vim"));
        let mut c = Canvas::new(640, 520);
        n.draw(&mut c);
    }

    #[test]
    fn installed_tab_filters_and_updates_tab_lists_upgrades() {
        let fake = Arc::new(Fake { installed: Mutex::new(vec!["nano".into(), "vim".into()]), ran: Mutex::new(vec![]), fail: false });
        let mut n = Nursery::with_backend(fake.clone());
        n.event(&Event::Down(10 + 150 + 10, HEAD + 10)); // Installed
        assert_eq!(n.list.len(), 2);
        type_str(&mut n, "na");
        assert_eq!(n.list.len(), 1);
        n.event(&Event::Down(10 + 250, HEAD + 10)); // Updates
        assert_eq!(n.list[0].name, "openssl");
        n.event(&Event::Down(10 + 60, 520 - 46 + 10)); // Update
        wait(&mut n);
        n.event(&Event::Down(130 + 5, 520 - 46 + 10)); // Update all
        wait(&mut n);
        n.event(&Event::Down(250 + 5, 520 - 46 + 10)); // Check
        wait(&mut n);
        let ran = fake.ran.lock().unwrap().clone();
        assert_eq!(ran.iter().map(|r| r.0).collect::<Vec<_>>(), vec![Action::Install, Action::Upgrade, Action::Refresh]);
        let mut c = Canvas::new(640, 520);
        n.draw(&mut c);
    }

    #[test]
    fn failures_are_reported_in_the_status_line() {
        let fake = Arc::new(Fake { installed: Mutex::new(vec![]), ran: Mutex::new(vec![]), fail: true });
        let mut n = Nursery::with_backend(fake);
        type_str(&mut n, "nano");
        n.event(&Event::Key(Key::Enter));
        n.act_on_selection();
        wait(&mut n);
        assert!(n.status.contains("administrator"), "{}", n.status);
        assert!(n.take_request().is_none());
        assert!(!n.is_installed("nano"));
    }

    #[test]
    fn apt_backend_refuses_bad_names_before_running_anything() {
        assert!(Apt.run(Action::Install, &["-o=evil".to_string()]).unwrap_err().contains("odd package name"));
        assert!(Apt.search("--help").is_empty());
    }

    #[test]
    fn without_apt_it_explains_instead_of_showing_empty_lists() {
        struct NoApt;
        impl Backend for NoApt {
            fn search(&self, _: &str) -> Vec<Pkg> {
                panic!("must not search")
            }
            fn installed(&self) -> Vec<Pkg> {
                panic!("must not list")
            }
            fn upgradable(&self) -> Vec<Pkg> {
                panic!("must not list")
            }
            fn run(&self, _: Action, _: &[String]) -> Result<String, String> {
                panic!("must not run")
            }
            fn available(&self) -> bool {
                false
            }
        }
        let mut n = Nursery::with_backend(Arc::new(NoApt));
        assert!(!n.available);
        let mut c = Canvas::new(640, 520);
        n.draw(&mut c);
        assert!(c.pixels_where(|p| p.a > 0) > 1000);
        for ev in [Event::Char('a'), Event::Key(Key::Enter), Event::Down(60, HEAD + 100), Event::Down(40, 500)] {
            n.event(&ev); // nothing happens, nothing panics
        }
        assert!(n.query.is_empty());
    }
}
