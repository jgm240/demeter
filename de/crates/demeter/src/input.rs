//! Linux evdev input -> seed events. Pure functions over raw `input_event` records, so it is
//! testable on any OS. Assumes a US keyboard layout and QEMU-style absolute tablets (0..32767).
use seed::{combo, Event, Key, Shortcut};

pub const EV_KEY: u16 = 1;
pub const EV_REL: u16 = 2;
pub const EV_ABS: u16 = 3;
const BTN_LEFT: u16 = 0x110;
const ABS_RANGE: i64 = 32767;
const KEY_LEFTSHIFT: u16 = 42;
const KEY_RIGHTSHIFT: u16 = 54;
const KEY_CAPSLOCK: u16 = 58;
const KEY_LEFTCTRL: u16 = 29;
const KEY_RIGHTCTRL: u16 = 97;
const KEY_LEFTALT: u16 = 56;
const KEY_RIGHTALT: u16 = 100;
const KEY_TAB: u16 = 15;
const KEY_ESC: u16 = 1;
const KEY_SYSRQ: u16 = 99; // Print Screen
const REL_WHEEL: u16 = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Raw {
    pub kind: u16,
    pub code: u16,
    pub value: i32,
}

/// Parse 64-bit `struct input_event` records (24 bytes: 16 timeval, u16 type, u16 code, i32 value).
pub fn parse(buf: &[u8]) -> Vec<Raw> {
    buf.chunks_exact(24)
        .map(|r| Raw {
            kind: u16::from_le_bytes([r[16], r[17]]),
            code: u16::from_le_bytes([r[18], r[19]]),
            value: i32::from_le_bytes([r[20], r[21], r[22], r[23]]),
        })
        .collect()
}

/// (normal, shifted) character for a Linux key code on a US layout.
pub fn keymap(code: u16) -> Option<(char, char)> {
    let at = |s: &str, base: u16| s.chars().nth((code - base) as usize);
    match code {
        2..=11 => Some((at("1234567890", 2)?, at("!@#$%^&*()", 2)?)),
        12 => Some(('-', '_')),
        13 => Some(('=', '+')),
        16..=25 => at("qwertyuiop", 16).map(|c| (c, c.to_ascii_uppercase())),
        26 => Some(('[', '{')),
        27 => Some((']', '}')),
        30..=38 => at("asdfghjkl", 30).map(|c| (c, c.to_ascii_uppercase())),
        39 => Some((';', ':')),
        40 => Some(('\'', '"')),
        41 => Some(('`', '~')),
        43 => Some(('\\', '|')),
        44..=50 => at("zxcvbnm", 44).map(|c| (c, c.to_ascii_uppercase())),
        51 => Some((',', '<')),
        52 => Some(('.', '>')),
        53 => Some(('/', '?')),
        57 => Some((' ', ' ')),
        // numeric keypad (assumes Num Lock on)
        55 => Some(('*', '*')),
        74 => Some(('-', '-')),
        78 => Some(('+', '+')),
        98 => Some(('/', '/')),
        83 => Some(('.', '.')),
        82 => Some(('0', '0')),
        71..=73 => at("789", 71).map(|c| (c, c)),
        75..=77 => at("456", 75).map(|c| (c, c)),
        79..=81 => at("123", 79).map(|c| (c, c)),
        117 => Some(('=', '=')),
        _ => None,
    }
}

pub struct Input {
    pub x: i32,
    pub y: i32,
    w: i32,
    h: i32,
    shift: bool,
    caps: bool,
    ctrl: bool,
    alt: bool,
}

impl Input {
    /// Modifier bits for `Event::Combo`.
    fn mods(&self) -> u8 {
        (if self.ctrl { combo::CTRL } else { 0 }) | (if self.alt { combo::ALT } else { 0 }) | (if self.shift { combo::SHIFT } else { 0 })
    }

