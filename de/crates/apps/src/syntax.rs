//! Syntax highlighting and inline Markdown styling for Sprout. Every character gets a `Style`;
//! styling never changes how wide a character is, so the cursor, selection and mouse clicks
//! keep lining up with the text.
use seed::{theme, Color};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style {
    Plain,
    Keyword,
    Str,
    Comment,
    Number,
    Type,
    Punct,
    Heading,
    Bold,
    Italic,
    Code,
    Marker,
    Link,
    Quote,
    Bullet,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    Plain,
    Rust,
    Python,
    Shell,
    CLike,
    Script,
    Json,
    Toml,
    Markdown,
}

pub fn detect(path: Option<&std::path::Path>) -> Lang {
    let Some(p) = path else { return Lang::Plain };
    match p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("rs") => Lang::Rust,
        Some("py") => Lang::Python,
        Some("sh") | Some("bash") => Lang::Shell,
        Some("c") | Some("h") | Some("cpp") | Some("cc") | Some("hpp") | Some("swift") => Lang::CLike,
        Some("js") | Some("ts") | Some("jsx") | Some("tsx") => Lang::Script,
        Some("json") => Lang::Json,
        Some("toml") | Some("ini") | Some("cfg") | Some("conf") | Some("yaml") | Some("yml") => Lang::Toml,
        Some("md") | Some("markdown") => Lang::Markdown,
        _ => Lang::Plain,
    }
}

pub fn name(l: Lang) -> &'static str {
    match l {
        Lang::Plain => "Text",
        Lang::Rust => "Rust",
        Lang::Python => "Python",
        Lang::Shell => "Shell",
        Lang::CLike => "C-like",
        Lang::Script => "JS/TS",
        Lang::Json => "JSON",
        Lang::Toml => "Config",
        Lang::Markdown => "Markdown",
    }
}

fn keywords(l: Lang) -> &'static [&'static str] {
    match l {
        Lang::Rust => &["fn", "let", "mut", "pub", "use", "mod", "struct", "enum", "impl", "trait", "match", "if", "else", "for", "while", "loop", "return", "self", "Self", "const", "static", "as", "in", "ref", "move", "where", "type", "unsafe", "break", "continue", "true", "false", "crate", "super", "dyn"],
        Lang::Python => &["def", "class", "import", "from", "as", "if", "elif", "else", "for", "while", "return", "with", "try", "except", "finally", "raise", "lambda", "pass", "break", "continue", "and", "or", "not", "in", "is", "None", "True", "False", "yield", "global", "async", "await"],
        Lang::Shell => &["if", "then", "else", "elif", "fi", "for", "while", "do", "done", "case", "esac", "function", "in", "return", "exit", "export", "local", "set", "echo", "cd"],
        Lang::CLike => &["int", "char", "void", "float", "double", "long", "short", "unsigned", "signed", "struct", "enum", "union", "typedef", "static", "const", "if", "else", "for", "while", "do", "switch", "case", "return", "break", "continue", "sizeof", "class", "public", "private", "new", "delete", "func", "let", "var", "import", "true", "false", "nullptr", "NULL"],
        Lang::Script => &["function", "const", "let", "var", "if", "else", "for", "while", "return", "class", "extends", "new", "import", "export", "from", "async", "await", "try", "catch", "throw", "switch", "case", "break", "continue", "true", "false", "null", "undefined", "interface", "type", "this"],
        Lang::Json | Lang::Toml => &["true", "false", "null"],
        _ => &[],
    }
}

fn line_comment(l: Lang) -> Option<&'static str> {
    match l {
        Lang::Rust | Lang::CLike | Lang::Script => Some("//"),
        Lang::Python | Lang::Shell | Lang::Toml => Some("#"),
        _ => None,
    }
}

fn has_block_comments(l: Lang) -> bool {
    matches!(l, Lang::Rust | Lang::CLike | Lang::Script)
}

