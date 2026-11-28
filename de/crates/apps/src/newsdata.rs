//! News data: reading RSS and Atom feeds (BBC, NPR, The Guardian, ...), the list of feeds the user
//! follows and an offline cache. Shared by the News app and the desktop widget.
use crate::net::{self, Fetcher};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq)]
pub struct Feed {
    pub name: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub source: String,
    pub title: String,
    pub link: String,
    pub summary: String,
    /// Unix time; 0 when the feed gave no date.
    pub ts: i64,
}

/// Feeds offered when the user has not chosen any.
pub const DEFAULT_FEEDS: &[(&str, &str)] = &[
    ("BBC News", "https://feeds.bbci.co.uk/news/rss.xml"),
    ("BBC World", "https://feeds.bbci.co.uk/news/world/rss.xml"),
    ("BBC Technology", "https://feeds.bbci.co.uk/news/technology/rss.xml"),
    ("NPR News", "https://feeds.npr.org/1001/rss.xml"),
    ("The Guardian", "https://www.theguardian.com/world/rss"),
    ("DW", "https://rss.dw.com/rdf/rss-en-all"),
];

/// More well-known feeds a user can add by name in the News app.
pub const MORE_FEEDS: &[(&str, &str)] = &[
    ("Al Jazeera", "https://www.aljazeera.com/xml/rss/all.xml"),
    ("Hacker News", "https://hnrss.org/frontpage"),
    ("BBC Science", "https://feeds.bbci.co.uk/news/science_and_environment/rss.xml"),
    ("BBC Sport", "https://feeds.bbci.co.uk/sport/rss.xml"),
];

pub fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

// ---- text ---------------------------------------------------------------------------------

