//! Gallery: browse and view PNG pictures. A grid of thumbnails; click one to view it, arrows move
//! between pictures, Escape goes back to the grid.
use crate::kit::{self, HEAD};
use seed::{pngdec, theme, App, Canvas, Event, Key, Rect};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const THUMB: i32 = 128;
const CELL: i32 = 148;

pub struct Gallery {
    dir: PathBuf,
    files: Vec<PathBuf>,
    thumbs: HashMap<usize, Option<Canvas>>,
    view: Option<usize>,
    full: Option<Result<Canvas, String>>,
    off: usize,
}

pub fn is_image(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).map_or(false, |e| e.eq_ignore_ascii_case("png"))
}

fn list(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_file() && is_image(p)).collect()).unwrap_or_default();
    v.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    v
}

impl Gallery {
    /// Browse `home/Pictures` (or `home` itself when there is no such folder).
    pub fn new(home: PathBuf) -> Self {
        let pics = home.join("Pictures");
        let dir = if pics.is_dir() { pics } else { home };
        let files = list(&dir);
        Gallery { dir, files, thumbs: HashMap::new(), view: None, full: None, off: 0 }
    }

    /// Open one picture, with its folder's other pictures a key press away.
    pub fn open(path: &Path) -> Self {
        let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let mut files = list(&dir);
        if !files.iter().any(|f| f == path) {
            files.push(path.to_path_buf());
        }
        let i = files.iter().position(|f| f == path);
        let mut g = Gallery { dir, files, thumbs: HashMap::new(), view: i, full: None, off: 0 };
        g.load_full();
        g
    }

    fn load_full(&mut self) {
        self.full = self.view.and_then(|i| self.files.get(i)).map(|p| match fs::read(p) {
            Ok(b) => pngdec::decode(&b),
            Err(e) => Err(e.to_string()),
        });
    }

    fn step(&mut self, d: i32) {
        if let Some(i) = self.view {
            let n = self.files.len() as i32;
            self.view = Some(((i as i32 + d).rem_euclid(n)) as usize);
            self.load_full();
        }
    }

    fn cols(&self, w: i32) -> i32 {
        ((w - 10) / CELL).max(1)
    }

    pub fn count(&self) -> usize {
        self.files.len()
    }
    pub fn viewing(&self) -> Option<&Path> {
        self.view.and_then(|i| self.files.get(i)).map(|p| p.as_path())
    }
    pub fn current_error(&self) -> Option<&str> {
        match &self.full {
            Some(Err(e)) => Some(e),
            _ => None,
        }
    }
}

