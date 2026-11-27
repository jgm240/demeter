//! Tiny XML property-list parser (enough for Info.plist). Binary plists (`bplist00`) are not
//! parsed here; callers convert them first (`plutil -convert xml1`), see `is_binary`.

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Int(i64),
    Bool(bool),
    Array(Vec<Value>),
    Dict(Vec<(String, Value)>),
    Other,
}

impl Value {
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Dict(d) => d.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn str_of(&self, key: &str) -> Option<String> {
        self.get(key).and_then(|v| v.as_str()).map(String::from)
    }
}

pub fn is_binary(data: &[u8]) -> bool {
    data.starts_with(b"bplist00")
}

struct Tag {
    name: String,
    close: bool,
    selfclose: bool,
}

struct P<'a> {
    s: &'a str,
    i: usize,
}

impl<'a> P<'a> {
    fn rest(&self) -> &'a str {
        &self.s[self.i..]
    }

    /// Next real tag, skipping text, `<?..?>`, `<!DOCTYPE..>` and comments.
    fn next_tag(&mut self) -> Result<Tag, String> {
        loop {
            let lt = self.rest().find('<').ok_or("unexpected end of plist")?;
            self.i += lt;
            let r = self.rest();
            if r.starts_with("<!--") {
                let e = r.find("-->").ok_or("unterminated comment")?;
                self.i += e + 3;
            } else if r.starts_with("<?") || r.starts_with("<!") {
                let e = r.find('>').ok_or("unterminated declaration")?;
                self.i += e + 1;
            } else {
                let e = r.find('>').ok_or("unterminated tag")?;
                let inner = &r[1..e];
                self.i += e + 1;
                let close = inner.starts_with('/');
                let selfclose = inner.ends_with('/');
                let name = inner.trim_matches('/').split_whitespace().next().unwrap_or("").to_string();
                return Ok(Tag { name, close, selfclose });
            }
        }
    }

    fn text_to_close(&mut self, name: &str) -> Result<String, String> {
        let end = self.rest().find('<').ok_or("unterminated element")?;
        let text = unescape(&self.rest()[..end]);
        self.i += end;
        let t = self.next_tag()?;
        if !t.close || t.name != name {
            return Err(format!("expected </{}>", name));
        }
        Ok(text)
    }

    fn value_from(&mut self, t: Tag) -> Result<Value, String> {
        match t.name.as_str() {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            "string" if t.selfclose => Ok(Value::Str(String::new())),
            "string" => Ok(Value::Str(self.text_to_close("string")?)),
            "integer" => Ok(Value::Int(self.text_to_close("integer")?.trim().parse().map_err(|_| "bad integer")?)),
            "real" | "date" | "data" if !t.selfclose => {
                self.text_to_close(&t.name)?;
                Ok(Value::Other)
            }
            "array" if t.selfclose => Ok(Value::Array(vec![])),
            "array" => {
                let mut v = vec![];
                loop {
                    let n = self.next_tag()?;
                    if n.close && n.name == "array" {
                        return Ok(Value::Array(v));
                    }
                    v.push(self.value_from(n)?);
                }
            }
            "dict" if t.selfclose => Ok(Value::Dict(vec![])),
            "dict" => {
                let mut d = vec![];
                loop {
                    let k = self.next_tag()?;
                    if k.close && k.name == "dict" {
                        return Ok(Value::Dict(d));
                    }
                    if k.name != "key" {
                        return Err("expected <key>".into());
                    }
                    let key = self.text_to_close("key")?;
                    let vt = self.next_tag()?;
                    d.push((key, self.value_from(vt)?));
                }
            }
            other => Err(format!("unsupported plist element <{}>", other)),
        }
    }
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

pub fn parse(src: &str) -> Result<Value, String> {
    let mut p = P { s: src, i: 0 };
    let t = p.next_tag()?;
    if t.name != "plist" {
        return Err("not a plist".into());
    }
    let first = p.next_tag()?;
    p.value_from(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Fish &amp; Chips</string>
  <key>N</key><integer>42</integer><key>Flag</key><true/>
  <key>List</key><array><string>a</string><string/></array>
  <!-- comment --><key>Empty</key><dict/>
</dict></plist>"#;
    #[test]
    fn parses_info_plist_shapes() {
        let v = parse(SAMPLE).unwrap();
        assert_eq!(v.str_of("CFBundleName").unwrap(), "Fish & Chips");
        assert_eq!(v.get("N"), Some(&Value::Int(42)));
        assert_eq!(v.get("Flag"), Some(&Value::Bool(true)));
        assert_eq!(v.get("List"), Some(&Value::Array(vec![Value::Str("a".into()), Value::Str("".into())])));
        assert_eq!(v.get("Empty"), Some(&Value::Dict(vec![])));
    }
    #[test]
    fn rejects_garbage() {
        assert!(parse("hello").is_err());
        assert!(parse("<plist><dict><key>a</key></dict></plist>").is_err());
        assert!(is_binary(b"bplist00xx"));
    }
}