    pub fn new(w: u32, h: u32) -> Self {
        Input { x: w as i32 / 2, y: h as i32 / 2, w: w as i32, h: h as i32, shift: false, caps: false, ctrl: false, alt: false }
    }

    pub fn handle(&mut self, r: &Raw) -> Vec<Event> {
        match r.kind {
            EV_ABS => {
                match r.code {
                    0 => self.x = (r.value as i64 * (self.w as i64 - 1) / ABS_RANGE).clamp(0, self.w as i64 - 1) as i32,
                    1 => self.y = (r.value as i64 * (self.h as i64 - 1) / ABS_RANGE).clamp(0, self.h as i64 - 1) as i32,
                    _ => return vec![],
                }
                vec![Event::Move(self.x, self.y)]
            }
            EV_REL => {
                match r.code {
                    0 => self.x = (self.x + r.value).clamp(0, self.w - 1),
                    1 => self.y = (self.y + r.value).clamp(0, self.h - 1),
                    REL_WHEEL => return vec![Event::Scroll(self.x, self.y, -r.value * 3)], // wheel up = towards earlier content
                    _ => return vec![],
                }
                vec![Event::Move(self.x, self.y)]
            }
            EV_KEY => self.key(r.code, r.value),
            _ => vec![],
        }
    }