impl App for Gallery {
    fn title(&self) -> String {
        match self.viewing() {
            Some(p) => format!("Gallery - {}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            None => "Gallery".into(),
        }
    }
    fn size(&self) -> (u32, u32) {
        (680, 520)
    }
    fn draw(&mut self, c: &mut Canvas) {
        c.fill(theme::bg());
        if let Some(full) = &self.full {
            let area = Rect::new(10, 10, c.w as i32 - 20, c.h as i32 - 56);
            c.rrect(area, 14, theme::surface());
            match full {
                Ok(img) => {
                    let k = (area.w as f32 / img.w as f32).min(area.h as f32 / img.h as f32).min(4.0);
                    let (w, h) = (((img.w as f32 * k) as u32).max(1), ((img.h as f32 * k) as u32).max(1));
                    let shown = if (w, h) == (img.w, img.h) { img.clone() } else { img.scaled(w, h) };
                    c.blit(&shown, area.x + (area.w - w as i32) / 2, area.y + (area.h - h as i32) / 2);
                    c.text(14, c.h as i32 - 36, &format!("{} x {}   {} of {}", img.w, img.h, self.view.unwrap_or(0) + 1, self.files.len()), 2, theme::text_dim());
                }
                Err(e) => c.text_center(area, &kit::truncate(e, ((area.w - 20) / 12) as usize), 2, theme::text_dim()),
            }
            c.text(c.w as i32 - 250, c.h as i32 - 36, "< > to browse, Esc for grid", 2, theme::text_dim());
            return;
        }
        kit::header(c, "Gallery", &format!("{} pictures", self.files.len()));
        if self.files.is_empty() {
            c.text(20, HEAD + 20, "No PNG pictures in this folder yet.", 2, theme::text_dim());
            c.text(20, HEAD + 44, &kit::truncate(&self.dir.to_string_lossy(), ((c.w as i32 - 40) / 12) as usize), 2, theme::text_dim());
            return;
        }
        let cols = self.cols(c.w as i32);
        let rows = (c.h as i32 - HEAD) / (CELL + 4);
        let first = self.off * cols as usize;
        for slot in 0..(cols * (rows + 1)) as usize {
            let i = first + slot;
            if i >= self.files.len() {
                break;
            }
            let (x, y) = (10 + (slot as i32 % cols) * CELL, HEAD + 4 + (slot as i32 / cols) * (CELL + 4));
            c.rrect(Rect::new(x, y, CELL - 6, CELL - 6), 12, theme::surface());
            let t = self.thumbs.entry(i).or_insert_with(|| {
                fs::read(&self.files[i]).ok().and_then(|b| pngdec::decode(&b).ok()).map(|img| {
                    let k = (THUMB as f32 / img.w as f32).min(THUMB as f32 / img.h as f32).min(1.0);
                    img.scaled(((img.w as f32 * k) as u32).max(1), ((img.h as f32 * k) as u32).max(1))
                })
            });
            if let Some(t) = t {
                c.blit(t, x + (CELL - 6 - t.w as i32) / 2, y + (CELL - 6 - t.h as i32) / 2);
            } else {
                c.text_center(Rect::new(x, y, CELL - 6, CELL - 6), "?", 3, theme::text_dim());
            }
        }
    }
    fn event(&mut self, e: &Event) {
        match *e {
            Event::Down(x, y) if self.view.is_none() && y > HEAD => {
                let cols = self.cols(self.size().0 as i32);
                let (cx, cy) = ((x - 10) / CELL, (y - HEAD - 4) / (CELL + 4));
                let i = (self.off as i32 * cols + cy * cols + cx) as usize;
                if cx < cols && i < self.files.len() {
                    self.view = Some(i);
                    self.load_full();
                }
            }
            Event::Key(Key::Escape) => {
                self.view = None;
                self.full = None;
            }
            Event::Key(Key::Right) | Event::Key(Key::Down) => self.step(1),
            Event::Key(Key::Left) | Event::Key(Key::Up) => self.step(-1),
            Event::Scroll(_, _, d) if self.view.is_none() => {
                let cols = self.cols(self.size().0 as i32) as usize;
                let total_rows = (self.files.len() + cols - 1) / cols;
                kit::scroll(&mut self.off, d.signum(), total_rows, 3);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seed::Color;

    fn folder(tag: &str, n: usize) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gallery-{}-{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        for i in 0..n {
            let mut c = Canvas::new(40 + i as u32 * 10, 30);
            c.fill(Color::rgb(i as u8 * 40, 100, 200));
            fs::write(d.join(format!("p{}.png", i)), c.to_png_rgba()).unwrap();
        }
        fs::write(d.join("notes.txt"), "x").unwrap();
        fs::write(d.join("broken.png"), "not a png").unwrap();
        d
    }

    #[test]
    fn lists_only_pngs_and_opens_one_with_arrow_navigation() {
        let d = folder("nav", 3);
        let mut g = Gallery::new(d.clone());
        assert_eq!(g.count(), 4, "three good pictures and the broken one; the text file is skipped");
        let mut c = Canvas::new(680, 520);
        g.draw(&mut c);
        g.event(&Event::Down(30, HEAD + 20));
        assert!(g.viewing().is_some());
        let first = g.viewing().unwrap().to_path_buf();
        g.draw(&mut c);
        g.event(&Event::Key(Key::Right));
        assert_ne!(g.viewing().unwrap(), first);
        for _ in 0..4 {
            g.event(&Event::Key(Key::Left));
        }
        g.draw(&mut c);
        g.event(&Event::Key(Key::Escape));
        assert!(g.viewing().is_none());
        let mut one = Gallery::open(&d.join("p1.png"));
        assert!(one.title().contains("p1.png"));
        assert!(one.current_error().is_none());
        one.draw(&mut c);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn a_broken_picture_shows_a_message_and_empty_folders_are_handled() {
        let d = folder("bad", 1);
        let mut g = Gallery::open(&d.join("broken.png"));
        assert!(g.current_error().is_some());
        let mut c = Canvas::new(680, 520);
        g.draw(&mut c);
        let empty = std::env::temp_dir().join(format!("gallery-empty-{}", std::process::id()));
        fs::create_dir_all(&empty).unwrap();
        let mut e = Gallery::new(empty.clone());
        e.draw(&mut c);
        e.event(&Event::Scroll(0, 0, 3));
        e.event(&Event::Down(30, HEAD + 20));
        assert!(e.viewing().is_none());
        let _ = fs::remove_dir_all(d);
        let _ = fs::remove_dir_all(empty);
    }
}