pub fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').filter(|&e| e <= 10);
        let ent = end.map(|e| &rest[1..e]);
        let rep: Option<String> = match ent {
            Some("amp") => Some("&".into()),
            Some("lt") => Some("<".into()),
            Some("gt") => Some(">".into()),
            Some("quot") => Some("\"".into()),
            Some("apos") => Some("'".into()),
            Some("nbsp") => Some(" ".into()),
            Some(n) if n.starts_with("#x") || n.starts_with("#X") => u32::from_str_radix(&n[2..], 16).ok().and_then(char::from_u32).map(String::from),
            Some(n) if n.starts_with('#') => n[1..].parse::<u32>().ok().and_then(char::from_u32).map(String::from),
            _ => None,
        };
        match (rep, end) {
            (Some(r), Some(e)) => {
                out.push_str(&r);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Plain text from a feed field: CDATA unwrapped, markup removed, entities decoded.
pub fn clean(raw: &str) -> String {
    let t = raw.trim();
    let t = t.strip_prefix("<![CDATA[").and_then(|x| x.strip_suffix("]]>")).unwrap_or(t);
    squash(&decode_entities(&strip_tags(&decode_entities(t))))
}

// ---- dates --------------------------------------------------------------------------------

pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn month(s: &str) -> Option<i64> {
    ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"].iter().position(|m| s.to_ascii_lowercase().starts_with(m)).map(|i| i as i64 + 1)
}

fn zone_offset(z: &str) -> i64 {
    let z = z.trim();
    if z.is_empty() || z.eq_ignore_ascii_case("z") || z.eq_ignore_ascii_case("gmt") || z.eq_ignore_ascii_case("utc") || z.eq_ignore_ascii_case("ut") {
        return 0;
    }
    let (sign, rest) = match z.as_bytes()[0] {
        b'+' => (1, &z[1..]),
        b'-' => (-1, &z[1..]),
        _ => return 0,
    };
    let digits: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 4 {
        return 0;
    }
    let (h, m) = (digits[..2].parse::<i64>().unwrap_or(0), digits[2..4].parse::<i64>().unwrap_or(0));
    sign * (h * 3600 + m * 60)
}

/// Unix time from an RSS date ("Sat, 28 Nov 2026 10:15:00 GMT") or an Atom one ("2026-11-28T10:15:00Z").
pub fn parse_date(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.len() >= 10 && s.as_bytes()[4] == b'-' && s.as_bytes()[7] == b'-' {
        let (y, mo, d) = (s[..4].parse::<i64>().ok()?, s[5..7].parse::<i64>().ok()?, s[8..10].parse::<i64>().ok()?);
        let (mut h, mut mi, mut se, mut off) = (0, 0, 0, 0);
        if s.len() >= 16 && (s.as_bytes()[10] == b'T' || s.as_bytes()[10] == b' ') {
            h = s[11..13].parse::<i64>().ok()?;
            mi = s[14..16].parse::<i64>().ok()?;
            let mut rest = &s[16..];
            if rest.starts_with(':') && rest.len() >= 3 {
                se = rest[1..3].parse::<i64>().ok()?;
                rest = &rest[3..];
            }
            if rest.starts_with('.') {
                rest = rest.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
            }
            off = zone_offset(rest);
        }
        return Some(days_from_civil(y, mo, d) * 86400 + h * 3600 + mi * 60 + se - off);
    }
    let parts: Vec<&str> = s.split_whitespace().collect();
    let parts: Vec<&str> = if parts.first().map_or(false, |p| p.ends_with(',')) { parts[1..].to_vec() } else { parts };
    if parts.len() < 3 {
        return None;
    }
    let d = parts[0].parse::<i64>().ok()?;
    let mo = month(parts[1])?;
    let mut y = parts[2].parse::<i64>().ok()?;
    if y < 100 {
        y += if y < 70 { 2000 } else { 1900 };
    }
    let (mut h, mut mi, mut se) = (0, 0, 0);
    if let Some(t) = parts.get(3) {
        let mut it = t.split(':');
        h = it.next()?.parse().ok()?;
        mi = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        se = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    }
    let off = parts.get(4).map_or(0, |z| zone_offset(z));
    Some(days_from_civil(y, mo, d) * 86400 + h * 3600 + mi * 60 + se - off)
}

/// "5 min ago", "3 h ago", "2 days ago"; "" when the time is unknown.
pub fn ago(ts: i64, now: i64) -> String {
    if ts <= 0 {
        return String::new();
    }
    let d = (now - ts).max(0);
    match d {
        0..=89 => "just now".into(),
        90..=3599 => format!("{} min ago", (d + 30) / 60),
        3600..=86399 => format!("{} h ago", d / 3600),
        _ => {
            let days = d / 86400;
            if days == 1 { "1 day ago".into() } else { format!("{} days ago", days) }
        }
    }
}

// ---- feeds --------------------------------------------------------------------------------

fn blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let (open, close) = (format!("<{}", tag), format!("</{}>", tag));
    let mut out = vec![];
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        if !after.starts_with(|c: char| c == '>' || c == ' ' || c == '\n' || c == '\r' || c == '\t' || c == '/') {
            rest = after;
            continue;
        }
        let Some(gt) = after.find('>') else { break };
        let body = &after[gt + 1..];
        match body.find(&close) {
            Some(e) => {
                out.push(&body[..e]);
                rest = &body[e + close.len()..];
            }
            None => break,
        }
    }
    out
}

fn tag_text(block: &str, name: &str) -> Option<String> {
    blocks(block, name).first().map(|b| b.to_string())
}

fn atom_link(block: &str) -> Option<String> {
    let mut rest = block;
    while let Some(i) = rest.find("<link") {
        let after = &rest[i..];
        let end = after.find('>')?;
        let tag = &after[..end];
        if let Some(h) = tag.find("href=\"") {
            let v = &tag[h + 6..];
            if let Some(q) = v.find('"') {
                if !tag.contains("rel=\"self\"") && !tag.contains("rel=\"enclosure\"") {
                    return Some(decode_entities(&v[..q]));
                }
            }
        }
        rest = &after[end..];
    }
    None
}

