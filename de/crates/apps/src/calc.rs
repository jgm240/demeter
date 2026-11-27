//! Calc: four-function calculator, evaluated left to right.
use seed::{theme, ui, App, Canvas, Event, Key, Rect};

const KEYS: [[&str; 4]; 5] = [
    ["C", "+/-", "%", "/"],
    ["7", "8", "9", "*"],
    ["4", "5", "6", "-"],
    ["1", "2", "3", "+"],
    ["0", ".", "<", "="],
];
const PAD: i32 = 12;
const TOP: i32 = 84;
const CELL_H: i32 = 54;

pub struct Calc {
    pub display: String,
    acc: f64,
    op: Option<char>,
    fresh: bool,
}

fn fmt(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e12 {
        return format!("{}", v as i64);
    }
    let s = format!("{:.8}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl Calc {
    pub fn new() -> Self {
        Calc { display: "0".into(), acc: 0.0, op: None, fresh: true }
    }

    fn value(&self) -> f64 {
        self.display.parse().unwrap_or(0.0)
    }

    fn apply(&mut self) -> bool {
        if let Some(op) = self.op {
            let b = self.value();
            let r = match op {
                '+' => self.acc + b,
                '-' => self.acc - b,
                '*' => self.acc * b,
                _ => {
                    if b == 0.0 {
                        self.display = "Error".into();
                        self.op = None;
                        self.acc = 0.0;
                        self.fresh = true;
                        return false;
                    }
                    self.acc / b
                }
            };
            self.display = fmt(r);
        }
        true
    }

    /// Press a key: digits, `.`, `+ - * /`, `=`, `C`, `n` (negate), `%`, `<` (backspace).
    pub fn press(&mut self, k: char) {
        match k {
            '0'..='9' => {
                if self.fresh || self.display == "0" {
                    self.display = k.to_string();
                } else if self.display.len() < 12 {
                    self.display.push(k);
                }
                self.fresh = false;
            }
            '.' => {
                if self.fresh {
                    self.display = "0.".into();
                    self.fresh = false;
                } else if !self.display.contains('.') {
                    self.display.push('.');
                }
            }
            '+' | '-' | '*' | '/' => {
                if self.op.is_some() && !self.fresh && !self.apply() {
                    return;
                }
                self.acc = self.value();
                self.op = Some(k);
                self.fresh = true;
            }
            '=' => {
                if self.op.is_some() && self.apply() {
                    self.op = None;
                    self.fresh = true;
                }
            }
            'C' => *self = Calc::new(),
            'n' => {
                if self.display != "Error" && self.display != "0" {
                    if let Some(s) = self.display.strip_prefix('-') {
                        self.display = s.to_string();
                    } else {
                        self.display.insert(0, '-');
                    }
                }
            }
            '%' => {
                if self.display != "Error" {
                    self.display = fmt(self.value() / 100.0);
                    self.fresh = true;
                }
            }
            '<' => {
                if !self.fresh && self.display.len() > 1 {
                    self.display.pop();
                    if self.display == "-" {
                        self.display = "0".into();
                    }
                } else if !self.fresh {
                    self.display = "0".into();
                }
            }
            _ => {}
        }
    }

    fn key_rect(&self, row: usize, col: usize, w: u32) -> Rect {
        let cw = (w as i32 - PAD * 2) / 4;
        Rect::new(PAD + col as i32 * cw + 3, TOP + row as i32 * CELL_H + 3, cw - 6, CELL_H - 6)
    }
}

impl Default for Calc {
    fn default() -> Self {
        Self::new()
    }
}

impl App for Calc {
    fn title(&self) -> String {
        "Calc".into()
    }
    fn size(&self) -> (u32, u32) {
        (264, (TOP + CELL_H * 5 + PAD) as u32)
    }

    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        let disp = Rect::new(PAD, 12, c.w as i32 - PAD * 2, 62);
        ui::card(c, disp);
        let w = Canvas::text_width(&self.display, 3) - 3;
        c.text(disp.x + disp.w - w - 18, disp.y + (disp.h - 21) / 2, &self.display, 3, theme::text());
        for (r, row) in KEYS.iter().enumerate() {
            for (col, k) in row.iter().enumerate() {
                let rect = self.key_rect(r, col, c.w);
                let (fill, fg, outline) = match *k {
                    "=" => (theme::accent(), theme::on_accent(), false),
                    "/" | "*" | "-" | "+" => (theme::accent_soft(), theme::accent_dark(), false),
                    "C" | "+/-" | "%" | "<" => (theme::panel(), theme::text(), true),
                    _ => (theme::surface(), theme::text(), true),
                };
                c.rrect(rect, 14, fill);
                if outline {
                    c.rrect_stroke(rect, 14, theme::border());
                }
                c.text_center(rect, k, 2, fg);
            }
        }
    }

    fn event(&mut self, e: &Event) {
        let (w, _) = self.size();
        match *e {
            Event::Down(x, y) => {
                for (r, row) in KEYS.iter().enumerate() {
                    for (col, k) in row.iter().enumerate() {
                        if self.key_rect(r, col, w).contains(x, y) {
                            self.press(if *k == "+/-" { 'n' } else { k.chars().next().unwrap() });
                        }
                    }
                }
            }
            Event::Char(ch) => self.press(match ch {
                'c' => 'C',
                'x' => '*',
                other => other,
            }),
            Event::Key(Key::Enter) => self.press('='),
            Event::Shortcut(seed::Shortcut::Copy | seed::Shortcut::Cut) => seed::clipboard::set(&self.display),
            Event::Shortcut(seed::Shortcut::Paste) => {
                let clip = seed::clipboard::get();
                let digits: String = clip.trim().chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
                if !digits.is_empty() {
                    self.display = "0".into();
                    self.fresh = true;
                    digits.chars().for_each(|c| self.press(c));
                }
            }
            Event::Key(Key::Backspace) => self.press('<'),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(s: &str) -> String {
        let mut c = Calc::new();
        s.chars().for_each(|k| c.press(k));
        c.display
    }
    #[test]
    fn arithmetic() {
        assert_eq!(run("2+3="), "5");
        assert_eq!(run("2+3*4="), "20"); // left to right
        assert_eq!(run("0.1+0.2="), "0.3");
        assert_eq!(run("9/2="), "4.5");
        assert_eq!(run("12<<5+1="), "6");
    }
    #[test]
    fn errors_and_recovery() {
        assert_eq!(run("1/0="), "Error");
        assert_eq!(run("1/0=7"), "7");
        assert_eq!(run("5n"), "-5");
        assert_eq!(run("50%"), "0.5");
        assert_eq!(run("5+C"), "0");
    }
    #[test]
    fn clicking_buttons() {
        let mut c = Calc::new();
        let (w, _) = c.size();
        let center = |c: &Calc, r, col| {
            let k = c.key_rect(r, col, w);
            (k.x + k.w / 2, k.y + k.h / 2)
        };
        for (r, col) in [(3, 0), (3, 3), (3, 1), (4, 3)] {
            let (x, y) = center(&c, r, col);
            c.event(&Event::Down(x, y));
        }
        assert_eq!(c.display, "3"); // 1 + 2 =
    }

    #[test]
    fn copy_and_paste_numbers() {
        let _g = seed::clipboard::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let mut c = Calc::new();
        "6*7=".chars().for_each(|k| c.press(k));
        c.event(&Event::Shortcut(seed::Shortcut::Copy));
        assert_eq!(seed::clipboard::get(), "42");
        seed::clipboard::set(" 3.5 apples ");
        c.event(&Event::Shortcut(seed::Shortcut::Paste));
        assert_eq!(c.display, "3.5");
        c.press('*');
        c.press('2');
        c.press('=');
        assert_eq!(c.display, "7");
        seed::clipboard::set("no digits here");
        c.event(&Event::Shortcut(seed::Shortcut::Paste)); // nothing to paste: unchanged
        assert_eq!(c.display, "7");
    }
}
