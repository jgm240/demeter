//! Stem: a simple terminal. Runs each line with `/bin/sh -c` (with a timeout), `cd` and
//! `clear` are built in. No interactive programs (stdin is closed).
use seed::{theme, App, Canvas, Color, Event, Key, Rect};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const PAD: i32 = 22;
const LINE_H: i32 = 18;
const ADV: i32 = 12;
const MAX_LINES: usize = 2000;
const MAX_OUT_LINES: usize = 200;

pub struct Stem {
    pub cwd: PathBuf,
    pub lines: Vec<String>,
    pub input: String,
    pub timeout: Duration,
    /// No /bin/sh (e.g. the VM guest): run built-in commands instead of spawning a shell.
    pub builtins_only: bool,
    /// Lines scrolled up from the bottom (0 = following the prompt).
    pub scroll: usize,
}

impl Stem {
    pub fn new(cwd: PathBuf) -> Self {
        Stem {
            cwd,
            lines: vec!["Stem 0.1 - type a command.".into()],
            input: String::new(),
            timeout: Duration::from_secs(5),
            builtins_only: !Path::new("/bin/sh").exists(),
            scroll: 0,
        }
    }

    pub fn prompt(&self) -> String {
        let name = self.cwd.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "/".into());
        format!("{}$ ", name)
    }

    fn push(&mut self, s: String) {
        self.lines.push(s.chars().take(500).collect());
        if self.lines.len() > MAX_LINES {
            self.lines.drain(..self.lines.len() - MAX_LINES);
        }
    }

    pub fn run(&mut self, cmd: &str) {
        let cmd = cmd.trim();
        let echo = format!("{}{}", self.prompt(), cmd);
        self.push(echo);
        if cmd.is_empty() {
            return;
        }
        if cmd == "clear" {
            self.lines.clear();
            return;
        }
        if cmd == "cd" || cmd.starts_with("cd ") {
            let arg = cmd[2..].trim();
            let target = if arg.is_empty() {
                std::env::var("HOME").map(PathBuf::from).unwrap_or_else(|_| self.cwd.clone())
            } else if arg.starts_with('/') {
                PathBuf::from(arg)
            } else {
                self.cwd.join(arg)
            };
            match target.canonicalize() {
                Ok(p) if p.is_dir() => self.cwd = p,
                _ => self.push(format!("cd: no such directory: {}", arg)),
            }
            return;
        }
        if self.builtins_only {
            for l in self.builtin(cmd) {
                self.push(l);
            }
            return;
        }
        self.run_external(cmd);
    }

    fn path(&self, a: &str) -> PathBuf {
        if a.starts_with('/') { PathBuf::from(a) } else { self.cwd.join(a) }
    }

    /// Built-in commands for systems without a shell. No pipes, redirects or programs.
    fn builtin(&mut self, cmd: &str) -> Vec<String> {
        let a = split_args(cmd);
        let (name, rest) = match a.split_first() {
            Some((n, r)) => (n.as_str(), r),
            None => return vec![],
        };
        let one = |s: String| vec![s];
        match name {
            "help" => vec![
                "Built-ins (this system has no shell):".into(),
                "  help echo pwd ls cat cd mkdir touch rm uname date whoami clear".into(),
                "No pipes, redirects or external programs.".into(),
            ],
            "echo" => one(rest.join(" ")),
            "pwd" => one(self.cwd.display().to_string()),
            "whoami" => one("root".into()),
            "date" => one(utc_string(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0))),
            "uname" => one(uname(rest)),
            "ls" => {
                let all = rest.iter().any(|f| f == "-a");
                let target = rest.iter().find(|f| !f.starts_with('-')).map(|f| self.path(f)).unwrap_or_else(|| self.cwd.clone());
                match fs::read_dir(&target) {
                    Ok(rd) => {
                        let mut v: Vec<String> = rd
                            .filter_map(|e| e.ok())
                            .map(|e| format!("{}{}", e.file_name().to_string_lossy(), if e.path().is_dir() { "/" } else { "" }))
                            .filter(|n| all || !n.starts_with('.'))
                            .collect();
                        v.sort_by_key(|n| n.to_lowercase());
                        v
                    }
                    Err(e) => one(format!("ls: {}: {}", target.display(), e)),
                }
            }
            "cat" if rest.is_empty() => one("cat: missing file".into()),
            "cat" => rest
                .iter()
                .flat_map(|f| match fs::read(self.path(f)) {
                    Ok(b) => String::from_utf8_lossy(&b).lines().map(String::from).take(MAX_OUT_LINES).collect(),
                    Err(e) => vec![format!("cat: {}: {}", f, e)],
                })
                .collect(),
            "mkdir" | "touch" | "rm" if rest.is_empty() => one(format!("{}: missing operand", name)),
            "mkdir" => rest.iter().filter_map(|f| fs::create_dir_all(self.path(f)).err().map(|e| format!("mkdir: {}: {}", f, e))).collect(),
            "touch" => rest
                .iter()
                .filter_map(|f| fs::OpenOptions::new().create(true).append(true).open(self.path(f)).err().map(|e| format!("touch: {}: {}", f, e)))
                .collect(),
            "rm" => {
                let rec = rest.iter().any(|f| f == "-r" || f == "-rf");
                rest.iter()
                    .filter(|f| !f.starts_with('-'))
                    .filter_map(|f| {
                        let p = self.path(f);
                        let r = if rec { fs::remove_dir_all(&p).or_else(|_| fs::remove_file(&p)) } else { fs::remove_file(&p) };
                        r.err().map(|e| format!("rm: {}: {}", f, e))
                    })
                    .collect()
            }
            other => one(format!("stem: command not found: {} (no shell here; try `help`)", other)),
        }
    }

    fn run_external(&mut self, cmd: &str) {
        let spawned = Command::new("/bin/sh")
            .arg("-c")
            .arg(cmd)
            .current_dir(&self.cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let mut child = match spawned {
            Ok(c) => c,
            Err(e) => return self.push(format!("error: {}", e)),
        };
        let reader = |mut r: Box<dyn Read + Send>| {
            thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = r.read_to_end(&mut buf);
                String::from_utf8_lossy(&buf).into_owned()
            })
        };
        let t_out = reader(Box::new(child.stdout.take().unwrap()));
        let t_err = reader(Box::new(child.stderr.take().unwrap()));
        let deadline = Instant::now() + self.timeout;
        loop {
            match child.try_wait() {
                Ok(Some(_)) | Err(_) => break,
                Ok(None) if Instant::now() > deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    // Reader threads are left detached: a grandchild may still hold the pipes.
                    return self.push(format!("(timed out after {}s, killed)", self.timeout.as_secs_f32()));
                }
                Ok(None) => thread::sleep(Duration::from_millis(10)),
            }
        }
        let text = t_out.join().unwrap_or_default() + &t_err.join().unwrap_or_default();
        let mut n = 0;
        for l in text.lines() {
            if n == MAX_OUT_LINES {
                self.push("... (output truncated)".into());
                break;
            }
            self.push(l.replace('\t', "    "));
            n += 1;
        }
    }
}

