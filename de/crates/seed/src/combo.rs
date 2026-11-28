//! Keyboard combos such as `ctrl+space` or `ctrl+alt+left`: parsing, display, and the rules for
//! which combos may be assigned. Hosts report a combo as modifier bits plus a character;
//! arrows use the private characters `LEFT`, `RIGHT`, `UP` and `DOWN`.

pub const CTRL: u8 = 1; // Ctrl on Linux, Cmd on macOS
pub const ALT: u8 = 2;
pub const SHIFT: u8 = 4;

pub const LEFT: char = '\u{2190}';
pub const UP: char = '\u{2191}';
pub const RIGHT: char = '\u{2192}';
pub const DOWN: char = '\u{2193}';

/// Combos the system already uses; they cannot be assigned to something else.
const RESERVED: [(u8, char); 9] = [
    (CTRL, 'c'), (CTRL, 'x'), (CTRL, 'v'), (CTRL, 'a'), (CTRL, 's'), (CTRL, 'w'), (CTRL, 'l'), (ALT, '\t'), (CTRL | SHIFT, 's'),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Combo {
    pub mods: u8,
    pub key: char,
}

fn key_name(k: char) -> Option<String> {
    Some(match k {
        ' ' => "space".into(),
        '\t' => "tab".into(),
        LEFT => "left".into(),
        RIGHT => "right".into(),
        UP => "up".into(),
        DOWN => "down".into(),
        c if c.is_ascii_graphic() => c.to_ascii_lowercase().to_string(),
        _ => return None,
    })
}

impl Combo {
    pub fn new(mods: u8, key: char) -> Combo {
        Combo { mods, key: key.to_ascii_lowercase() }
    }

    /// `ctrl+shift+k` form (the saved form).
    pub fn to_text(&self) -> String {
        let mut parts = vec![];
        if self.mods & CTRL != 0 { parts.push("ctrl".to_string()); }
        if self.mods & ALT != 0 { parts.push("alt".to_string()); }
        if self.mods & SHIFT != 0 { parts.push("shift".to_string()); }
        parts.push(key_name(self.key).unwrap_or_else(|| "?".into()));
        parts.join("+")
    }

    /// Human form for menus: `Ctrl+Space`.
    pub fn display(&self) -> String {
        self.to_text().split('+').map(|p| {
            let mut c = p.chars();
            match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => String::new() }
        }).collect::<Vec<_>>().join("+")
    }

    pub fn parse(text: &str) -> Option<Combo> {
        let mut mods = 0;
        let mut key = None;
        for part in text.trim().to_ascii_lowercase().split('+') {
            match part.trim() {
                "ctrl" | "cmd" => mods |= CTRL,
                "alt" | "opt" => mods |= ALT,
                "shift" => mods |= SHIFT,
                "space" => key = Some(' '),
                "tab" => key = Some('\t'),
                "left" => key = Some(LEFT),
                "right" => key = Some(RIGHT),
                "up" => key = Some(UP),
                "down" => key = Some(DOWN),
                p if p.chars().count() == 1 && p.chars().next().unwrap().is_ascii_graphic() => key = Some(p.chars().next().unwrap()),
                _ => return None,
            }
        }
        let c = Combo { mods, key: key? };
        c.assignable().then_some(c)
    }

    /// A combo must include Ctrl or Alt (so it never types text) and must not be a reserved one.
    pub fn assignable(&self) -> bool {
        self.mods & (CTRL | ALT) != 0 && key_name(self.key).is_some() && !RESERVED.contains(&(self.mods, self.key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format_roundtrip() {
        for t in ["ctrl+space", "ctrl+k", "alt+space", "ctrl+alt+left", "ctrl+shift+p", "alt+1"] {
            let c = Combo::parse(t).unwrap_or_else(|| panic!("{}", t));
            assert_eq!(c.to_text(), t);
        }
        assert_eq!(Combo::parse("CMD+K").unwrap(), Combo::new(CTRL, 'k'));
        assert_eq!(Combo::parse("ctrl+space").unwrap().display(), "Ctrl+Space");
    }

    #[test]
    fn unsuitable_combos_are_rejected() {
        for t in ["", "k", "shift+k", "ctrl", "ctrl+", "ctrl+kk", "ctrl+c", "ctrl+l", "alt+tab", "ctrl+shift+s", "ctrl+é", "bogus+k"] {
            assert!(Combo::parse(t).is_none(), "{:?} should be refused", t);
        }
    }
}
