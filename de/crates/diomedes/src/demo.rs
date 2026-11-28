//! Scripted headless session: drives the shell with synthetic input and saves PNG frames.
use crate::bundle::{self, Bundle};
use crate::shell::Shell;
use seed::{Event, Key};
use std::f64::consts::PI;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const W: u32 = 1680;
pub const H: u32 = 1050;

fn type_str(s: &mut Shell, text: &str) {
    for ch in text.chars() {
        s.event(&if ch == '\n' { Event::Key(Key::Enter) } else { Event::Char(ch) });
    }
}

fn click(s: &mut Shell, x: i32, y: i32) {
    s.event(&Event::Down(x, y));
    s.event(&Event::Up(x, y));
}

fn make_home(dir: &Path) -> io::Result<()> {
    for d in ["Documents/Reports", "Pictures", "Projects/diomedes", "Music"] {
        fs::create_dir_all(dir.join(d))?;
    }
    fs::write(dir.join("README.txt"), "Welcome to DiomedesOS.\n")?;
    fs::write(dir.join("Documents/plan.md"), "# Plan\n")?;
    fs::write(dir.join("notes.md"), "- ship it\n")?;
    Ok(())
}

fn save(s: &mut Shell, out: &Path, name: &str) -> io::Result<PathBuf> {
    let p = out.join(name);
    fs::write(&p, s.render().to_png())?;
    Ok(p)
}

/// Render three frames into `out` and return their paths.
pub fn run(apps_dir: &Path, out: &Path) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(out)?;
    let out = &out.canonicalize()?;
    let home = out.join("home");
    let _ = fs::remove_dir_all(&home);
    make_home(&home)?;
    let bundles: Vec<Bundle> = bundle::discover(apps_dir).into_iter().filter(|b| b.builtin.is_some()).collect();
    let mut s = Shell::new(W, H, bundles, home, "Thu 9:41");
    let mut frames = vec![save(&mut s, out, "01_desktop.png")?];

    // Frame 2: files, notes, calculator, clock, about.
    let g = s.open_at("grove", 16, 52).unwrap();
    let (ox, oy) = s.content_origin(g).unwrap();
    click(&mut s, ox + 60, oy + 34 + 28 * 1 + 4); // select Documents
    click(&mut s, ox + 60, oy + 34 + 28 * 1 + 4); // enter it
    s.open_at("sprout", 552, 52).unwrap();
    type_str(&mut s, "Welcome to DiomedesOS!\ndiomedes, Grove, Sprout, Stem,\nPetal, Tasks, Calc and Clock.");
    s.open_at("calc", 1048, 52).unwrap();
    type_str(&mut s, "12*3+4=");
    s.open_at("clock", 1328, 52).unwrap();
    s.open_at("about", 552, 450).unwrap();
    frames.push(save(&mut s, out, "02_productivity.png")?);

    // Frame 3: terminal, tasks, paint.
    s.close_all();
    s.open_at("stem", 16, 52).unwrap();
    type_str(&mut s, "echo Hello from DiomedesOS\nls\ncd Documents\nls\n");
    let t = s.open_at("tasks", 632, 52).unwrap();
    type_str(&mut s, "Write the installer\nBoot on a spare Mac\nPort diomedes to the framebuffer\n");
    let tasks_win = s.content_origin(t).unwrap();
    click(&mut s, tasks_win.0 + 20, tasks_win.1 + 44 + 5); // tick the first task
    let p = s.open_at("petal", 1008, 52).unwrap();
    let (px, py) = s.content_origin(p).unwrap();
    click(&mut s, px + 8 + 34 * 1 + 4, py + 8 + 34 * 2 + 4); // swatch: orange
    let (ax, ay) = diomedes_apps::petal::Petal::art_origin();
    let (cx, cy) = (px + ax + 196, py + ay + 186);
    s.event(&Event::Down(cx + 60, cy));
    for i in 0..=48 {
        let a = i as f64 / 48.0 * 2.0 * PI;
        s.event(&Event::Move(cx + (60.0 * a.cos()) as i32, cy + (60.0 * a.sin()) as i32));
    }
    s.event(&Event::Up(0, 0));
    frames.push(save(&mut s, out, "03_tools.png")?);
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn demo_writes_three_pngs() {
        let apps = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../apps");
        let out = std::env::temp_dir().join(format!("diomedes-demo-{}", std::process::id()));
        let frames = run(&apps, &out).unwrap();
        assert_eq!(frames.len(), 3);
        for f in &frames {
            let b = fs::read(f).unwrap();
            assert_eq!(&b[..4], &[0x89, b'P', b'N', b'G']);
            let img = seed::pngdec::decode(&b).unwrap();
            let first = img.get(0, 0).unwrap();
            let varied = img.px.chunks(4).step_by(97).filter(|p| p[..3] != [first.r, first.g, first.b]).count();
            assert!(img.w >= 640 && varied > 200, "{:?} looks empty", f);
        }
        let _ = fs::remove_dir_all(out);
    }
}