/// Split on whitespace, honouring single and double quotes.
fn split_args(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut quote, mut has) = (vec![], String::new(), None::<char>, false);
    for ch in s.chars() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"') | (None, '\'') => {
                quote = Some(ch);
                has = true;
            }
            (None, c) if c.is_whitespace() => {
                if !cur.is_empty() || has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if !cur.is_empty() || has {
        out.push(cur);
    }
    out
}

/// `uname` from /proc where available. Flags (any of -a -s -n -r -v -m, combinable).
fn uname(flags: &[String]) -> String {
    let rd = |p: &str, d: &str| fs::read_to_string(p).map(|s| s.trim().to_string()).unwrap_or_else(|_| d.to_string());
    let letters: String = flags.iter().filter(|f| f.starts_with('-')).flat_map(|f| f.chars().skip(1)).collect();
    let want = |c: char| letters.contains('a') || letters.contains(c) || (letters.is_empty() && c == 's');
    let fields = [
        ('s', rd("/proc/sys/kernel/ostype", "Linux")),
        ('n', rd("/proc/sys/kernel/hostname", "cultivaros")),
        ('r', rd("/proc/sys/kernel/osrelease", "unknown")),
        ('v', rd("/proc/sys/kernel/version", "unknown")),
        ('m', std::env::consts::ARCH.to_string()),
    ];
    fields.iter().filter(|(c, _)| want(*c)).map(|(_, v)| v.as_str()).collect::<Vec<_>>().join(" ")
}

