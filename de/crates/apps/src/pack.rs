//! Pack: look inside .zip, .tar, .tar.gz and .tgz files and extract them safely (no files
//! outside the destination folder, size limits, no links).
use crate::kit::{self, HEAD, ROW};
use seed::{inflate, theme, ui, App, Canvas, Event, Key, Rect, Request};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_TOTAL: usize = 512 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub size: u64,
    pub dir: bool,
}

enum Kind {
    Tar(Vec<u8>),
    Zip(Vec<u8>),
}

pub fn is_archive(p: &Path) -> bool {
    let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    n.ends_with(".zip") || n.ends_with(".tar") || n.ends_with(".tar.gz") || n.ends_with(".tgz")
}

fn octal(b: &[u8]) -> u64 {
    b.iter().take_while(|c| **c != 0 && **c != b' ').fold(0u64, |a, c| a * 8 + (*c as u64).wrapping_sub(b'0' as u64) % 8)
}

/// (entry, data) for every file and folder in a tar. Links, devices and the like are skipped.
fn read_tar(d: &[u8]) -> Result<Vec<(Entry, Vec<u8>)>, String> {
    let (mut p, mut out) = (0usize, vec![]);
    while p + 512 <= d.len() {
        let h = &d[p..p + 512];
        if h.iter().all(|b| *b == 0) {
            break;
        }
        let name: String = String::from_utf8_lossy(&h[..100]).trim_end_matches('\0').to_string();
        let prefix = String::from_utf8_lossy(&h[345..500]).trim_end_matches('\0').to_string();
        let name = if h[257..262] == *b"ustar" && !prefix.is_empty() { format!("{}/{}", prefix, name) } else { name };
        let size = octal(&h[124..136]) as usize;
        let body = d.get(p + 512..p + 512 + size).ok_or("the archive is cut short")?;
        match h[156] {
            b'0' | 0 => out.push((Entry { name, size: size as u64, dir: false }, body.to_vec())),
            b'5' => out.push((Entry { name, size: 0, dir: true }, vec![])),
            _ => {}
        }
        p += 512 + (size + 511) / 512 * 512;
    }
    Ok(out)
}