    fn key(&mut self, code: u16, value: i32) -> Vec<Event> {
        match code {
            BTN_LEFT => match value {
                1 => vec![Event::Down(self.x, self.y)],
                0 => vec![Event::Up(self.x, self.y)],
                _ => vec![],
            },
            KEY_LEFTSHIFT | KEY_RIGHTSHIFT => {
                self.shift = value != 0;
                vec![]
            }
            KEY_CAPSLOCK => {
                if value == 1 {
                    self.caps = !self.caps;
                }
                vec![]
            }
            KEY_LEFTCTRL | KEY_RIGHTCTRL => {
                self.ctrl = value != 0;
                vec![]
            }
            KEY_LEFTALT | KEY_RIGHTALT => {
                self.alt = value != 0;
                vec![]
            }
            _ if value == 0 => vec![], // releases of normal keys
            KEY_SYSRQ => vec![Event::Shortcut(Shortcut::Screenshot)],
            KEY_ESC => vec![Event::Key(Key::Escape)],
            KEY_TAB if self.alt => vec![Event::Shortcut(if self.shift { Shortcut::PrevWindow } else { Shortcut::NextWindow })],
            KEY_TAB => vec![Event::Key(Key::Tab)],
            14 => vec![Event::Key(Key::Backspace)],
            28 | 96 => vec![Event::Key(Key::Enter)],
            103 | 108 | 105 | 106 if self.ctrl || self.alt => {
                let k = match code { 103 => combo::UP, 108 => combo::DOWN, 105 => combo::LEFT, _ => combo::RIGHT };
                vec![Event::Combo(self.mods(), k)]
            }
            103 => vec![Event::Key(Key::Up)],
            108 => vec![Event::Key(Key::Down)],
            105 => vec![Event::Key(Key::Left)],
            106 => vec![Event::Key(Key::Right)],
            _ => match keymap(code) {
                Some((lo, _)) if self.ctrl => {
                    let s = match lo {
                        'c' => Shortcut::Copy,
                        'x' => Shortcut::Cut,
                        'v' => Shortcut::Paste,
                        'a' => Shortcut::SelectAll,
                        's' if self.shift => Shortcut::Screenshot,
                        's' => Shortcut::Save,
                        'w' => Shortcut::CloseWindow,
                        'l' => Shortcut::Launcher,
                        other => return vec![Event::Combo(self.mods(), other)],
                    };
                    vec![Event::Shortcut(s)]
                }
                Some((lo, _)) if self.alt => vec![Event::Combo(self.mods(), lo)],
                Some((lo, hi)) => {
                    let upper = if lo.is_ascii_alphabetic() { self.shift ^ self.caps } else { self.shift };
                    vec![Event::Char(if upper { hi } else { lo })]
                }
                None => vec![],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn k(code: u16, value: i32) -> Raw {
        Raw { kind: EV_KEY, code, value }
    }
    fn press(i: &mut Input, code: u16) -> Vec<Event> {
        let v = i.handle(&k(code, 1));
        i.handle(&k(code, 0));
        v
    }

    #[test]
    fn parses_records() {
        let mut rec = vec![0u8; 16];
        rec.extend_from_slice(&1u16.to_le_bytes());
        rec.extend_from_slice(&30u16.to_le_bytes());
        rec.extend_from_slice(&(-2i32).to_le_bytes());
        let mut two = rec.clone();
        two.extend_from_slice(&rec);
        two.extend_from_slice(&[1, 2, 3]); // trailing partial record is ignored
        let v = parse(&two);
        assert_eq!(v, vec![Raw { kind: 1, code: 30, value: -2 }; 2]);
    }

    #[test]
    fn letters_digits_and_shift() {
        let mut i = Input::new(100, 100);
        assert_eq!(press(&mut i, 30), vec![Event::Char('a')]);
        assert_eq!(press(&mut i, 2), vec![Event::Char('1')]);
        i.handle(&k(KEY_LEFTSHIFT, 1));
        assert_eq!(press(&mut i, 30), vec![Event::Char('A')]);
        assert_eq!(press(&mut i, 2), vec![Event::Char('!')]);
        i.handle(&k(KEY_LEFTSHIFT, 0));
        assert_eq!(press(&mut i, 30), vec![Event::Char('a')]);
    }

    #[test]
    fn caps_lock_only_affects_letters() {
        let mut i = Input::new(100, 100);
        press(&mut i, KEY_CAPSLOCK);
        assert_eq!(press(&mut i, 30), vec![Event::Char('A')]);
        assert_eq!(press(&mut i, 2), vec![Event::Char('1')]);
        i.handle(&k(KEY_LEFTSHIFT, 1)); // shift cancels caps for letters
        assert_eq!(press(&mut i, 30), vec![Event::Char('a')]);
    }

    #[test]
    fn special_keys_repeat_and_release() {
        let mut i = Input::new(100, 100);
        assert_eq!(press(&mut i, 28), vec![Event::Key(Key::Enter)]);
        assert_eq!(press(&mut i, 14), vec![Event::Key(Key::Backspace)]);
        assert_eq!(press(&mut i, 105), vec![Event::Key(Key::Left)]);
        assert_eq!(i.handle(&k(14, 2)), vec![Event::Key(Key::Backspace)]); // auto-repeat
        assert_eq!(i.handle(&k(14, 0)), vec![]); // release
        assert_eq!(press(&mut i, 200), vec![]); // unmapped
    }

    #[test]
    fn every_mapped_key_is_sane() {
        let mut seen = std::collections::HashSet::new();
        for code in (0..120u16).filter(|c| !matches!(c, 55 | 71..=83 | 98 | 117)) {
            if let Some((lo, hi)) = keymap(code) {
                assert!(seen.insert(lo) || lo == ' ', "duplicate char {:?} at {}", lo, code);
                assert!(!lo.is_control() && !hi.is_control());
            }
        }
        assert_eq!(seen.len(), 10 + 2 + 10 + 2 + 9 + 4 + 7 + 3 + 1 - 0 - 0); // 48 distinct
    }

    #[test]
    fn numeric_keypad_types_digits_and_operators() {
        let mut i = Input::new(100, 100);
        let typed: String = [82u16, 79, 80, 81, 75, 76, 77, 71, 72, 73, 78, 74, 55, 98, 83, 117]
            .iter()
            .flat_map(|&c| press(&mut i, c))
            .map(|e| match e {
                Event::Char(ch) => ch,
                other => panic!("unexpected {:?}", other),
            })
            .collect();
        assert_eq!(typed, "0123456789+-*/.=");
        i.handle(&k(KEY_LEFTSHIFT, 1)); // shift must not change keypad output
        assert_eq!(press(&mut i, 78), vec![Event::Char('+')]);
        assert_eq!(press(&mut i, 96), vec![Event::Key(Key::Enter)]); // keypad Enter
    }

    #[test]
    fn ctrl_shortcuts_alt_tab_print_screen_esc_and_wheel() {
        let mut i = Input::new(100, 100);
        i.handle(&k(KEY_LEFTCTRL, 1));
        let cases = [(46u16, Shortcut::Copy), (45, Shortcut::Cut), (47, Shortcut::Paste), (30, Shortcut::SelectAll), (31, Shortcut::Save), (17, Shortcut::CloseWindow), (38, Shortcut::Launcher)];
        for (code, want) in cases {
            assert_eq!(press(&mut i, code), vec![Event::Shortcut(want)], "code {}", code);
        }
        assert_eq!(press(&mut i, 48), vec![Event::Combo(combo::CTRL, 'b')], "ctrl+b is reported as a combo and must not type 'b'");
        i.handle(&k(KEY_LEFTSHIFT, 1));
        assert_eq!(press(&mut i, 31), vec![Event::Shortcut(Shortcut::Screenshot)]); // ctrl+shift+s
        i.handle(&k(KEY_LEFTSHIFT, 0));
        i.handle(&k(KEY_LEFTCTRL, 0));
        assert_eq!(press(&mut i, 46), vec![Event::Char('c')], "plain c types again after ctrl is released");
        i.handle(&k(KEY_LEFTALT, 1));
        assert_eq!(press(&mut i, KEY_TAB), vec![Event::Shortcut(Shortcut::NextWindow)]);
        i.handle(&k(KEY_LEFTSHIFT, 1));
        assert_eq!(press(&mut i, KEY_TAB), vec![Event::Shortcut(Shortcut::PrevWindow)]);
        i.handle(&k(KEY_LEFTSHIFT, 0));
        i.handle(&k(KEY_LEFTALT, 0));
        assert_eq!(press(&mut i, KEY_TAB), vec![Event::Key(Key::Tab)]);
        assert_eq!(press(&mut i, KEY_ESC), vec![Event::Key(Key::Escape)]);
        assert_eq!(press(&mut i, KEY_SYSRQ), vec![Event::Shortcut(Shortcut::Screenshot)]);
        let (x, y) = (i.x, i.y);
        assert_eq!(i.handle(&Raw { kind: EV_REL, code: REL_WHEEL, value: 1 }), vec![Event::Scroll(x, y, -3)]);
        assert_eq!(i.handle(&Raw { kind: EV_REL, code: REL_WHEEL, value: -2 }), vec![Event::Scroll(x, y, 6)]);
    }

    #[test]
    fn absolute_pointer_scales_and_clamps() {
        let mut i = Input::new(1280, 800);
        i.handle(&Raw { kind: EV_ABS, code: 0, value: 32767 });
        let e = i.handle(&Raw { kind: EV_ABS, code: 1, value: 0 });
        assert_eq!(e, vec![Event::Move(1279, 0)]);
        i.handle(&Raw { kind: EV_ABS, code: 0, value: 16383 });
        assert_eq!(i.x, 639);
        assert_eq!(i.handle(&Raw { kind: EV_ABS, code: 9, value: 5 }), vec![]);
    }

    #[test]
    fn relative_pointer_and_clicks() {
        let mut i = Input::new(100, 50);
        i.handle(&Raw { kind: EV_REL, code: 0, value: 1000 });
        i.handle(&Raw { kind: EV_REL, code: 1, value: -1000 });
        assert_eq!((i.x, i.y), (99, 0));
        assert_eq!(i.handle(&k(BTN_LEFT, 1)), vec![Event::Down(99, 0)]);
        assert_eq!(i.handle(&k(BTN_LEFT, 0)), vec![Event::Up(99, 0)]);
    }
}