/// "YYYY-MM-DD HH:MM:SS UTC" from Unix seconds (civil-from-days algorithm).
fn utc_string(secs: u64) -> String {
    let (days, rem) = ((secs / 86400) as i64, secs % 86400);
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC", y, m, d, rem / 3600, (rem / 60) % 60, rem % 60)
}

impl App for Stem {
    fn title(&self) -> String {
        "Stem".into()
    }
    fn size(&self) -> (u32, u32) {
        (600, 380)
    }

    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        c.rrect(Rect::new(8, 8, c.w as i32 - 16, c.h as i32 - 16), 14, Color::rgb(13, 17, 28));
        let fg = Color::rgb(176, 236, 178);
        let rows = ((c.h as i32 - PAD * 2) / LINE_H) as usize;
        let cols = ((c.w as i32 - PAD * 2) / ADV) as usize;
        let keep = rows.saturating_sub(1);
        let end = self.lines.len().saturating_sub(self.scroll);
        let start = end.saturating_sub(keep);
        for (i, l) in self.lines[start..end].iter().enumerate() {
            let s: String = l.chars().take(cols).collect();
            c.text(PAD, PAD + i as i32 * LINE_H, &s, 2, fg);
        }
        let y = PAD + (end - start) as i32 * LINE_H;
        let line = format!("{}{}", self.prompt(), self.input);
        let shown: String = line.chars().rev().take(cols - 1).collect::<Vec<_>>().into_iter().rev().collect();
        let end = c.text(PAD, y, &shown, 2, theme::WHITE);
        c.fill_rect(Rect::new(end, y, 10, 16), theme::accent());
    }

    fn event(&mut self, e: &Event) {
        match *e {
            Event::Char(ch) if !ch.is_control() => {
                self.scroll = 0;
                self.input.push(ch);
            }
            Event::Key(Key::Backspace) => {
                self.input.pop();
            }
            Event::Key(Key::Enter) => {
                self.scroll = 0;
                let cmd = std::mem::take(&mut self.input);
                self.run(&cmd);
            }
            Event::Scroll(_, _, dy) => {
                let max = self.lines.len().saturating_sub(1) as i32;
                self.scroll = (self.scroll as i32 - dy).clamp(0, max) as usize;
            }
            Event::Shortcut(seed::Shortcut::Paste) => {
                self.scroll = 0;
                let clip = seed::clipboard::get();
                self.input.extend(clip.lines().next().unwrap_or("").chars().filter(|c| !c.is_control()));
            }
            Event::Shortcut(sc @ (seed::Shortcut::Copy | seed::Shortcut::Cut)) => {
                let text = if self.input.is_empty() { self.lines.last().cloned().unwrap_or_default() } else { self.input.clone() };
                seed::clipboard::set(&text);
                if sc == seed::Shortcut::Cut {
                    self.input.clear();
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stem() -> Stem {
        Stem::new(std::env::temp_dir().canonicalize().unwrap())
    }
    #[test]
    fn runs_commands_and_captures_output() {
        let mut s = stem();
        s.run("echo hello cultivaros");
        assert!(s.lines.iter().any(|l| l == "hello cultivaros"));
        s.run("echo oops 1>&2");
        assert!(s.lines.iter().any(|l| l == "oops"));
    }
    fn bare() -> Stem {
        let mut s = stem();
        s.builtins_only = true; // behave like the shell-less VM guest
        s
    }
    #[test]
    fn builtins_work_without_a_shell() {
        let d = std::env::temp_dir().join(format!("stem-bi-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let mut s = Stem::new(d.canonicalize().unwrap());
        s.builtins_only = true;
        s.run("echo \"hello   world\" two");
        assert_eq!(s.lines.last().unwrap(), "hello   world two");
        s.run("mkdir Sub");
        s.run("touch b.txt .hidden");
        s.run("ls");
        assert_eq!(&s.lines[s.lines.len() - 2..], ["b.txt", "Sub/"]); // alphabetical, like ls
        s.run("ls -a");
        assert!(s.lines.iter().any(|l| l == ".hidden"));
        fs::write(d.join("b.txt"), "one\ntwo\n").unwrap();
        s.run("cat b.txt");
        assert_eq!(&s.lines[s.lines.len() - 2..], ["one", "two"]);
        s.run("cat nope.txt");
        assert!(s.lines.last().unwrap().starts_with("cat: nope.txt:"));
        s.run("rm b.txt");
        assert!(!d.join("b.txt").exists());
        s.run("rm -r Sub");
        assert!(!d.join("Sub").exists());
        s.run("pwd");
        assert_eq!(s.lines.last().unwrap(), &d.canonicalize().unwrap().display().to_string());
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn uname_and_unknown_commands() {
        let mut s = bare();
        s.run("uname -a");
        let l = s.lines.last().unwrap().clone();
        assert!(l.contains(std::env::consts::ARCH), "{}", l);
        assert!(l.split_whitespace().count() >= 5, "-a prints all five fields: {}", l);
        s.run("uname -m");
        assert_eq!(s.lines.last().unwrap(), std::env::consts::ARCH);
        s.run("frobnicate");
        assert!(s.lines.last().unwrap().contains("command not found: frobnicate"));
        s.run("help");
        assert!(s.lines.iter().any(|l| l.contains("uname")));
    }
    #[test]
    fn date_and_quote_splitting() {
        assert_eq!(utc_string(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(utc_string(1_700_000_000), "2023-11-14 22:13:20 UTC");
        assert_eq!(utc_string(951_782_400), "2000-02-29 00:00:00 UTC"); // leap day
        assert_eq!(split_args("a 'b c' \"d e\"  ''"), ["a", "b c", "d e", ""]);
        assert!(split_args("   ").is_empty());
    }
    #[test]
    fn typing_then_enter_runs() {
        let mut s = stem();
        "echo hi".chars().for_each(|c| s.event(&Event::Char(c)));
        s.event(&Event::Key(Key::Enter));
        assert_eq!(s.input, "");
        assert_eq!(s.lines.last().unwrap(), "hi");
    }
    #[test]
    fn cd_builtin() {
        let mut s = stem();
        s.run("cd /");
        assert_eq!(s.cwd, PathBuf::from("/"));
        s.run("cd /definitely/not/here");
        assert!(s.lines.last().unwrap().starts_with("cd: no such directory"));
        assert_eq!(s.cwd, PathBuf::from("/"));
    }
    #[test]
    fn timeout_kills() {
        let mut s = stem();
        s.timeout = Duration::from_millis(200);
        let t = Instant::now();
        s.run("sleep 5");
        assert!(t.elapsed() < Duration::from_secs(3));
        assert!(s.lines.last().unwrap().contains("timed out"));
    }
    #[test]
    fn output_is_capped() {
        let mut s = stem();
        s.run("yes line | head -n 1000");
        assert!(s.lines.len() < MAX_OUT_LINES + 10);
        assert!(s.lines.last().unwrap().contains("truncated"));
    }

    #[test]
    fn scrollback_and_clipboard() {
        let _g = seed::clipboard::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = bare();
        for i in 0..40 {
            s.run(&format!("echo line{}", i));
        }
        assert_eq!(s.scroll, 0);
        s.event(&Event::Scroll(0, 0, -5)); // wheel up = towards older output
        assert_eq!(s.scroll, 5);
        let mut c = Canvas::new(600, 380);
        s.draw(&mut c);
        s.event(&Event::Scroll(0, 0, 100));
        assert_eq!(s.scroll, 0);
        s.event(&Event::Scroll(0, 0, -100_000));
        assert!(s.scroll < s.lines.len());
        s.event(&Event::Char('x'));
        assert_eq!(s.scroll, 0, "typing snaps back to the prompt");
        s.input.clear();
        seed::clipboard::set("echo pasted\nsecond line");
        s.event(&Event::Shortcut(seed::Shortcut::Paste));
        assert_eq!(s.input, "echo pasted");
        s.event(&Event::Shortcut(seed::Shortcut::Copy));
        assert_eq!(seed::clipboard::get(), "echo pasted");
        s.event(&Event::Shortcut(seed::Shortcut::Cut));
        assert_eq!(s.input, "");
        s.event(&Event::Shortcut(seed::Shortcut::Copy)); // empty input: copies the last output line
        assert_eq!(seed::clipboard::get(), s.lines.last().cloned().unwrap_or_default());
    }
}
