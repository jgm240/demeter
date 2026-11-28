//! A small JSON reader (no dependencies): enough for weather and other web service replies.

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

const MAX_DEPTH: usize = 64;

pub fn parse(s: &str) -> Option<Json> {
    let mut p = P { b: s.as_bytes(), i: 0 };
    p.ws();
    let v = p.value(0)?;
    p.ws();
    if p.i == p.b.len() { Some(v) } else { None }
}

struct P<'a> {
    b: &'a [u8],
    i: usize,
}

impl P<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        if self.b.get(self.i) == Some(&c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn lit(&mut self, word: &str, v: Json) -> Option<Json> {
        if self.b[self.i..].starts_with(word.as_bytes()) {
            self.i += word.len();
            Some(v)
        } else {
            None
        }
    }
    fn value(&mut self, depth: usize) -> Option<Json> {
        if depth > MAX_DEPTH {
            return None;
        }
        match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut out = vec![];
                self.ws();
                if self.eat(b'}') {
                    return Some(Json::Obj(out));
                }
                loop {
                    self.ws();
                    let k = self.string()?;
                    self.ws();
                    if !self.eat(b':') {
                        return None;
                    }
                    self.ws();
                    out.push((k, self.value(depth + 1)?));
                    self.ws();
                    if self.eat(b',') {
                        continue;
                    }
                    return if self.eat(b'}') { Some(Json::Obj(out)) } else { None };
                }
            }
            b'[' => {
                self.i += 1;
                let mut out = vec![];
                self.ws();
                if self.eat(b']') {
                    return Some(Json::Arr(out));
                }
                loop {
                    self.ws();
                    out.push(self.value(depth + 1)?);
                    self.ws();
                    if self.eat(b',') {
                        continue;
                    }
                    return if self.eat(b']') { Some(Json::Arr(out)) } else { None };
                }
            }
            b'"' => self.string().map(Json::Str),
            b't' => self.lit("true", Json::Bool(true)),
            b'f' => self.lit("false", Json::Bool(false)),
            b'n' => self.lit("null", Json::Null),
            _ => {
                let st = self.i;
                while self.i < self.b.len() && matches!(self.b[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                    self.i += 1;
                }
                std::str::from_utf8(&self.b[st..self.i]).ok()?.parse().ok().map(Json::Num)
            }
        }
    }
    fn hex4(&mut self) -> Option<u32> {
        let h = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?;
        self.i += 4;
        u32::from_str_radix(h, 16).ok()
    }
    fn string(&mut self) -> Option<String> {
        if !self.eat(b'"') {
            return None;
        }
        let mut out: Vec<u8> = vec![];
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    let ch = match e {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => {
                            let mut cp = self.hex4()?;
                            if (0xD800..0xDC00).contains(&cp) && self.b[self.i..].starts_with(b"\\u") {
                                self.i += 2;
                                let lo = self.hex4()?;
                                cp = 0x10000 + ((cp - 0xD800) << 10) + (lo.wrapping_sub(0xDC00) & 0x3FF);
                            }
                            char::from_u32(cp).unwrap_or('\u{FFFD}')
                        }
                        other => other as char, // " \ /
                    };
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                }
                _ => out.push(c),
            }
        }
    }
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(v) => v.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn at(&self, i: usize) -> Option<&Json> {
        match self {
            Json::Arr(v) => v.get(i),
            _ => None,
        }
    }
    pub fn items(&self) -> &[Json] {
        match self {
            Json::Arr(v) => v,
            _ => &[],
        }
    }
    /// Follow a dotted path such as `current_condition.0.temp_C`; numbers index arrays.
    pub fn path(&self, path: &str) -> Option<&Json> {
        let mut cur = self;
        for part in path.split('.') {
            cur = match part.parse::<usize>() {
                Ok(i) if matches!(cur, Json::Arr(_)) => cur.at(i)?,
                _ => cur.get(part)?,
            };
        }
        Some(cur)
    }
    /// The text at `path` (strings as they are, numbers and booleans written out), or "".
    pub fn text(&self, path: &str) -> String {
        match self.path(path) {
            Some(Json::Str(s)) => s.clone(),
            Some(Json::Num(n)) => {
                if n.fract() == 0.0 { format!("{}", *n as i64) } else { format!("{}", n) }
            }
            Some(Json::Bool(b)) => b.to_string(),
            _ => String::new(),
        }
    }
    pub fn int(&self, path: &str) -> Option<i32> {
        self.text(path).trim().parse::<f64>().ok().map(|v| v.round() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_values_and_paths() {
        let j = parse(r#" {"a": [1, 2.5, {"b": "x\ny\u00e9\ud83d\ude00"}], "t": true, "n": null, "e": {} , "s":"v"} "#).unwrap();
        assert_eq!(j.text("a.0"), "1");
        assert_eq!(j.text("a.1"), "2.5");
        assert_eq!(j.text("a.2.b"), "x\nyé😀");
        assert_eq!(j.text("t"), "true");
        assert_eq!(j.text("missing.path"), "");
        assert_eq!(j.int("a.1"), Some(3));
        assert_eq!(j.get("a").unwrap().items().len(), 3);
        assert_eq!(j.get("s"), Some(&Json::Str("v".into())));
    }

    #[test]
    fn rejects_bad_input_without_panicking() {
        for bad in ["", "{", "[1,]", "{\"a\" 1}", "\"abc", "tru", "{\"a\":1} x", "[1 2]", "\"\\u12\""] {
            assert!(parse(bad).is_none(), "{:?}", bad);
        }
        let deep = "[".repeat(200) + &"]".repeat(200);
        assert!(parse(&deep).is_none(), "very deep nesting is refused");
    }
}