/// Does `line` end inside a multi-line state, given the state at its start?
/// (Markdown: inside a code fence. C-like languages: inside a block comment.)
pub fn next_state(l: Lang, line: &[char], state: bool) -> bool {
    let s: String = line.iter().collect();
    match l {
        Lang::Markdown => state ^ s.trim_start().starts_with("```"),
        l if has_block_comments(l) => {
            let (mut st, mut i) = (state, 0);
            let c = line;
            while i < c.len() {
                if st {
                    if c[i] == '*' && c.get(i + 1) == Some(&'/') {
                        st = false;
                        i += 1;
                    }
                } else if c[i] == '/' && c.get(i + 1) == Some(&'*') {
                    st = true;
                    i += 1;
                } else if c[i] == '/' && c.get(i + 1) == Some(&'/') {
                    break;
                }
                i += 1;
            }
            st
        }
        _ => false,
    }
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Classify a line of code.
fn code_styles(l: Lang, line: &[char], mut in_block: bool) -> Vec<Style> {
    let n = line.len();
    let mut out = vec![Style::Plain; n];
    let kws = keywords(l);
    let mut i = 0;
    while i < n {
        let c = line[i];
        if in_block {
            out[i] = Style::Comment;
            if c == '*' && line.get(i + 1) == Some(&'/') {
                out[i + 1] = Style::Comment;
                in_block = false;
                i += 1;
            }
            i += 1;
            continue;
        }
        if has_block_comments(l) && c == '/' && line.get(i + 1) == Some(&'*') {
            in_block = true;
            out[i] = Style::Comment;
            out[i + 1] = Style::Comment;
            i += 2;
            continue;
        }
        if let Some(lc) = line_comment(l) {
            let lc: Vec<char> = lc.chars().collect();
            if line[i..].starts_with(&lc) && !(l == Lang::Shell && i > 0 && line[i - 1] == '$') {
                for s in &mut out[i..] {
                    *s = Style::Comment;
                }
                return out;
            }
        }
        if c == '"' || (c == '\'' && l != Lang::Rust) || (c == '`' && matches!(l, Lang::Script)) {
            let q = c;
            let start = i;
            i += 1;
            while i < n && line[i] != q {
                if line[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            let end = (i + 1).min(n);
            for s in &mut out[start..end] {
                *s = Style::Str;
            }
            i = end;
            continue;
        }
        if c.is_ascii_digit() && (i == 0 || !is_ident(line[i - 1])) {
            let start = i;
            while i < n && (line[i].is_ascii_alphanumeric() || line[i] == '.' || line[i] == '_') {
                i += 1;
            }
            for s in &mut out[start..i] {
                *s = Style::Number;
            }
            continue;
        }
        if is_ident(c) {
            let start = i;
            while i < n && is_ident(line[i]) {
                i += 1;
            }
            let w: String = line[start..i].iter().collect();
            let st = if kws.contains(&w.as_str()) {
                Style::Keyword
            } else if (l == Lang::Json || l == Lang::Toml) && line.get(i) == Some(&':') {
                Style::Type
            } else if w.chars().next().map_or(false, |f| f.is_uppercase()) && !matches!(l, Lang::Shell | Lang::Toml) {
                Style::Type
            } else {
                Style::Plain
            };
            for s in &mut out[start..i] {
                *s = st;
            }
            continue;
        }
        if "{}[]()<>;:,=+-*/%&|!^~.?".contains(c) {
            out[i] = Style::Punct;
        }
        i += 1;
    }
    out
}

/// Inline Markdown on a line that is not in a code fence. Markers (`**`, `` ` ``, `#`) get
/// `Style::Marker` so they can be dimmed while the text between them is bold, italic or code.
fn markdown_styles(line: &[char]) -> Vec<Style> {
    let n = line.len();
    let mut out = vec![Style::Plain; n];
    if n == 0 {
        return out;
    }
    let text: String = line.iter().collect();
    let t = text.trim_start();
    let indent = n - t.chars().count();
    if t.starts_with('#') {
        let hashes = t.chars().take_while(|c| *c == '#').count();
        if t.chars().nth(hashes) == Some(' ') {
            for (k, s) in out.iter_mut().enumerate().skip(indent) {
                *s = if k < indent + hashes { Style::Marker } else { Style::Heading };
            }
            return out;
        }
    }
    let mut start = indent;
    if t.starts_with("> ") {
        for s in out.iter_mut() {
            *s = Style::Quote;
        }
        out[indent] = Style::Marker;
        start = indent + 2;
    } else if t.starts_with("- ") || t.starts_with("* ") || t.starts_with("+ ") {
        out[indent] = Style::Bullet;
        start = indent + 2;
    } else if let Some(dot) = t.find(". ") {
        if dot > 0 && dot < 4 && t[..dot].chars().all(|c| c.is_ascii_digit()) {
            for s in out.iter_mut().skip(indent).take(dot + 1) {
                *s = Style::Bullet;
            }
            start = indent + dot + 2;
        }
    }
    let base = out[start.min(n.saturating_sub(1))];
    let mut i = start;
    while i < n {
        let c = line[i];
        let find = |from: usize, pat: &[char]| (from..n.saturating_sub(pat.len() - 1)).find(|&j| line[j..].starts_with(pat));
        if (c == '*' && line.get(i + 1) == Some(&'*')) || (c == '_' && line.get(i + 1) == Some(&'_')) {
            let pat = [c, c];
            if let Some(j) = find(i + 2, &pat) {
                if j > i + 2 {
                    out[i] = Style::Marker;
                    out[i + 1] = Style::Marker;
                    for s in &mut out[i + 2..j] {
                        *s = Style::Bold;
                    }
                    out[j] = Style::Marker;
                    out[j + 1] = Style::Marker;
                    i = j + 2;
                    continue;
                }
            }
        }
        if (c == '*' || c == '_') && line.get(i + 1).map_or(false, |x| *x != c && !x.is_whitespace()) && (i == 0 || !is_ident(line[i - 1])) {
            if let Some(j) = find(i + 1, &[c]) {
                if j > i + 1 && !line[j - 1].is_whitespace() {
                    out[i] = Style::Marker;
                    for s in &mut out[i + 1..j] {
                        *s = Style::Italic;
                    }
                    out[j] = Style::Marker;
                    i = j + 1;
                    continue;
                }
            }
        }
        if c == '`' {
            if let Some(j) = find(i + 1, &['`']) {
                out[i] = Style::Marker;
                for s in &mut out[i + 1..j] {
                    *s = Style::Code;
                }
                out[j] = Style::Marker;
                i = j + 1;
                continue;
            }
        }
        if c == '[' {
            if let Some(mid) = find(i + 1, &[']', '(']) {
                if let Some(end) = find(mid + 2, &[')']) {
                    out[i] = Style::Marker;
                    for s in &mut out[i + 1..mid] {
                        *s = Style::Link;
                    }
                    for s in &mut out[mid..=end] {
                        *s = Style::Marker;
                    }
                    i = end + 1;
                    continue;
                }
            }
        }
        if out[i] == Style::Plain {
            out[i] = base;
        }
        i += 1;
    }
    out
}

/// Styles for every character of `line`. `state` is the multi-line state at the start of the
/// line (see `next_state`).
pub fn styles(l: Lang, line: &[char], state: bool) -> Vec<Style> {
    match l {
        Lang::Plain => vec![Style::Plain; line.len()],
        Lang::Markdown => {
            let s: String = line.iter().collect();
            if state || s.trim_start().starts_with("```") {
                vec![Style::Code; line.len()]
            } else {
                markdown_styles(line)
            }
        }
        l => code_styles(l, line, state),
    }
}

pub fn color(s: Style) -> Color {
    let dark = theme::dark();
    match s {
        Style::Plain => theme::text(),
        Style::Keyword => if dark { Color::rgb(199, 146, 234) } else { Color::rgb(136, 57, 194) },
        Style::Str => if dark { Color::rgb(195, 232, 141) } else { Color::rgb(46, 125, 50) },
        Style::Comment => theme::text_dim(),
        Style::Number => if dark { Color::rgb(247, 140, 108) } else { Color::rgb(201, 82, 20) },
        Style::Type => if dark { Color::rgb(130, 170, 255) } else { Color::rgb(25, 98, 190) },
        Style::Punct => theme::text_dim().lerp(theme::text(), 0.4),
        Style::Heading => theme::accent_dark(),
        Style::Bold => theme::text(),
        Style::Italic => theme::text(),
        Style::Code => if dark { Color::rgb(255, 203, 107) } else { Color::rgb(170, 90, 10) },
        Style::Marker => theme::text_dim().with_alpha_scaled(0.55),
        Style::Link => if dark { Color::rgb(130, 170, 255) } else { Color::rgb(25, 98, 190) },
        Style::Quote => theme::text_dim(),
        Style::Bullet => theme::accent(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(l: Lang, s: &str) -> Vec<Style> {
        styles(l, &s.chars().collect::<Vec<_>>(), false)
    }
    fn word(l: Lang, s: &str, w: &str) -> Style {
        let i = s.find(w).unwrap();
        st(l, s)[i]
    }

    #[test]
    fn detects_languages_by_extension() {
        let d = |p: &str| detect(Some(std::path::Path::new(p)));
        assert_eq!(d("a.rs"), Lang::Rust);
        assert_eq!(d("a.PY"), Lang::Python);
        assert_eq!(d("notes.md"), Lang::Markdown);
        assert_eq!(d("conf.yaml"), Lang::Toml);
        assert_eq!(d("README"), Lang::Plain);
        assert_eq!(detect(None), Lang::Plain);
    }

    #[test]
    fn rust_keywords_strings_numbers_comments_and_types() {
        let s = r#"let x: Vec<u8> = "hi"; // note 42"#;
        assert_eq!(word(Lang::Rust, s, "let"), Style::Keyword);
        assert_eq!(word(Lang::Rust, s, "Vec"), Style::Type);
        assert_eq!(word(Lang::Rust, s, "\"hi\""), Style::Str);
        assert_eq!(word(Lang::Rust, s, "// note"), Style::Comment);
        assert_eq!(st(Lang::Rust, s).len(), s.chars().count(), "one style per character");
        assert_eq!(word(Lang::Rust, "let n = 0x1F + 7;", "0x1F"), Style::Number);
        assert_eq!(word(Lang::Rust, "let a = 'x';", "'x'"), Style::Plain, "a Rust apostrophe may be a lifetime, so it is not a string");
        assert_eq!(word(Lang::Python, "x = 'a # b'  # c", "'a # b'"), Style::Str, "a # inside a string is not a comment");
        assert_eq!(word(Lang::Python, "x = 'a # b'  # c", "# c"), Style::Comment);
        assert_eq!(word(Lang::Shell, "echo $#", "$#"), Style::Plain, "$# is not a comment");
    }

    #[test]
    fn block_comments_carry_over_lines() {
        let l1: Vec<char> = "int a; /* start".chars().collect();
        let l2: Vec<char> = "still comment */ int b;".chars().collect();
        let s1 = next_state(Lang::CLike, &l1, false);
        assert!(s1);
        let styles2 = styles(Lang::CLike, &l2, s1);
        assert_eq!(styles2[0], Style::Comment);
        assert_eq!(styles2[15], Style::Comment, "the closing marker");
        assert_eq!(styles2[17], Style::Keyword, "code resumes after the comment: int");
        assert!(!next_state(Lang::CLike, &l2, s1));
        assert!(!next_state(Lang::CLike, &"x // not /* a block".chars().collect::<Vec<_>>(), false));
    }

    #[test]
    fn json_keys_are_types_and_values_are_styled() {
        let s = r#"{"name": "diomedes", "n": 3, "ok": true}"#;
        assert_eq!(word(Lang::Json, s, "\"diomedes\""), Style::Str);
        assert_eq!(word(Lang::Json, s, "3"), Style::Number);
        assert_eq!(word(Lang::Json, s, "true"), Style::Keyword);
    }

    #[test]
    fn markdown_inline_styles_keep_every_column() {
        for line in ["# Title", "## Sub **x**", "plain **bold** and *it* and `code` and [link](http://x.y)", "- item with **b**", "1. first", "> quote", "```rust", "**unclosed", "a * b * c", "", "[x](", "snake_case_name"] {
            let v = st(Lang::Markdown, line);
            assert_eq!(v.len(), line.chars().count(), "{:?}", line);
        }
        let s = "plain **bold** and *it* and `code` and [link](http://x.y)";
        assert_eq!(word(Lang::Markdown, s, "bold"), Style::Bold);
        assert_eq!(word(Lang::Markdown, s, "**bold"), Style::Marker);
        assert_eq!(word(Lang::Markdown, s, "it*"), Style::Italic);
        assert_eq!(word(Lang::Markdown, s, "code"), Style::Code);
        assert_eq!(word(Lang::Markdown, s, "link"), Style::Link);
        assert_eq!(word(Lang::Markdown, s, "http"), Style::Marker);
        assert_eq!(word(Lang::Markdown, "# Title", "Title"), Style::Heading);
        assert_eq!(word(Lang::Markdown, "# Title", "# "), Style::Marker);
        assert_eq!(word(Lang::Markdown, "- item", "- "), Style::Bullet);
        assert_eq!(word(Lang::Markdown, "#hashtag", "hashtag"), Style::Plain, "no space: not a heading");
        assert_eq!(word(Lang::Markdown, "snake_case_name", "case"), Style::Plain, "underscores inside words are not italics");
        assert_eq!(word(Lang::Markdown, "> wise words", "wise"), Style::Quote);
    }

    #[test]
    fn markdown_fences_switch_state_and_style_code_lines() {
        let fence: Vec<char> = "```rust".chars().collect();
        assert!(next_state(Lang::Markdown, &fence, false));
        assert!(!next_state(Lang::Markdown, &fence, true));
        let inside = styles(Lang::Markdown, &"let x = **not bold**".chars().collect::<Vec<_>>(), true);
        assert!(inside.iter().all(|s| *s == Style::Code));
        for s in [Style::Plain, Style::Keyword, Style::Str, Style::Comment, Style::Number, Style::Type, Style::Punct, Style::Heading, Style::Bold, Style::Italic, Style::Code, Style::Marker, Style::Link, Style::Quote, Style::Bullet] {
            let _ = color(s);
        }
    }
}
