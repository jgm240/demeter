//! The lock screen: blurred wallpaper, big clock, and a password field. The password is
//! checked against a salted hash stored in settings (`lock_hash`). This is a convenience lock to
//! keep a passer-by out, not account security: anyone with the machine can still reboot it.
use seed::{localtime, settings, sha256, theme, Canvas, Color, Event, Key, Rect, Shortcut};

pub const MAX_TRIES: u32 = 5;
pub const PENALTY_MS: u64 = 30_000;

#[derive(Debug, PartialEq)]
pub enum Outcome {
    None,
    Unlock,
}

pub struct Lock {
    w: i32,
    h: i32,
    backdrop: Canvas,
    input: String,
    pub error: Option<String>,
    tries: u32,
    blocked_until: u64,
    now: u64,
}

/// Is a lock password set?
pub fn has_password() -> bool {
    settings::get("lock_hash").is_some()
}

/// Set (or with an empty string, remove) the lock password.
pub fn set_password(pw: &str) {
    if pw.is_empty() {
        settings::set("lock_hash", "");
    } else {
        let salt = format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(1));
        settings::set("lock_hash", &sha256::hash_password(pw, &salt[salt.len().saturating_sub(12)..]));
    }
}

impl Lock {
    pub fn new(w: i32, h: i32, backdrop: Canvas, now_ms: u64) -> Lock {
        Lock { w, h, backdrop, input: String::new(), error: None, tries: 0, blocked_until: 0, now: now_ms }
    }

    pub fn set_now(&mut self, now_ms: u64) {
        self.now = now_ms;
    }

    pub fn typed_len(&self) -> usize {
        self.input.chars().count()
    }

    fn try_unlock(&mut self) -> Outcome {
        if self.now < self.blocked_until {
            self.error = Some(format!("Too many tries. Wait {} s", (self.blocked_until - self.now) / 1000 + 1));
            return Outcome::None;
        }
        let ok = match settings::get("lock_hash") {
            None => true, // no password set: Enter unlocks
            Some(h) => sha256::check_password(&self.input, &h),
        };
        if ok {
            return Outcome::Unlock;
        }
        self.tries += 1;
        self.input.clear();
        if self.tries >= MAX_TRIES {
            self.tries = 0;
            self.blocked_until = self.now + PENALTY_MS;
            self.error = Some("Too many tries. Wait 30 s".into());
        } else {
            self.error = Some("Wrong password".into());
        }
        Outcome::None
    }

    pub fn event(&mut self, e: &Event) -> Outcome {
        match *e {
            Event::Key(Key::Enter) => return self.try_unlock(),
            Event::Key(Key::Backspace) => {
                self.input.pop();
                self.error = None;
            }
            Event::Key(Key::Escape) => {
                self.input.clear();
                self.error = None;
            }
            Event::Char(c) if !c.is_control() && self.input.chars().count() < 64 => {
                self.input.push(c);
                self.error = None;
            }
            Event::Shortcut(Shortcut::Paste) => {} // no pasting into a password field
            _ => {}
        }
        Outcome::None
    }

    pub fn draw(&self, c: &mut Canvas) {
        c.blit(&self.backdrop, 0, 0);
        c.fill_rect(Rect::new(0, 0, self.w, self.h), Color::rgba(0, 0, 0, 120));
        let l = localtime::now();
        let t = localtime::clock_text(&l, settings::clock24()).replace(" AM", "").replace(" PM", "");
        let scale = (self.h / 90).clamp(4, 14);
        let tw = Canvas::text_width(&t, scale);
        let cy = self.h / 3;
        c.text((self.w - tw) / 2, cy, &t, scale, Color::rgb(255, 255, 255));
        let date = format!("{}, {} {}", localtime::WEEKDAYS[l.weekday as usize % 7], localtime::MONTHS[(l.month as usize + 11) % 12], l.day);
        let dw = Canvas::text_width(&date, 3);
        c.text((self.w - dw) / 2, cy + scale * 8 + 12, &date, 3, Color::rgb(230, 236, 232));
        // password field
        let fw = 300;
        let f = Rect::new((self.w - fw) / 2, cy + scale * 8 + 80, fw, 44);
        c.rrect(f, 22, Color::rgba(255, 255, 255, 60));
        c.rrect_stroke(f, 22, Color::rgba(255, 255, 255, 110));
        if has_password() {
            if self.input.is_empty() {
                c.text_center(f, "Password", 2, Color::rgba(255, 255, 255, 170));
            } else {
                let n = self.typed_len().min(20) as i32;
                let x0 = f.x + (f.w - n * 16) / 2 + 8;
                for i in 0..n {
                    c.circle(x0 + i * 16, f.y + f.h / 2, 5, Color::rgb(255, 255, 255));
                }
            }
        } else {
            c.text_center(f, "Press Enter", 2, Color::rgba(255, 255, 255, 200));
        }
        if let Some(msg) = &self.error {
            let mw = Canvas::text_width(msg, 2);
            c.text((self.w - mw) / 2, f.y + f.h + 16, msg, 2, Color::rgb(255, 170, 160));
        }
        let hint = if has_password() { "Type your password and press Enter" } else { "No password set: add one in Settings > Security" };
        let hw = Canvas::text_width(hint, 2);
        c.text((self.w - hw) / 2, self.h - 48, hint, 2, Color::rgba(255, 255, 255, 150));
        let _ = theme::accent();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lock() -> Lock {
        Lock::new(800, 600, Canvas::new(800, 600), 1000)
    }
    fn type_str(l: &mut Lock, t: &str) {
        for ch in t.chars() {
            l.event(&Event::Char(ch));
        }
    }

    #[test]
    fn without_a_password_enter_unlocks() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        let mut l = lock();
        assert_eq!(l.event(&Event::Key(Key::Enter)), Outcome::Unlock);
    }

    #[test]
    fn password_must_match_and_wrong_tries_are_limited() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        set_password("open sesame");
        assert!(has_password());
        assert!(!settings::get("lock_hash").unwrap().contains("open sesame"), "only the hash is stored");
        let mut l = lock();
        type_str(&mut l, "nope");
        assert_eq!(l.event(&Event::Key(Key::Enter)), Outcome::None);
        assert_eq!(l.error.as_deref(), Some("Wrong password"));
        assert_eq!(l.typed_len(), 0, "the field is cleared after a miss");
        for _ in 0..MAX_TRIES - 1 {
            type_str(&mut l, "bad");
            l.event(&Event::Key(Key::Enter));
        }
        assert!(l.error.as_deref().unwrap().starts_with("Too many"));
        type_str(&mut l, "open sesame");
        assert_eq!(l.event(&Event::Key(Key::Enter)), Outcome::None, "even the right password waits during the penalty");
        l.set_now(1000 + PENALTY_MS + 1);
        assert_eq!(l.event(&Event::Key(Key::Enter)), Outcome::Unlock);
        set_password("");
        assert!(!has_password());
        settings::reset_for_tests();
    }

    #[test]
    fn editing_keys_and_drawing() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        set_password("pw1234");
        let mut l = lock();
        type_str(&mut l, "abc");
        l.event(&Event::Key(Key::Backspace));
        assert_eq!(l.typed_len(), 2);
        l.event(&Event::Key(Key::Escape));
        assert_eq!(l.typed_len(), 0);
        l.event(&Event::Shortcut(Shortcut::Paste));
        assert_eq!(l.typed_len(), 0, "paste is ignored");
        type_str(&mut l, "x");
        let mut c = Canvas::new(800, 600);
        l.draw(&mut c);
        set_password("");
        l.draw(&mut c);
        settings::reset_for_tests();
    }
}