/// Read the items of an RSS, RDF or Atom document.
pub fn parse_feed(xml: &str, source: &str) -> Vec<Item> {
    let mut entries = blocks(xml, "item");
    if entries.is_empty() {
        entries = blocks(xml, "entry");
    }
    entries
        .into_iter()
        .filter_map(|b| {
            let title = clean(&tag_text(b, "title")?);
            if title.is_empty() {
                return None;
            }
            let link = tag_text(b, "link").map(|l| clean(&l)).filter(|l| !l.is_empty()).or_else(|| atom_link(b)).unwrap_or_default();
            let summary = ["description", "summary", "content:encoded", "content"].iter().find_map(|t| tag_text(b, t)).map(|s| clean(&s)).unwrap_or_default();
            let summary: String = summary.chars().take(700).collect();
            let date = ["pubDate", "published", "updated", "dc:date"].iter().find_map(|t| tag_text(b, t)).map(|s| clean(&s));
            Some(Item { source: source.to_string(), title, link, summary, ts: date.and_then(|d| parse_date(&d)).unwrap_or(0) })
        })
        .collect()
}

// ---- the feed list and the cache ----------------------------------------------------------

pub fn feeds_path(home: &Path) -> PathBuf {
    home.join(".diomedes/feeds.txt")
}
pub fn cache_path(home: &Path) -> PathBuf {
    home.join(".diomedes/cache/news.tsv")
}

pub fn default_feeds() -> Vec<Feed> {
    DEFAULT_FEEDS.iter().map(|(n, u)| Feed { name: n.to_string(), url: u.to_string() }).collect()
}

pub fn load_feeds(home: &Path) -> Vec<Feed> {
    match fs::read_to_string(feeds_path(home)) {
        Ok(t) => t
            .lines()
            .filter_map(|l| {
                let (n, u) = l.split_once('|')?;
                net::url_ok(u.trim()).then(|| Feed { name: n.trim().to_string(), url: u.trim().to_string() })
            })
            .collect(),
        Err(_) => default_feeds(),
    }
}

pub fn save_feeds(home: &Path, feeds: &[Feed]) {
    let p = feeds_path(home);
    if let Some(d) = p.parent() {
        let _ = fs::create_dir_all(d);
    }
    let body: String = feeds.iter().map(|f| format!("{}|{}\n", f.name.replace(['|', '\n'], " "), f.url)).collect();
    let _ = fs::write(p, body);
}

fn host_of(url: &str) -> String {
    let u = url.split("://").nth(1).unwrap_or(url);
    let h = u.split('/').next().unwrap_or(u);
    h.strip_prefix("www.").unwrap_or(h).to_string()
}

/// Add a feed from what the user typed: a web address, a known name ("Al Jazeera") or "Name address".
pub fn add_feed(feeds: &mut Vec<Feed>, input: &str) -> Result<String, String> {
    let input = input.trim();
    let known = DEFAULT_FEEDS.iter().chain(MORE_FEEDS).find(|(n, _)| n.eq_ignore_ascii_case(input));
    let feed = if let Some((n, u)) = known {
        Feed { name: n.to_string(), url: u.to_string() }
    } else if let Some((name, url)) = input.rsplit_once(' ').filter(|(_, u)| net::url_ok(u)) {
        Feed { name: name.trim().to_string(), url: url.to_string() }
    } else if net::url_ok(input) {
        Feed { name: host_of(input), url: input.to_string() }
    } else {
        return Err("Type a web address (https://...) or a name such as BBC Sport".into());
    };
    if feeds.iter().any(|f| f.url == feed.url) {
        return Err("Already in the list".into());
    }
    let name = feed.name.clone();
    feeds.push(feed);
    Ok(name)
}