fn u16le(d: &[u8], p: usize) -> usize {
    d.get(p..p + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize)
}
fn u32le(d: &[u8], p: usize) -> usize {
    d.get(p..p + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

fn read_zip(d: &[u8]) -> Result<Vec<(Entry, Vec<u8>)>, String> {
    let eocd = (0..d.len().saturating_sub(21)).rev().take(65_600).find(|&i| d[i..i + 4] == [0x50, 0x4b, 5, 6]).ok_or("not a zip file")?;
    let (n, mut p) = (u16le(d, eocd + 10), u32le(d, eocd + 16));
    let mut out = vec![];
    for _ in 0..n {
        if d.get(p..p + 4) != Some(&[0x50, 0x4b, 1, 2]) {
            return Err("damaged zip directory".into());
        }
        let (method, csize, usize_, nl, el, cl, off) = (u16le(d, p + 10), u32le(d, p + 20), u32le(d, p + 24), u16le(d, p + 28), u16le(d, p + 30), u16le(d, p + 32), u32le(d, p + 42));
        let name = String::from_utf8_lossy(d.get(p + 46..p + 46 + nl).ok_or("damaged zip directory")?).into_owned();
        p += 46 + nl + el + cl;
        if name.ends_with('/') {
            out.push((Entry { name, size: 0, dir: true }, vec![]));
            continue;
        }
        if usize_ > MAX_TOTAL {
            return Err("an entry is too large".into());
        }
        if d.get(off..off + 4) != Some(&[0x50, 0x4b, 3, 4]) {
            return Err("damaged zip entry".into());
        }
        let start = off + 30 + u16le(d, off + 26) + u16le(d, off + 28);
        let raw = d.get(start..start + csize).ok_or("the archive is cut short")?;
        let data = match method {
            0 => raw.to_vec(),
            8 => inflate::inflate(raw, usize_.max(1)).map_err(|e| format!("{}: {}", name, e.0))?,
            m => return Err(format!("unsupported zip compression {}", m)),
        };
        out.push((Entry { name, size: usize_ as u64, dir: false }, data));
    }
    Ok(out)
}

/// Is `name` a safe relative path inside a destination folder?
pub fn safe_name(name: &str) -> Option<PathBuf> {
    if name.starts_with('/') || name.contains('\\') || name.contains('\0') {
        return None;
    }
    let mut p = PathBuf::new();
    for part in name.split('/') {
        match part {
            "" | "." => {}
            ".." => return None,
            s => p.push(s),
        }
    }
    (!p.as_os_str().is_empty()).then_some(p)
}

pub struct Pack {
    path: PathBuf,
    entries: Vec<(Entry, Vec<u8>)>,
    pub error: Option<String>,
    pub message: String,
    sel: usize,
    off: usize,
    req: Option<Request>,
    _kind: Option<Kind>,
}

impl Pack {
    pub fn open(path: &Path) -> Pack {
        let mut p = Pack { path: path.to_path_buf(), entries: vec![], error: None, message: String::new(), sel: 0, off: 0, req: None, _kind: None };
        let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        match fs::read(path) {
            Err(e) => p.error = Some(e.to_string()),
            Ok(raw) => {
                let r = if name.ends_with(".zip") {
                    read_zip(&raw)
                } else if name.ends_with(".gz") || name.ends_with(".tgz") {
                    inflate::gunzip(&raw, MAX_TOTAL).map_err(|e| e.0.to_string()).and_then(|t| read_tar(&t))
                } else {
                    read_tar(&raw)
                };
                match r {
                    Ok(e) => p.entries = e,
                    Err(e) => p.error = Some(e),
                }
            }
        }
        p
    }

    pub fn entries(&self) -> Vec<&Entry> {
        self.entries.iter().map(|(e, _)| e).collect()
    }

    /// Folder the archive is extracted into: next to it, named like it without the extension.
    pub fn destination(&self) -> PathBuf {
        let n = self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let stem = ["tar.gz", "tgz", "zip", "tar"].iter().find_map(|e| n.strip_suffix(&format!(".{}", e))).unwrap_or(&n).to_string();
        self.path.parent().unwrap_or(Path::new(".")).join(if stem.is_empty() { "extracted".to_string() } else { stem })
    }

    /// Extract everything; entries with unsafe names are skipped and counted. Existing files are kept.
    pub fn extract(&mut self) -> Result<(usize, usize), String> {
        let dest = self.destination();
        fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
        let (mut done, mut skipped) = (0, 0);
        for (e, data) in &self.entries {
            let Some(rel) = safe_name(&e.name) else {
                skipped += 1;
                continue;
            };
            let target = dest.join(rel);
            if e.dir {
                fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            } else {
                if target.exists() {
                    skipped += 1;
                    continue;
                }
                if let Some(d) = target.parent() {
                    fs::create_dir_all(d).map_err(|e| e.to_string())?;
                }
                fs::write(&target, data).map_err(|e| e.to_string())?;
                done += 1;
            }
        }
        Ok((done, skipped))
    }

    fn visible(&self, h: i32) -> usize {
        ((h - HEAD - 56) / ROW).max(1) as usize
    }
}

impl App for Pack {
    fn title(&self) -> String {
        format!("Pack - {}", self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
    }
    fn size(&self) -> (u32, u32) {
        (600, 460)
    }
    fn take_request(&mut self) -> Option<Request> {
        self.req.take()
    }
    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        kit::header(c, "Pack", &format!("{} items", self.entries.len()));
        if let Some(e) = &self.error {
            c.text(20, HEAD + 20, &kit::truncate(e, ((c.w as i32 - 40) / 12) as usize), 2, seed::Color::rgb(214, 69, 65));
            return;
        }
        for (i, (e, _)) in self.entries.iter().skip(self.off).take(self.visible(c.h as i32)).enumerate() {
            let r = Rect::new(10, HEAD + 4 + i as i32 * ROW, c.w as i32 - 20, ROW - 2);
            kit::list_row(c, r, &e.name, &if e.dir { "folder".to_string() } else { kit::fmt_bytes(e.size) }, self.off + i == self.sel);
        }
        let foot = c.h as i32 - 44;
        ui::button(c, Rect::new(10, foot, 150, 34), "Extract all", true);
        c.text(176, foot + 10, &kit::truncate(&self.message, ((c.w as i32 - 190) / 12) as usize), 2, theme::text_dim());
    }
    fn event(&mut self, e: &Event) {
        let h = self.size().1 as i32;
        match *e {
            Event::Down(x, y) => {
                if Rect::new(10, h - 44, 150, 34).contains(x, y) && self.error.is_none() {
                    self.message = match self.extract() {
                        Ok((n, s)) => {
                            self.req = Some(Request::Notify("Pack".into(), format!("Extracted {} files", n)));
                            if s > 0 { format!("{} files, {} skipped", n, s) } else { format!("{} files to {}", n, self.destination().file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()) }
                        }
                        Err(e) => format!("Failed: {}", e),
                    };
                } else if y >= HEAD + 4 {
                    let i = ((y - HEAD - 4) / ROW) as usize + self.off;
                    if i < self.entries.len() {
                        self.sel = i;
                    }
                }
            }
            Event::Key(Key::Down) => self.sel = (self.sel + 1).min(self.entries.len().saturating_sub(1)),
            Event::Key(Key::Up) => self.sel = self.sel.saturating_sub(1),
            Event::Scroll(_, _, d) => {
                let (n, v) = (self.entries.len(), self.visible(h));
                kit::scroll(&mut self.off, d, n, v);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZIP: &[u8] = &[80, 75, 3, 4, 20, 0, 0, 0, 8, 0, 132, 61, 124, 93, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0, 100, 111, 99, 115, 47, 3, 0, 80, 75, 3, 4, 20, 0, 0, 0, 8, 0, 132, 61, 124, 93, 214, 117, 117, 68, 19, 0, 0, 0, 170, 0, 0, 0, 15, 0, 0, 0, 100, 111, 99, 115, 47, 114, 101, 97, 100, 109, 101, 46, 116, 120, 116, 203, 72, 205, 201, 201, 87, 200, 192, 65, 86, 101, 22, 112, 225, 146, 163, 183, 10, 0, 80, 75, 3, 4, 20, 0, 0, 0, 8, 0, 132, 61, 124, 93, 201, 151, 184, 80, 6, 0, 0, 0, 4, 0, 0, 0, 9, 0, 0, 0, 112, 108, 97, 105, 110, 46, 116, 120, 116, 43, 201, 204, 171, 4, 0, 80, 75, 3, 4, 20, 0, 0, 0, 8, 0, 132, 61, 124, 93, 251, 57, 43, 130, 5, 0, 0, 0, 3, 0, 0, 0, 11, 0, 0, 0, 46, 46, 47, 101, 118, 105, 108, 46, 116, 120, 116, 75, 74, 76, 1, 0, 80, 75, 1, 2, 20, 3, 20, 0, 0, 0, 8, 0, 132, 61, 124, 93, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 16, 0, 253, 65, 0, 0, 0, 0, 100, 111, 99, 115, 47, 80, 75, 1, 2, 20, 3, 20, 0, 0, 0, 8, 0, 132, 61, 124, 93, 214, 117, 117, 68, 19, 0, 0, 0, 170, 0, 0, 0, 15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 1, 37, 0, 0, 0, 100, 111, 99, 115, 47, 114, 101, 97, 100, 109, 101, 46, 116, 120, 116, 80, 75, 1, 2, 20, 3, 20, 0, 0, 0, 8, 0, 132, 61, 124, 93, 201, 151, 184, 80, 6, 0, 0, 0, 4, 0, 0, 0, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 1, 101, 0, 0, 0, 112, 108, 97, 105, 110, 46, 116, 120, 116, 80, 75, 1, 2, 20, 3, 20, 0, 0, 0, 8, 0, 132, 61, 124, 93, 251, 57, 43, 130, 5, 0, 0, 0, 3, 0, 0, 0, 11, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 1, 146, 0, 0, 0, 46, 46, 47, 101, 118, 105, 108, 46, 116, 120, 116, 80, 75, 5, 6, 0, 0, 0, 0, 4, 0, 4, 0, 224, 0, 0, 0, 192, 0, 0, 0, 0, 0];

    fn tar_entry(name: &str, body: &[u8], kind: u8) -> Vec<u8> {
        let mut h = vec![0u8; 512];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[124..135].copy_from_slice(format!("{:011o}", body.len()).as_bytes());
        h[156] = kind;
        h[257..262].copy_from_slice(b"ustar");
        let mut out = h;
        out.extend_from_slice(body);
        out.resize(out.len() + (512 - body.len() % 512) % 512, 0);
        out
    }

    fn tar(entries: &[(&str, &[u8], u8)]) -> Vec<u8> {
        let mut t: Vec<u8> = entries.iter().flat_map(|(n, b, k)| tar_entry(n, b, *k)).collect();
        t.extend(vec![0u8; 1024]);
        t
    }

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pack-{}-{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn gzip_stored(data: &[u8]) -> Vec<u8> {
        let mut g = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3];
        for (i, chunk) in data.chunks(60000).enumerate() {
            let last = (i + 1) * 60000 >= data.len();
            g.push(last as u8);
            g.extend((chunk.len() as u16).to_le_bytes());
            g.extend((!(chunk.len() as u16)).to_le_bytes());
            g.extend(chunk);
        }
        g.extend([0u8; 8]); // CRC and length are not checked
        g
    }

    #[test]
    fn safe_names() {
        assert_eq!(safe_name("a/b.txt"), Some(PathBuf::from("a/b.txt")));
        assert_eq!(safe_name("./a//b"), Some(PathBuf::from("a/b")));
        for bad in ["/etc/passwd", "../x", "a/../../x", "a\\b", "", "./", "a\0b"] {
            assert_eq!(safe_name(bad), None, "{:?}", bad);
        }
    }

    #[test]
    fn lists_and_extracts_a_tar_and_skips_links_and_unsafe_paths() {
        let d = tmp("tar");
        let t = tar(&[("proj/", b"", b'5'), ("proj/a.txt", b"alpha", b'0'), ("../escape.txt", b"bad", b'0'), ("proj/link", b"", b'2')]);
        fs::write(d.join("proj.tar"), &t).unwrap();
        let mut p = Pack::open(&d.join("proj.tar"));
        assert!(p.error.is_none());
        assert_eq!(p.entries().len(), 3, "the symlink is ignored");
        let (n, skipped) = p.extract().unwrap();
        assert_eq!((n, skipped), (1, 1));
        assert_eq!(fs::read_to_string(d.join("proj/proj/a.txt")).unwrap(), "alpha");
        assert!(!d.join("escape.txt").exists() && !d.join("proj/escape.txt").exists());
        assert_eq!(p.extract().unwrap(), (0, 2), "existing files are kept");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn reads_tar_gz_and_real_zip_files() {
        let d = tmp("gz");
        fs::write(d.join("x.tar.gz"), gzip_stored(&tar(&[("x/hello.txt", b"hi there", b'0')]))).unwrap();
        let p = Pack::open(&d.join("x.tar.gz"));
        assert_eq!(p.entries()[0].name, "x/hello.txt");
        assert_eq!(p.destination(), d.join("x"));
        fs::write(d.join("z.zip"), ZIP).unwrap();
        let mut z = Pack::open(&d.join("z.zip"));
        assert!(z.error.is_none(), "{:?}", z.error);
        let names: Vec<String> = z.entries().iter().map(|e| e.name.clone()).collect();
        assert_eq!(names, ["docs/", "docs/readme.txt", "plain.txt", "../evil.txt"]);
        let (n, s) = z.extract().unwrap();
        assert_eq!((n, s), (2, 1), "the ../evil.txt entry is refused");
        assert!(fs::read_to_string(d.join("z/docs/readme.txt")).unwrap().starts_with("hello hello"));
        assert_eq!(fs::read_to_string(d.join("z/plain.txt")).unwrap(), "tiny");
        assert!(!d.join("evil.txt").exists());
        let mut c = Canvas::new(600, 460);
        z.draw(&mut c);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn damaged_and_missing_archives_report_errors() {
        let d = tmp("bad");
        fs::write(d.join("a.zip"), b"PK nope").unwrap();
        fs::write(d.join("b.tar.gz"), b"not gzip").unwrap();
        fs::write(d.join("c.tar"), vec![1u8; 700]).unwrap();
        for n in ["a.zip", "b.tar.gz", "c.tar", "missing.zip"] {
            let mut p = Pack::open(&d.join(n));
            assert!(p.error.is_some(), "{}", n);
            let mut c = Canvas::new(600, 460);
            p.draw(&mut c);
            p.event(&Event::Down(20, 440));
            assert!(p.message.is_empty(), "no extraction when broken");
        }
        for n in ["a.zip", "b.tar.GZ", "c.tgz", "d.tar"] {
            assert!(is_archive(Path::new(n)), "{}", n);
        }
        assert!(!is_archive(Path::new("notes.gz.txt")));
        let _ = fs::remove_dir_all(d);
    }
}