pub fn load_cache(home: &Path) -> (Vec<Item>, i64) {
    let Ok(t) = fs::read_to_string(cache_path(home)) else { return (vec![], 0) };
    let mut lines = t.lines();
    let fetched = lines.next().and_then(|l| l.strip_prefix("# ")).and_then(|x| x.parse().ok()).unwrap_or(0);
    let items = lines
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() == 5).then(|| Item { ts: f[0].parse().unwrap_or(0), source: f[1].into(), title: f[2].into(), link: f[3].into(), summary: f[4].into() })
        })
        .collect();
    (items, fetched)
}

pub fn save_cache(home: &Path, items: &[Item], fetched: i64) {
    let p = cache_path(home);
    if let Some(d) = p.parent() {
        let _ = fs::create_dir_all(d);
    }
    let one = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let mut body = format!("# {}\n", fetched);
    for i in items {
        body.push_str(&format!("{}\t{}\t{}\t{}\t{}\n", i.ts, one(&i.source), one(&i.title), one(&i.link), one(&i.summary)));
    }
    let _ = fs::write(p, body);
}

/// Download every feed (in parallel). Returns the newest items first, and a message for each feed
/// that could not be read.
pub fn refresh(fetcher: &dyn Fetcher, feeds: &[Feed], per_feed: usize) -> (Vec<Item>, Vec<String>) {
    let results: Vec<(String, Result<Vec<Item>, String>)> = std::thread::scope(|s| {
        let handles: Vec<_> = feeds
            .iter()
            .map(|f| {
                s.spawn(move || {
                    let r = fetcher.get(&f.url).map(|xml| parse_feed(&xml, &f.name)).and_then(|v| if v.is_empty() { Err("no stories found".to_string()) } else { Ok(v) });
                    (f.name.clone(), r)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| ("?".into(), Err("crashed".into())))).collect()
    });
    let (mut items, mut errors) = (vec![], vec![]);
    for (name, r) in results {
        match r {
            Ok(v) => items.extend(v.into_iter().take(per_feed)),
            Err(e) => errors.push(format!("{}: {}", name, e)),
        }
    }
    items.sort_by(|a, b| b.ts.cmp(&a.ts));
    (items, errors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Fake;

    const RSS: &str = r#"<?xml version="1.0"?><rss><channel><title>BBC News</title><item>
        <title><![CDATA[Rain &amp; floods hit the coast]]></title>
        <description><![CDATA[<p>Heavy rain &lt;b&gt;continues&lt;/b&gt; across the south.</p>]]></description>
        <link>https://www.bbc.co.uk/news/a</link><pubDate>Sat, 28 Nov 2026 10:15:00 GMT</pubDate></item>
        <item><title>Second &#8211; story</title><description>Plain text</description><link>https://x/b</link><pubDate>Sat, 28 Nov 2026 08:00:00 +0100</pubDate></item>
        <item><title></title></item></channel></rss>"#;

    const ATOM: &str = r#"<feed><entry><title type="html">Atom &lt;i&gt;one&lt;/i&gt;</title>
        <link rel="self" href="https://x/self"/><link rel="alternate" href="https://x/one?a=1&amp;b=2"/>
        <updated>2026-11-28T10:00:00+01:00</updated><summary>Short</summary></entry></feed>"#;

    #[test]
    fn rss_items_are_cleaned_and_dated() {
        let v = parse_feed(RSS, "BBC");
        assert_eq!(v.len(), 2, "the empty item is skipped");
        assert_eq!(v[0].title, "Rain & floods hit the coast");
        assert_eq!(v[0].summary, "Heavy rain continues across the south.");
        assert_eq!(v[0].link, "https://www.bbc.co.uk/news/a");
        assert_eq!(v[1].title, "Second \u{2013} story");
        // 10:15 GMT is 2026-11-28 10:15:00 UTC; 08:00 +0100 is 07:00 UTC
        assert_eq!(v[0].ts - v[1].ts, 3 * 3600 + 15 * 60);
        assert_eq!(v[0].source, "BBC");
    }

    #[test]
    fn atom_entries_use_the_alternate_link() {
        let v = parse_feed(ATOM, "A");
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].title, "Atom one");
        assert_eq!(v[0].link, "https://x/one?a=1&b=2");
        assert_eq!(v[0].summary, "Short");
        assert_eq!(v[0].ts, parse_date("2026-11-28T09:00:00Z").unwrap());
    }

    #[test]
    fn dates_and_relative_times() {
        assert_eq!(parse_date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
        assert_eq!(parse_date("1970-01-02"), Some(86400));
        assert_eq!(parse_date("Mon, 02 Jan 2006 15:04:05 -0700"), Some(1136239445));
        assert_eq!(parse_date("nonsense"), None);
        assert_eq!(ago(0, 100), "");
        assert_eq!(ago(1000, 1030), "just now");
        assert_eq!(ago(1000, 1000 + 600), "10 min ago");
        assert_eq!(ago(1000, 1000 + 7300), "2 h ago");
        assert_eq!(ago(1000, 1000 + 86400 * 3), "3 days ago");
    }

    #[test]
    fn entities_decode_without_eating_text() {
        assert_eq!(decode_entities("a &amp; b &lt;c&gt; &#65;&#x42; &bogus; 5 & 6 &"), "a & b <c> AB &bogus; 5 & 6 &");
    }

    #[test]
    fn adding_feeds_by_name_address_or_both() {
        let mut f = default_feeds();
        assert_eq!(add_feed(&mut f, "al jazeera").unwrap(), "Al Jazeera");
        assert_eq!(add_feed(&mut f, "https://www.example.org/rss").unwrap(), "example.org");
        assert_eq!(add_feed(&mut f, "My Blog https://blog.example/feed.xml").unwrap(), "My Blog");
        assert!(add_feed(&mut f, "BBC News").is_err(), "no duplicates");
        assert!(add_feed(&mut f, "file:///etc/passwd").is_err());
        assert!(add_feed(&mut f, "just some words").is_err());
    }

    #[test]
    fn feed_list_and_cache_round_trip() {
        let home = std::env::temp_dir().join(format!("news-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        assert_eq!(load_feeds(&home).len(), DEFAULT_FEEDS.len());
        let feeds = vec![Feed { name: "A|B".into(), url: "https://a/rss".into() }];
        save_feeds(&home, &feeds);
        assert_eq!(load_feeds(&home), vec![Feed { name: "A B".into(), url: "https://a/rss".into() }]);
        let items = vec![Item { source: "S".into(), title: "T\tab".into(), link: "https://l".into(), summary: "x\ny".into(), ts: 5 }];
        save_cache(&home, &items, 99);
        let (back, at) = load_cache(&home);
        assert_eq!(at, 99);
        assert_eq!(back, vec![Item { source: "S".into(), title: "T ab".into(), link: "https://l".into(), summary: "x y".into(), ts: 5 }]);
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn refresh_merges_feeds_newest_first_and_reports_failures() {
        let fake = Fake(vec![
            ("https://a/rss".into(), Ok(RSS.to_string())),
            ("https://b/rss".into(), Ok(ATOM.to_string())),
            ("https://c/rss".into(), Err("HTTP 404".into())),
            ("https://d/rss".into(), Ok("<html>not a feed</html>".into())),
        ]);
        let feeds: Vec<Feed> = ["a", "b", "c", "d"].iter().map(|n| Feed { name: n.to_string(), url: format!("https://{}/rss", n) }).collect();
        let (items, errors) = refresh(&fake, &feeds, 20);
        assert_eq!(items.len(), 3);
        assert!(items.windows(2).all(|w| w[0].ts >= w[1].ts));
        assert_eq!(errors.len(), 2);
        assert!(errors.iter().any(|e| e.contains("c: HTTP 404")) && errors.iter().any(|e| e.contains("no stories")));
        assert_eq!(refresh(&fake, &feeds, 1).0.len(), 2);
    }
}
